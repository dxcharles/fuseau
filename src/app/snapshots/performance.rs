//! Time a moving ten-watch grid with a persistent renderer. Exclude
//! initialization, screenshots, window-system presentation and vsync.
use super::*;
use iced::{Rectangle, Renderer, Size};
use iced_graphics::{Viewport, damage};
use iced_runtime::user_interface::Cache;
use iced_tiny_skia::Layer;

fn draw_grid(app: &App, r: &mut Renderer, viewport: &Viewport, cache: &mut Cache) {
    let mut ui = UserInterface::build(
        app.view(),
        viewport.logical_size(),
        std::mem::take(cache),
        r,
    );
    ui.draw(
        r,
        &app.theme(),
        &Default::default(),
        mouse::Cursor::Unavailable,
    );
    *cache = ui.into_cache();
}

fn measure(label: &str, scale: u32, mut app: App, mut draw: impl FnMut(&App)) {
    if std::env::var_os("FUSEAU_BENCH_TITLEBAR").is_some() {
        app.title.lock().unwrap().insets = Some(title_bar_tests::WINDOWS);
    }
    let mut samples = Vec::new();
    for n in 0..=40 {
        let start = Instant::now();
        for w in std::iter::once(&mut app.home).chain(&mut app.watches) {
            w.reading.seconds = 37.0 + n as f64 / 60.0;
        }
        draw(&app);
        if n > 0 {
            samples.push(start.elapsed());
        }
    }
    samples.sort();
    eprintln!(
        "{label}, 10 watches, 1800×890 @ {scale}x, median {:?}, p95 {:?}",
        samples[19], samples[37]
    );
}

struct SoftwareFrame {
    viewport: Viewport,
    previous: Vec<Layer>,
    pixels: tiny_skia::Pixmap,
    mask: tiny_skia::Mask,
    cache: Cache,
}

impl SoftwareFrame {
    fn new(width: u32, height: u32, scale: f32) -> Self {
        Self {
            viewport: Viewport::with_physical_size(Size::new(width, height), scale),
            previous: Vec::new(),
            pixels: tiny_skia::Pixmap::new(width, height).unwrap(),
            mask: tiny_skia::Mask::new(width, height).unwrap(),
            cache: Cache::default(),
        }
    }

    fn draw(&mut self, app: &App, r: &mut Renderer) {
        draw_grid(app, r, &self.viewport, &mut self.cache);
        let Renderer::Secondary(cpu) = r else {
            panic!("expected software renderer")
        };
        let layers = cpu.layers();
        let bounds = Rectangle::with_size(self.viewport.logical_size());
        let dirty = if self.previous.is_empty() {
            vec![bounds]
        } else {
            damage::group(
                damage::diff(&self.previous, layers, |l| vec![l.bounds], Layer::damage),
                bounds,
            )
        };
        self.previous = layers.to_vec();
        cpu.draw(
            &mut self.pixels.as_mut(),
            &mut self.mask,
            &self.viewport,
            &dirty,
            app.palette().background,
        );
    }
}

/// Consecutive draws must erase the old hands and invalidate stale tiles,
/// including under the settings panel and after changing the display scale.
#[test]
fn incremental_grid_matches_clean_frame() {
    let mut app = scene();
    app.watches.truncate(1);
    let mut r = renderer();
    let mut clean = renderer();
    for scale in [1.0, 1.25] {
        let mut frame = SoftwareFrame::new(975, 625, scale);
        frame.draw(&app, &mut r);
        for step in 0..3 {
            match step {
                0 => app.home.reading.seconds += 1.0,
                1 => {
                    let _ = app.update(Message::ToggleSettings);
                    frame.draw(&app, &mut r);
                    app.watches[0].reading.seconds += 1.0;
                }
                _ => {
                    let _ = app.update(Message::ToggleSettings);
                    let _ = app.update(Message::SetWindingCrowns(!app.settings.winding_crowns));
                }
            }
            frame.draw(&app, &mut r);
            let mut full = SoftwareFrame::new(975, 625, scale);
            full.draw(&app, &mut clean);
            // The panel's clipped and unclipped blends can round a channel
            // differently. Without an overlay the frames must be identical.
            let tolerance = u8::from(step == 1);
            let mismatch = frame
                .pixels
                .data()
                .iter()
                .zip(full.pixels.data())
                .position(|(a, b)| a.abs_diff(*b) > tolerance)
                .map(|i| (i / 4 % 975, i / 4 / 975));
            assert_eq!(mismatch, None, "scale {scale}, step {step}");
        }
    }
}

