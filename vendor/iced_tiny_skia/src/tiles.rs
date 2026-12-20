//! Rasterize canvas groups independently. Only the compositor touches the
//! window buffer, in the original layer order and through its damage mask.

use crate::Primitive;
use crate::core::{Rectangle, Transformation};
use crate::engine::{self, Engine};
use crate::graphics::Viewport;
use crate::layer::{Item, Layer};
use std::sync::{Arc, mpsc};
use std::thread;
use tiny_skia::{Mask, Pixmap, PixmapMut};

#[derive(Debug)]
pub struct Tile {
    paths: Arc<[Primitive]>,
    bounds: Rectangle,
    transform: Transformation,
    pixels: Pixmap,
}

impl Tile {
    fn paint(&mut self) {
        // Translate by whole physical pixels. Preserve fractional positions
        // at non-integer desktop scales, including clipped date apertures.
        let origin = Transformation::translate(
            -self.bounds.x.floor(),
            -self.bounds.y.floor(),
        );
        let local = self.bounds * origin;
        let transform = origin * self.transform;
        let mut pixels = self.pixels.as_mut();
        pixels.fill(tiny_skia::Color::TRANSPARENT);
        // Integer-aligned canvases are already clipped by the pixmap itself.
        let mask = (local.x != 0.0
            || local.y != 0.0
            || local.width.fract() != 0.0
            || local.height.fract() != 0.0)
            .then(|| {
                let mut mask =
                    Mask::new(pixels.width(), pixels.height()).unwrap();
                engine::adjust_clip_mask(&mut mask, local);
                mask
            });
        for path in self.paths.iter() {
            Engine::draw_primitive(
                path,
                transform,
                &mut pixels,
                mask.as_ref(),
                local,
            );
        }
    }

    pub fn draw(&self, pixels: &mut PixmapMut<'_>, mask: &Mask) {
        // Integer translation only. The layer clip is a non-antialiased
        // rectangle, so its mask is binary. Avoid resampling the pixmap.
        let x = self.bounds.x.floor() as usize;
        let y = self.bounds.y.floor() as usize;
        let stride = pixels.width() as usize;
        let width = self.pixels.width() as usize;
        let source = self.pixels.data().as_chunks::<4>().0;
        let dest = pixels.data_mut().as_chunks_mut::<4>().0;
        let rows = dest
            .chunks_exact_mut(stride)
            .zip(mask.data().chunks_exact(stride));
        for (src, (dst, clip)) in source.chunks_exact(width).zip(rows.skip(y)) {
            for ((s, d), coverage) in
                src.iter().zip(&mut dst[x..]).zip(&clip[x..])
            {
                if *coverage == 0 || s[3] == 0 {
                    continue;
                }
                if s[3] == 255 {
                    *d = *s;
                } else {
                    // Source-over, with premultiplied eight-bit channels.
                    let remaining = 255 - u16::from(s[3]);
                    for c in 0..4 {
                        d[c] = s[c].saturating_add(
                            ((u16::from(d[c]) * remaining + 127) / 255) as u8,
                        );
                    }
                }
            }
        }
    }
}

struct Job {
    layer: usize,
    group: usize,
    tile: Tile,
}

#[derive(Debug)]
pub struct Tiles {
    pub layers: Vec<Vec<Option<Tile>>>,
    workers: Vec<mpsc::Sender<(Job, mpsc::Sender<Job>)>>,
    threads: usize,
}

impl Tiles {
    pub fn new() -> Self {
        let available = thread::available_parallelism().map_or(1, usize::from);
        let threads = std::env::var("FUSEAU_CPU_THREADS")
            .ok()
            .and_then(|n| n.parse::<usize>().ok())
            .unwrap_or(8)
            .clamp(1, available.min(8));
        Self {
            layers: Vec::new(),
            workers: Vec::new(),
            threads,
        }
    }

