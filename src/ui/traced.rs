//! The ray-traced renderer: a watch's case and the ground of its dial, lit
//! per pixel on the GPU and laid beneath the canvas that draws the rest.
//!
//! The scene is a handful of exact shapes: the dial's plane, the low wall
//! of the opening it sits in, and the bezel above, whose profile is a
//! watch's: a broad top that barely slopes, a polished chamfer inside it
//! and a rounded shoulder outside. A fragment shader traces rays against
//! them. Shadow rays to an area lamp give the wall's shadow its penumbra.
//! Reflection rays, scattered by the metal's roughness, carry a studio's
//! lamps and dark corners into the case, in the metal's own colour. Light
//! that entered a translucent dial is gathered from around each point
//! with a diffusion profile, red travelling furthest.
//!
//! Only iced's wgpu renderer can run it; on the CPU renderer the faces
//! draw their own cases, as they always have.

use std::collections::HashMap;

use iced::widget::shader::{self, Viewport};
use iced::{Color, Rectangle, mouse};

use super::common::{Metal, lerp};

/// What a face hands the renderer: its case, and the tones of its dial
/// from the edge to the centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    pub case: Metal,
    pub edge: Color,
    pub centre: Color,
    pub shape: Shape,
}

/// The form of the case above the dial.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// A plain round bezel.
    Round,
    /// A brushed octagonal bezel with a polished bevel, on a round case.
    /// `opening` is the dial's, in `Geom::dial` radii.
    Octagon { opening: f32 },
    /// A diver's rotating bezel: a ceramic insert between the case and a
    /// polished lip round the dial.
    Diver { opening: f32, insert: Color },
}

/// One watch's case and dial ground. A shader program and its own
/// primitive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scene {
    /// Which watch, so each keeps its own uniforms on the GPU.
    /// The color dialog has a separate slot from the watch behind it.
    key: Option<u64>,
    /// The case's reflectance (linear RGB) and its roughness.
    metal: [f32; 4],
    /// The dial's centre (linear RGB) and how far light scatters in it.
    centre: [f32; 4],
    /// The dial's edge (linear RGB).
    edge: [f32; 3],
    /// Which shape (0 round, 1 octagon, 2 diver), and the dial opening's
    /// radius in case radii.
    form: [f32; 2],
    /// The diver's insert (linear RGB).
    insert: [f32; 3],
    /// The room mirrored in the case.
    room: Room,
}

impl Scene {
    pub fn preview(mut self) -> Self {
        self.key = None;
        self
    }

    /// `id` is the watch's (None: the home watch); `subsurface` runs 0..=1.
    pub fn new(id: Option<u64>, ground: Ground, subsurface: f32, room: Room) -> Self {
        // What a polished face of the metal reflects: brighter than its
        // body colour, which already has shading in it. It also gives a
        // blackened case the sheen of its coating.
        let case = ground.case;
        let [r, g, b] = linear(lerp(case.mid, case.light, 0.28));
        // A mirror finish is nearly smooth; a blasted one scatters widely.
        let roughness = 0.9 - 0.82 * ground.case.polish.clamp(0.0, 1.0);
        let [cr, cg, cb] = linear(ground.centre);
        Self {
            key: Some(id.unwrap_or(u64::MAX)),
            metal: [r, g, b, roughness],
            centre: [cr, cg, cb, subsurface.clamp(0.0, 1.0)],
            edge: linear(ground.edge),
            form: match ground.shape {
                Shape::Round => [0.0, DIAL],
                Shape::Octagon { opening } => [1.0, DIAL * opening],
                Shape::Diver { opening, .. } => [2.0, DIAL * opening],
            },
            insert: match ground.shape {
                Shape::Diver { insert, .. } => linear(insert),
                _ => [0.0; 3],
            },
            room,
        }
    }
}

/// The room a case mirrors. Metal has no colour to show but its
/// surroundings', so this is most of how a case looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Room {
    /// A studio made up of a few lamps, computed in the shader.
    #[default]
    Studio,
    /// Photographed studios, from Poly Haven's panoramas.
    White,
    Octabox,
    Hall,
    Cyclorama,
    Atrium,
}

