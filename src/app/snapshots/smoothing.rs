//! The edges of canvas shapes on the GPU. See vendor/iced_wgpu/README.md.
use super::*;
use iced::futures::executor::block_on;
use iced::{Renderer, Size};
use iced_graphics::{Antialiasing, Shell, Viewport};
use std::collections::BTreeSet;

/// A white disc on black: every grey is a pixel that its edge crosses.
struct Disc;

impl canvas::Program<Message> for Disc {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: iced::Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        frame.fill(&canvas::Path::circle(frame.center(), 40.3), Color::WHITE);
        vec![frame.into_geometry()]
    }
}

/// Multisampling alone gives an edge four steps to a pixel. A discrete
/// GPU also draws shapes at twice the window's resolution, for sixteen.
#[test]
#[ignore = "needs a GPU"]
fn a_discrete_gpu_supersamples_canvas_edges() {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
        ..Default::default()
    });
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    };
    let Ok(adapter) = block_on(instance.request_adapter(&options)) else {
        return;
    };
    if adapter.get_info().device_type != wgpu::DeviceType::DiscreteGpu {
        return;
    }
    let (device, queue) =
        block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let format = if iced_graphics::color::GAMMA_CORRECTION {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };
    let engine = iced_wgpu::Engine::new(
        &adapter,
        device,
        queue,
        format,
        Some(Antialiasing::MSAAx4),
        Shell::headless(),
    );
    let mut r = Renderer::Primary(iced_wgpu::Renderer::new(
        engine,
        iced::Font::DEFAULT,
        iced::Pixels(16.0),
    ));
    let greys = |r: &mut Renderer, scale: u32| {
        let view: Element<'_, Message> = canvas(Disc).width(96).height(96).into();
        let mut ui = UserInterface::build(view, Size::new(96., 96.), Default::default(), r);
        ui.draw(
            r,
            &Theme::Dark,
            &Default::default(),
            mouse::Cursor::Unavailable,
        );
        let Renderer::Primary(gpu) = r else {
            unreachable!()
        };
        let size = Size::new(96 * scale, 96 * scale);
        let viewport = Viewport::with_physical_size(size, scale as f32);
        let pixels = gpu.screenshot(&viewport, Color::BLACK);
        pixels.chunks(4).map(|p| p[0]).collect::<BTreeSet<u8>>()
    };
    // Black, white and fifteen greys between them…
    let coarse = greys(&mut r, 1);
    assert!((12..=17).contains(&coarse.len()), "{coarse:?}");
    // …but a dense display has pixels enough, and keeps to three.
    let dense = greys(&mut r, 2);
    assert!(dense.len() <= 5, "{dense:?}");
}
