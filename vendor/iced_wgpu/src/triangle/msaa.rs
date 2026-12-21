use crate::core::{Rectangle, Size, Transformation};
use crate::graphics;

use std::num::NonZeroU64;
use std::sync::{Arc, OnceLock, RwLock};

/// Fuseau: the most texels a supersampled layer of meshes may take. A
/// 2560 × 1440 window at twice its resolution fits. Larger ones keep to
/// multisampling alone, as do displays dense enough to need no more.
const SUPERSAMPLING_BUDGET: u64 = 16_000_000;
const DENSE_DISPLAY: f32 = 1.75;

/// Fuseau: targets grow in steps of this many pixels of the window, so
/// that dragging its edge does not allocate new ones at every frame.
const TARGET_STEP: u32 = 64;

/// Fuseau: how many times the window's resolution meshes are drawn at, on
/// each axis, before they are averaged down to it. Multisampling alone
/// gives an edge four steps to a pixel and breaks up strokes thinner than
/// one. At twice the resolution there are sixteen samples to a pixel.
///
/// The fill it costs is nothing to a discrete GPU. An integrated one may
/// be far slower, and is left as it was unless `FUSEAU_SUPERSAMPLE` asks
/// for a factor: 1 turns supersampling off anywhere, 2 or 3 turn it on.
#[derive(Debug, Clone, Copy)]
struct Supersampling {
    /// The device has fill rate to spare.
    automatic: bool,
    /// The widest and tallest texture the device can make.
    limit: u32,
}

impl Supersampling {
    fn new(device: &wgpu::Device, device_type: wgpu::DeviceType) -> Self {
        Self {
            automatic: device_type == wgpu::DeviceType::DiscreteGpu,
            limit: device.limits().max_texture_dimension_2d,
        }
    }

    fn factor(self, scale_factor: f32, region_size: Size<u32>) -> u32 {
        static FORCED: OnceLock<Option<u32>> = OnceLock::new();

        let forced = FORCED.get_or_init(|| {
            let factor = std::env::var("FUSEAU_SUPERSAMPLE").ok()?;

            factor.trim().parse().ok().filter(|f| (1..=3).contains(f))
        });

        self.choose(*forced, scale_factor, region_size)
    }

    fn choose(
        self,
        forced: Option<u32>,
        scale_factor: f32,
        region_size: Size<u32>,
    ) -> u32 {
        let pixels =
            u64::from(region_size.width) * u64::from(region_size.height);

        let wanted = forced.unwrap_or(
            if self.automatic
                && scale_factor < DENSE_DISPLAY
                && pixels * 4 <= SUPERSAMPLING_BUDGET
            {
                2
            } else {
                1
            },
        );

        let longest = region_size.width.max(region_size.height);

        (2..=wanted)
            .rev()
            .find(|factor| longest.saturating_mul(*factor) <= self.limit)
            .unwrap_or(1)
    }

    /// The size of the targets for a region, in pixels of the window.
    fn target_size(self, region_size: Size<u32>, factor: u32) -> Size<u32> {
        let most = (self.limit / factor).max(1);
        let grow = |side: u32| {
            side.next_multiple_of(TARGET_STEP).min(most).max(side)
        };

        Size::new(grow(region_size.width), grow(region_size.height))
    }
}

#[derive(Debug, Clone)]
pub struct Pipeline {
    format: wgpu::TextureFormat,
    raw: wgpu::RenderPipeline,
    constant_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    sample_count: u32,
    supersampling: Supersampling,
    targets: Arc<RwLock<Option<Targets>>>,
}