impl Room {
    pub const ALL: [Room; 6] = [
        Room::Studio,
        Room::White,
        Room::Octabox,
        Room::Hall,
        Room::Cyclorama,
        Room::Atrium,
    ];

    /// Stable id stored in settings.
    pub fn id(self) -> &'static str {
        match self {
            Room::Studio => "studio",
            Room::White => "white-room",
            Room::Octabox => "octabox",
            Room::Hall => "hall",
            Room::Cyclorama => "cyclorama",
            Room::Atrium => "atrium",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Room::Studio => "Studio",
            Room::White => "White room",
            Room::Octabox => "Octabox",
            Room::Hall => "Hall",
            Room::Cyclorama => "Cyclorama",
            Room::Atrium => "Atrium",
        }
    }

    /// The room's map, as tools/make_environments.py wrote it; None for
    /// the one the shader computes.
    fn map(self) -> Option<&'static [u8]> {
        Some(match self {
            Room::Studio => return None,
            Room::White => include_bytes!("../../assets/environments/white_room.env"),
            Room::Octabox => include_bytes!("../../assets/environments/octabox.env"),
            Room::Hall => include_bytes!("../../assets/environments/hall.env"),
            Room::Cyclorama => include_bytes!("../../assets/environments/cyclorama.env"),
            Room::Atrium => include_bytes!("../../assets/environments/atrium.env"),
        })
    }
}

