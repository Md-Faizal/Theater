use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResource;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::Extent3d;
use bevy::render::renderer::RenderQueue;
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSet};
use wasm_bindgen::JsCast;

use crate::world::ScreenTextureHandle;

impl ExtractResource for ScreenTextureHandle {
    type Source = ScreenTextureHandle;

    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

#[derive(Resource, Default)]
pub struct RenderVideoState {
    pub last_frame_seq: String,
}

pub struct ZeroCopyVideoPlugin;

impl Plugin for ZeroCopyVideoPlugin {
    fn build(&self, app: &mut App) {
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .init_resource::<RenderVideoState>()
                .add_systems(Render, copy_video_frame_to_gpu.in_set(RenderSet::Queue));
        }
    }
}

/// Keeps the Bevy `Image` asset sized to match the decoded `<video>` natural dimensions.
pub fn sync_video_dimensions(
    screen_handle: Res<ScreenTextureHandle>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    let Some(el) = doc.get_element_by_id("cinema-video") else {
        return;
    };
    let Ok(video) = el.dyn_into::<web_sys::HtmlVideoElement>() else {
        return;
    };

    if video.ready_state() < 2 {
        return;
    }
    let vw = video.video_width();
    let vh = video.video_height();
    if vw == 0 || vh == 0 {
        return;
    }

    if let Some(img) = images.get_mut(&screen_handle.0) {
        if img.width() != vw || img.height() != vh {
            img.resize(Extent3d {
                width: vw,
                height: vh,
                depth_or_array_layers: 1,
            });
            img.texture_descriptor.usage =
                bevy::render::render_resource::TextureUsages::TEXTURE_BINDING
                    | bevy::render::render_resource::TextureUsages::COPY_DST
                    | bevy::render::render_resource::TextureUsages::RENDER_ATTACHMENT;
        }
    }
}

/// Zero-copy GPU transfer: copies the HTMLVideoElement directly into VRAM (`GpuImage.texture`)
/// via `wgpu::Queue::copy_external_image_to_texture` (works on WebGPU and WebGL2).
#[cfg(target_arch = "wasm32")]
fn copy_video_frame_to_gpu(
    screen_handle: Option<Res<ScreenTextureHandle>>,
    gpu_images: Res<RenderAssets<GpuImage>>,
    render_queue: Res<RenderQueue>,
    mut state: ResMut<RenderVideoState>,
) {
    let Some(handle) = screen_handle else {
        return;
    };
    let Some(gpu_image) = gpu_images.get(&handle.0) else {
        return;
    };
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    let Some(el) = doc.get_element_by_id("cinema-video") else {
        return;
    };
    let Ok(video) = el.dyn_into::<web_sys::HtmlVideoElement>() else {
        return;
    };

    if video.ready_state() < 2 {
        return;
    }

    let vw = video.video_width();
    let vh = video.video_height();
    if vw == 0 || vh == 0 {
        return;
    }
    // Wait one frame if GpuImage is still recreating after a video resolution change
    if gpu_image.size.x != vw || gpu_image.size.y != vh {
        return;
    }

    let seq = video.dataset().get("frameSeq").unwrap_or_default();
    if seq.is_empty() || seq == state.last_frame_seq {
        return;
    }

    state.last_frame_seq = seq;

    render_queue.0.copy_external_image_to_texture(
        &wgpu::ImageCopyExternalImage {
            source: wgpu::ExternalImageSource::HTMLVideoElement(video),
            origin: wgpu::Origin2d::ZERO,
            flip_y: false,
        },
        wgpu::ImageCopyTextureTagged {
            texture: &gpu_image.texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
            color_space: wgpu::PredefinedColorSpace::Srgb,
            premultiplied_alpha: false,
        },
        wgpu::Extent3d {
            width: vw,
            height: vh,
            depth_or_array_layers: 1,
        },
    );
}

#[cfg(not(target_arch = "wasm32"))]
fn copy_video_frame_to_gpu() {}
