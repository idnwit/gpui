//! Lets applications draw with their own wgpu pipelines inside a GPUI window.
//!
//! Before the window's render pass, each painted surface is drawn into its own texture, which the
//! renderer then composites at the surface's place in the scene. The renderer owns the GPU
//! resources, so they follow device recovery and are released once a surface is no longer painted.

use gpui::EntityId;
#[cfg(not(any(target_os = "macos", target_os = "ios")))]
use gpui::{Bounds, Pixels, Window};
use std::any::Any;
use std::rc::Rc;

/// What a [`WgpuSurface`] needs to record one frame.
pub struct WgpuSurfaceFrame<'a> {
    /// The window's device.
    pub device: &'a wgpu::Device,
    /// The window's queue. Its writes happen before this frame's commands.
    pub queue: &'a wgpu::Queue,
    /// The frame's encoder, with no render pass open.
    pub encoder: &'a mut wgpu::CommandEncoder,
    /// The texture to draw into. Its colors are composited as premultiplied alpha. It keeps
    /// nothing from earlier frames, so the first pass has to clear it.
    pub target: &'a wgpu::TextureView,
    /// Width and height of `target` in pixels.
    pub size: [u32; 2],
}

/// Content drawn with the application's own pipelines.
///
/// The value describes a single frame, such as the pose of a model. Everything that outlives the
/// frame belongs in [`Self::Resources`].
pub trait WgpuSurface: 'static {
    /// Pipelines, buffers and textures kept between frames.
    type Resources: 'static;

    /// Pixels drawn per device pixel along each axis, up to 1. Less makes expensive content
    /// cheaper; it is then stretched smoothly to its bounds.
    fn resolution(&self) -> f32 {
        1.0
    }

    /// Creates the resources, for targets of the given format. Called when the surface is first
    /// painted, and again after the device was lost.
    fn create_resources(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self::Resources;

    /// Records the frame's commands.
    fn draw(&self, resources: &mut Self::Resources, frame: WgpuSurfaceFrame<'_>);
}

/// Paints `surface` into `bounds` at the current z-index.
///
/// `id` ties the frames of one surface together and has to be unique within the window, for which
/// the entity that paints the surface is a good fit. Call this during the paint phase, for example
/// from a [`gpui::canvas`]. Only windows drawn by this renderer show the surface.
#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub fn paint_wgpu_surface(
    window: &mut Window,
    id: EntityId,
    bounds: Bounds<Pixels>,
    surface: impl WgpuSurface,
) {
    window.paint_surface(bounds, surface_content(id, surface));
}

// Only `paint_wgpu_surface` and Linux tests call this.
#[cfg_attr(any(target_os = "macos", target_os = "ios"), allow(dead_code))]
pub(crate) fn surface_content(id: EntityId, surface: impl WgpuSurface) -> Rc<dyn Any> {
    Rc::new(SurfaceContent {
        id,
        surface: Box::new(surface),
    })
}

pub(crate) struct SurfaceContent {
    pub(crate) id: EntityId,
    pub(crate) surface: Box<dyn AnyWgpuSurface>,
}

/// [`WgpuSurface`] with its resource type erased.
pub(crate) trait AnyWgpuSurface {
    fn resolution(&self) -> f32;

    fn create_resources(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Box<dyn Any>;

    /// Returns false when `resources` belong to another type of surface.
    fn draw(&self, resources: &mut dyn Any, frame: WgpuSurfaceFrame<'_>) -> bool;
}

impl<S: WgpuSurface> AnyWgpuSurface for S {
    fn resolution(&self) -> f32 {
        WgpuSurface::resolution(self).clamp(0.0, 1.0)
    }

    fn create_resources(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Box<dyn Any> {
        Box::new(WgpuSurface::create_resources(self, device, queue, format))
    }

    fn draw(&self, resources: &mut dyn Any, frame: WgpuSurfaceFrame<'_>) -> bool {
        let Some(resources) = resources.downcast_mut() else {
            return false;
        };
        WgpuSurface::draw(self, resources, frame);
        true
    }
}