/// Shown in the room dropdown.
impl std::fmt::Display for Room {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// A room's map, read from its file: each level's size and its pixels,
/// RGBA half floats. None if the bytes are not such a file.
fn levels(map: &[u8]) -> Option<Vec<(u32, u32, &[u8])>> {
    let word = |at: usize| {
        let bytes = map.get(at..at + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    if map.get(..8)? != b"FENV1\0\0\0" {
        return None;
    }
    let (width, height, count) = (word(8)?, word(12)?, word(16)?);
    let mut at = 20;
    let mut levels = Vec::new();
    for n in 0..count {
        let (w, h) = ((width >> n).max(1), (height >> n).max(1));
        let size = (w * h * 8) as usize;
        levels.push((w, h, map.get(at..at + size)?));
        at += size;
    }
    Some(levels)
}

/// The room as a texture: its map with its blurrier levels, or for the
/// computed studio a single pixel the shader never reads.
fn room_texture(device: &wgpu::Device, queue: &wgpu::Queue, room: Room) -> wgpu::TextureView {
    const BLANK: [u8; 8] = [0; 8];
    let levels = room
        .map()
        .and_then(levels)
        .unwrap_or_else(|| vec![(1, 1, &BLANK[..])]);
    let (width, height, _) = levels[0];
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("fuseau traced room"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, &(w, h, pixels)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 8),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// `Geom::dial` in case radii.
const DIAL: f32 = 0.86;

/// sRGB to the linear light the shader works in.
fn linear(color: Color) -> [f32; 3] {
    let channel = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    [channel(color.r), channel(color.g), channel(color.b)]
}

impl<Message> shader::Program<Message> for Scene {
    type State = ();
    type Primitive = Scene;

    fn draw(&self, _: &(), _: mouse::Cursor, _: Rectangle) -> Scene {
        *self
    }
}

impl shader::Primitive for Scene {
    type Pipeline = Pipeline;

    fn prepare(
        &self,
        pipeline: &mut Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let _ = (bounds, viewport);
        // Every watch mirrors the same room. When it changes, the new map
        // goes to the GPU and each watch is bound to it afresh.
        if pipeline.room.as_ref().map(|(room, _)| *room) != Some(self.room) {
            pipeline.room = Some((self.room, room_texture(device, queue, self.room)));
            pipeline.watches.clear();
        }
        let mapped = if self.room == Room::Studio { 0.0 } else { 1.0 };
        let encode = if pipeline.encode { 1.0 } else { 0.0 };
        let [er, eg, eb] = self.edge;
        let [ir, ig, ib] = self.insert;
        let uniforms: [[f32; 4]; 5] = [
            self.metal,
            self.centre,
            [er, eg, eb, encode],
            [self.form[0], self.form[1], mapped, 0.0],
            [ir, ig, ib, 0.0],
        ];
        let bytes: Vec<u8> = uniforms
            .iter()
            .flatten()
            .flat_map(|f| f.to_ne_bytes())
            .collect();
        let layout = &pipeline.layout;
        let sampler = &pipeline.sampler;
        let Some((_, room)) = &pipeline.room else {
            return;
        };
        let (buffer, _) = pipeline.watches.entry(self.key).or_insert_with(|| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fuseau traced uniforms"),
                size: UNIFORM_BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("fuseau traced bind group"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(room),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            });
            (buffer, group)
        });
        queue.write_buffer(buffer, 0, &bytes);
    }

    fn draw(&self, pipeline: &Pipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some((_, group)) = pipeline.watches.get(&self.key) else {
            return true;
        };
        // iced has set the viewport to the watch's bounds: one triangle
        // covers it.
        pass.set_pipeline(&pipeline.render);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}

/// Five vec4s.
const UNIFORM_BYTES: u64 = 80;

/// The shader, and each watch's uniforms.
pub struct Pipeline {
    render: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    /// The surface stores sRGB values as they are (iced's "web colours"),
    /// so the shader must encode what it computed in linear light.
    encode: bool,
    sampler: wgpu::Sampler,
    /// The room on the GPU now.
    room: Option<(Room, wgpu::TextureView)>,
    watches: HashMap<Option<u64>, (wgpu::Buffer, wgpu::BindGroup)>,
}

impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fuseau traced shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("traced.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fuseau traced layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(UNIFORM_BYTES),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fuseau traced pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let render = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fuseau traced pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        Self {
            render,
            layout,
            encode: !format.is_srgb(),
            // Round the map the long way it wraps; its poles do not.
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("fuseau traced room sampler"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::FilterMode::Linear,
                ..wgpu::SamplerDescriptor::default()
            }),
            room: None,
            watches: HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::common::{ROSE_GOLD, STEEL};

    fn ground(case: Metal) -> Ground {
        Ground {
            case,
            edge: Color::from_rgb8(0xEC, 0xE7, 0xDB),
            centre: Color::WHITE,
            shape: Shape::Round,
        }
    }

    #[test]
    fn a_matte_case_is_rougher() {
        let polished = Scene::new(Some(1), ground(ROSE_GOLD), 0.0, Room::Studio);
        let matte = Scene::new(Some(1), ground(ROSE_GOLD.matted(1.0)), 0.0, Room::Studio);
        assert!(polished.metal[3] < 0.1);
        assert!(matte.metal[3] > 0.85);
    }

    #[test]
    fn each_watch_keeps_its_own_uniforms() {
        let home = Scene::new(None, ground(STEEL), 0.5, Room::Studio);
        let other = Scene::new(Some(3), ground(STEEL), 0.5, Room::Hall);
        assert_ne!(home.key, other.key);
        assert_eq!(home.centre, [1.0, 1.0, 1.0, 0.5]);
    }

    #[test]
    fn every_room_has_a_map_but_the_computed_one() {
        for room in Room::ALL {
            assert_eq!(Room::from_id(room.id()), Some(room));
            match room.map() {
                None => assert_eq!(room, Room::Studio),
                Some(map) => {
                    let levels = levels(map).expect("a room map");
                    assert_eq!((levels[0].0, levels[0].1), (256, 128));
                    assert_eq!(levels.len(), 6);
                }
            }
        }
        assert!(levels(b"not a map").is_none());
    }

    /// The shader is only compiled on a GPU: check here that it is at
    /// least valid WGSL with the entry points the pipeline names.
    #[test]
    fn the_shader_names_its_entry_points() {
        let source = include_str!("traced.wgsl");
        assert!(source.contains("fn vertex("));
        assert!(source.contains("fn fragment("));
    }
}