impl Pipeline {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        antialiasing: graphics::Antialiasing,
        device_type: wgpu::DeviceType,
    ) -> Pipeline {
        // Fuseau: the blit reads whole texels and averages them itself, so
        // it needs the supersampling factor and no sampler.
        let constant_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("iced_wgpu::triangle:msaa uniforms layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let texture_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("iced_wgpu::triangle::msaa texture layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float {
                            filterable: false,
                        },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                }],
            });

        let layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("iced_wgpu::triangle::msaa pipeline layout"),
                push_constant_ranges: &[],
                bind_group_layouts: &[&constant_layout, &texture_layout],
            });

        let shader =
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("iced_wgpu triangle blit_shader"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(
                    include_str!("../shader/blit.wgsl"),
                )),
            });

        let pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("iced_wgpu::triangle::msaa pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options:
                        wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(
                            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
                        ),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options:
                        wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Cw,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: 1,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            });

        Self {
            format,
            raw: pipeline,
            constant_layout,
            texture_layout,
            sample_count: antialiasing.sample_count(),
            supersampling: Supersampling::new(device, device_type),
            targets: Arc::new(RwLock::new(None)),
        }
    }

    fn targets(
        &self,
        device: &wgpu::Device,
        region_size: Size<u32>,
        factor: u32,
    ) -> Targets {
        let mut targets = self.targets.write().expect("Write MSAA targets");
        let size = self.supersampling.target_size(region_size, factor);

        match targets.as_mut() {
            Some(targets) if targets.suits(size, factor) => {}
            _ => {
                *targets = Some(Targets::new(
                    device,
                    self.format,
                    &self.texture_layout,
                    self.sample_count,
                    size,
                    factor,
                ));
            }
        }

        targets.as_ref().unwrap().clone()
    }

    pub fn render_pass<'a>(
        &self,
        encoder: &'a mut wgpu::CommandEncoder,
    ) -> wgpu::RenderPass<'a> {
        let targets = self.targets.read().expect("Read MSAA targets");
        let targets = targets.as_ref().unwrap();

        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("iced_wgpu.triangle.render_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.attachment,
                depth_slice: None,
                resolve_target: Some(&targets.resolve),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    // Fuseau: only the resolved texture is read.
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        })
    }
}

#[derive(Debug, Clone)]
struct Targets {
    attachment: wgpu::TextureView,
    resolve: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    /// The region the targets cover, in pixels of the window.
    size: Size<u32>,
    /// Fuseau: texels to a pixel of the window, on each axis.
    factor: u32,
}

impl Targets {
    /// Fuseau: every pass clears and resolves the whole of its targets,
    /// supersampled or not. Keep larger ones than a region of `size`
    /// needs, but not once the window has shrunk to half their area.
    fn suits(&self, size: Size<u32>, factor: u32) -> bool {
        let area = |size: Size<u32>| u64::from(size.width) * u64::from(size.height);

        factor == self.factor
            && size.width <= self.size.width
            && size.height <= self.size.height
            && area(self.size) < 2 * area(size)
    }

    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        texture_layout: &wgpu::BindGroupLayout,
        sample_count: u32,
        size: Size<u32>,
        factor: u32,
    ) -> Targets {
        let extent = wgpu::Extent3d {
            width: size.width * factor,
            height: size.height * factor,
            depth_or_array_layers: 1,
        };

        let attachment = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("iced_wgpu::triangle::msaa attachment"),
            size: extent,
            mip_level_count: 1,
            sample_count,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });

        let resolve = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("iced_wgpu::triangle::msaa resolve target"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let attachment =
            attachment.create_view(&wgpu::TextureViewDescriptor::default());

        let resolve =
            resolve.create_view(&wgpu::TextureViewDescriptor::default());

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("iced_wgpu::triangle::msaa texture bind group"),
            layout: texture_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&resolve),
            }],
        });

        Targets {
            attachment,
            resolve,
            bind_group,
            size,
            factor,
        }
    }
}

/// Fuseau: what the blit needs to know of the targets.
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Constants {
    /// Texels to a pixel of the window, on each axis.
    factor: u32,
    // Padding field for 16-byte alignment.
    // See https://docs.rs/wgpu/latest/wgpu/struct.DownlevelFlags.html#associatedconstant.BUFFER_BINDINGS_NOT_16_BYTE_ALIGNED
    _padding: [u32; 3],
}

pub struct State {
    uniforms: wgpu::Buffer,
    constants: wgpu::BindGroup,
    last_constants: Option<Constants>,
}