#[test]
#[ignore = "run in release mode to measure CPU frame times"]
fn cpu_grid_frame_times() {
    let mut r = renderer();
    for scale in [1, 2] {
        let mut frame = SoftwareFrame::new(1800 * scale, 890 * scale, scale as f32);
        measure("tiny-skia", scale, scene(), |app| frame.draw(app, &mut r));
    }
}

#[test]
#[ignore = "needs a GPU"]
fn traced_watch_reuses_and_refreshes_lighting() {
    let Some(mut r) = gpu_renderer() else { return };
    let mut app = scene();
    app.gpu = true;
    app.settings.ray_traced = true;
    app.watches.clear();
    let size = Size::new(480, 495);
    let viewport = Viewport::with_physical_size(size, 1.0);
    let mut cache = Cache::default();
    let mut render = |room: traced::Room, softness| {
        app.settings.room = room.id().into();
        app.settings.lighting_softness = softness;
        draw_grid(&app, &mut r, &viewport, &mut cache);
        r.screenshot(size, 1.0, app.palette().background)
    };
    let first = render(traced::Room::Cyclorama, 0.);
    assert!(first == render(traced::Room::Cyclorama, 0.));
    assert!(first != render(traced::Room::Cyclorama, 1.));
    assert!(first != render(traced::Room::Studio, 0.));
    assert!(first == render(traced::Room::Cyclorama, 0.));
}

/// Sharing three layers between the watches must not change a pixel.
#[test]
#[ignore = "needs a GPU"]
fn shared_layers_match_stacked_watches() {
    use crate::ui::passes::STACKED;
    let Some(mut r) = gpu_renderer() else { return };
    let mut app = scene();
    app.gpu = true;
    app.settings.ray_traced = true;
    // Outline one watch and show the controls that float over another.
    app.added = app.watches[1].id.map(|id| (id, Instant::now()));
    let size = Size::new(1800, 890);
    let viewport = Viewport::with_physical_size(size, 1.0);
    let mut render = |stacked| {
        STACKED.set(stacked);
        draw_grid(&app, &mut r, &viewport, &mut Cache::default());
        STACKED.set(false);
        r.screenshot(size, 1.0, app.palette().background)
    };
    let (shared, stacked) = (render(false), render(true));
    let differing = shared
        .chunks(4)
        .zip(stacked.chunks(4))
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differing, 0);
}

#[test]
#[ignore = "run in release mode on a GPU to measure frame times"]
fn gpu_grid_frame_times() {
    use iced::futures::executor::block_on;
    use iced_graphics::{Antialiasing, Shell};
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
        ..Default::default()
    });
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("no GPU adapter");
    let info = adapter.get_info();
    eprintln!("{} ({:?}, {:?})", info.name, info.backend, info.device_type);
    let (device, queue) =
        block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let format = if iced_graphics::color::GAMMA_CORRECTION {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };
    let engine = iced_wgpu::Engine::new(
        &adapter,
        device.clone(),
        queue,
        format,
        Some(Antialiasing::MSAAx4),
        Shell::headless(),
    );
    load_fonts();
    for scale in [1, 2] {
        let size = Size::new(1800 * scale, 890 * scale);
        let viewport = Viewport::with_physical_size(size, scale as f32);
        let target = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("grid benchmark"),
                size: wgpu::Extent3d {
                    width: size.width,
                    height: size.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        for traced in [false, true] {
            let mut r = Renderer::Primary(iced_wgpu::Renderer::new(
                engine.clone(),
                iced::Font::DEFAULT,
                iced::Pixels(16.0),
            ));
            let mut cache = Cache::default();
            let mut app = scene();
            app.gpu = true;
            app.settings.room = "cyclorama".into();
            app.settings.ray_traced = traced;
            let label = if traced { "wgpu + Cyclorama" } else { "wgpu" };
            measure(label, scale, app, |app| {
                draw_grid(app, &mut r, &viewport, &mut cache);
                let Renderer::Primary(gpu) = &mut r else {
                    unreachable!()
                };
                let index = gpu.present(Some(Color::TRANSPARENT), format, &target, &viewport);
                // Measure completed work, not just submission to the queue.
                device
                    .poll(wgpu::PollType::Wait {
                        submission_index: Some(index),
                        timeout: Some(Duration::from_secs(10)),
                    })
                    .unwrap();
            });
        }
    }
}