    pub fn prepare(
        &mut self,
        layers: &[Layer],
        viewport: &Viewport,
        damage: &[Rectangle],
    ) {
        let scale = viewport.scale_factor();
        let screen = Rectangle::with_size(viewport.logical_size());
        // Bound scratch space even during resizes or when canvases overlap.
        let size = viewport.physical_size();
        let mut budget = 3 * u64::from(size.width) * u64::from(size.height);
        let mut jobs = Vec::new();
        self.layers.resize_with(layers.len(), Vec::new);
        for (i, layer) in layers.iter().enumerate() {
            let slots = &mut self.layers[i];
            slots.resize_with(layer.primitives.len(), || None);
            for (j, group) in layer.primitives.iter().enumerate() {
                let old = slots[j].take();
                let (Item::Cached(paths, ..) | Item::Group(paths, ..)) = group
                else {
                    continue;
                };
                let Some(visible) = group
                    .clip_bounds()
                    .intersection(&layer.bounds)
                    .and_then(|b| b.intersection(&screen))
                else {
                    continue;
                };
                if paths.is_empty() {
                    continue;
                }
                let bounds = visible * scale;
                let transform =
                    Transformation::scale(scale) * group.transformation();
                let width = ((bounds.x + bounds.width).ceil()
                    - bounds.x.floor()) as u32;
                let height = ((bounds.y + bounds.height).ceil()
                    - bounds.y.floor()) as u32;
                let area = u64::from(width) * u64::from(height);
                if area > budget || area == 0 {
                    continue;
                }
                budget -= area;
                // A canvas cache replaces its Arc on invalidation. Retaining
                // that Arc also prevents a recycled address from hitting.
                if old.as_ref().is_some_and(|t| {
                    Arc::ptr_eq(&t.paths, paths)
                        && t.bounds == bounds
                        && t.transform == transform
                }) {
                    slots[j] = old;
                    continue;
                }
                if !damage.iter().any(|d| d.intersects(&visible)) {
                    continue;
                }
                let Some(pixels) = old
                    .map(|t| t.pixels)
                    .filter(|p| p.width() == width && p.height() == height)
                    .or_else(|| Pixmap::new(width, height))
                else {
                    continue;
                };
                jobs.push(Job {
                    layer: i,
                    group: j,
                    tile: Tile {
                        paths: Arc::clone(paths),
                        bounds,
                        transform,
                        pixels,
                    },
                });
            }
        }
        self.run(jobs);
    }

    fn run(&mut self, mut jobs: Vec<Job>) {
        if jobs.len() < 2 || self.threads == 1 {
            for job in jobs {
                self.paint_local(job);
            }
            return;
        }
        // Distribute the large dials first, then the small date apertures.
        jobs.sort_unstable_by_key(|job| {
            std::cmp::Reverse((
                job.tile.pixels.data().len(),
                job.tile.paths.len(),
            ))
        });
        // Reuse workers across ticks. Dropping the renderer closes their
        // queues. Failed thread creation just leaves more work on this thread.
        while self.workers.len() + 1 < jobs.len().min(self.threads) {
            let (tx, rx) = mpsc::channel::<(Job, mpsc::Sender<Job>)>();
            let worker = thread::Builder::new()
                .name("fuseau-canvas".into())
                .spawn(move || {
                    for (mut job, done) in rx {
                        job.tile.paint();
                        let _ = done.send(job);
                    }
                });
            if worker.is_err() {
                self.threads = self.workers.len() + 1;
                break;
            }
            self.workers.push(tx);
        }
        let (done, results) = mpsc::channel();
        let mut local = Vec::new();
        for (index, job) in jobs.into_iter().enumerate() {
            let slot = index % (self.workers.len() + 1);
            if let Some(worker) = self.workers.get(slot) {
                if let Err(mpsc::SendError((job, _))) =
                    worker.send((job, done.clone()))
                {
                    let _ = self.workers.swap_remove(slot);
                    local.push(job);
                }
            } else {
                local.push(job);
            }
        }
        drop(done);
        for job in local {
            self.paint_local(job);
        }
        for job in results {
            self.layers[job.layer][job.group] = Some(job.tile);
        }
    }

    fn paint_local(&mut self, mut job: Job) {
        job.tile.paint();
        self.layers[job.layer][job.group] = Some(job.tile);
    }
}