impl State {
    pub fn new(device: &wgpu::Device, pipeline: &Pipeline) -> Self {
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("iced_wgpu::triangle::msaa constants"),
            size: std::mem::size_of::<Constants>() as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: false,
        });

        let constants = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("iced_wgpu::triangle::msaa uniforms bind group"),
            layout: &pipeline.constant_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });

        Self {
            uniforms,
            constants,
            last_constants: None,
        }
    }

    /// Fuseau: how many times the window's resolution the meshes prepared
    /// last are drawn at. Their scissor rectangles scale with it.
    pub fn factor(&self) -> u32 {
        self.last_constants.map_or(1, |constants| constants.factor)
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        belt: &mut wgpu::util::StagingBelt,
        pipeline: &Pipeline,
        region_size: Size<u32>,
        scale_factor: f32,
    ) -> Transformation {
        let factor = pipeline.supersampling.factor(scale_factor, region_size);
        let targets = pipeline.targets(device, region_size, factor);

        let constants = Constants {
            factor,
            _padding: [0; 3],
        };

        if Some(constants) != self.last_constants {
            belt.write_buffer(
                encoder,
                &self.uniforms,
                0,
                NonZeroU64::new(std::mem::size_of::<Constants>() as u64)
                    .expect("non-empty constants"),
                device,
            )
            .copy_from_slice(bytemuck::bytes_of(&constants));

            self.last_constants = Some(constants);
        }

        // The targets may be larger than the region: meshes keep their
        // place in it, measured in pixels of the window.
        Transformation::orthographic(targets.size.width, targets.size.height)
    }

    pub fn render(
        &self,
        pipeline: &Pipeline,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        bounds: Rectangle<u32>,
    ) {
        let mut render_pass =
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("iced_wgpu::triangle::msaa render pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

        render_pass.set_pipeline(&pipeline.raw);
        // Fuseau: nothing was drawn outside the layer.
        render_pass.set_scissor_rect(
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
        );
        render_pass.set_bind_group(0, &self.constants, &[]);
        render_pass.set_bind_group(
            1,
            &pipeline
                .targets
                .read()
                .expect("Read MSAA targets")
                .as_ref()
                .unwrap()
                .bind_group,
            &[],
        );
        render_pass.draw(0..6, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISCRETE: Supersampling = Supersampling {
        automatic: true,
        limit: 8192,
    };

    #[test]
    fn only_coarse_displays_and_moderate_windows_are_supersampled() {
        let window = Size::new(1800, 890);
        let auto = |scale, size| DISCRETE.choose(None, scale, size);

        assert_eq!(auto(1.0, window), 2);
        assert_eq!(auto(1.5, window), 2);
        assert_eq!(auto(2.0, window), 1);
        assert_eq!(auto(1.0, Size::new(2560, 1440)), 2);
        assert_eq!(auto(1.0, Size::new(3840, 2160)), 1);
        // A long thin window would need a texture wider than there is.
        assert_eq!(auto(1.0, Size::new(5120, 700)), 1);
    }

    #[test]
    fn an_integrated_gpu_supersamples_only_when_asked() {
        let integrated = Supersampling {
            automatic: false,
            ..DISCRETE
        };
        let window = Size::new(1800, 890);

        assert_eq!(integrated.choose(None, 1.0, window), 1);
        assert_eq!(integrated.choose(Some(2), 1.0, window), 2);
        assert_eq!(DISCRETE.choose(Some(1), 1.0, window), 1);
        // Asked for more than the device can hold, take what fits.
        assert_eq!(DISCRETE.choose(Some(3), 2.0, Size::new(3600, 1780)), 2);
        assert_eq!(DISCRETE.choose(Some(3), 2.0, Size::new(5000, 2000)), 1);
    }

    #[test]
    fn targets_grow_in_steps_within_the_device_limit() {
        let size = |w, h, factor| {
            let Size { width, height } =
                DISCRETE.target_size(Size::new(w, h), factor);

            (width, height)
        };

        assert_eq!(size(1800, 890, 2), (1856, 896));
        assert_eq!(size(1856, 896, 2), (1856, 896));
        assert_eq!(size(4090, 890, 2), (4096, 896));
        // No further than a texture three times as wide can go.
        assert_eq!(size(2700, 890, 3), (2730, 896));
    }
}
