use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResource;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::Extent3d;
use bevy::render::renderer::{RenderAdapter, RenderQueue};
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
    pub last_upload_ms: f64,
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

/// Keeps the Bevy `Image` asset sized to match the decoded `<video>` aspect ratio (capped at 1280x720).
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
    let raw_w = video.video_width();
    let raw_h = video.video_height();
    if raw_w == 0 || raw_h == 0 {
        return;
    }

    // Cap at 1280px wide while preserving aspect ratio for both WebGPU & WebGL2
    let (vw, vh) = if raw_w > 1280 {
        let scale = 1280.0 / raw_w as f32;
        (1280, ((raw_h as f32) * scale).round().max(1.0) as u32)
    } else {
        (raw_w, raw_h)
    };

    if let Some(img) = images.get_mut(&screen_handle.0) {
        if img.width() != vw || img.height() != vh {
            img.resize(Extent3d {
                width: vw,
                height: vh,
                depth_or_array_layers: 1,
            });
        }
    }
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static FALLBACK_CANVAS: std::cell::RefCell<Option<(web_sys::HtmlCanvasElement, web_sys::CanvasRenderingContext2d)>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(target_arch = "wasm32")]
fn upload_via_canvas_fallback(
    doc: &web_sys::Document,
    video: &web_sys::HtmlVideoElement,
    gpu_image: &GpuImage,
    render_queue: &RenderQueue,
) {
    let target_w = gpu_image.size.x.max(1);
    let target_h = gpu_image.size.y.max(1);

    FALLBACK_CANVAS.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let Ok(el) = doc.create_element("canvas") else {
                return;
            };
            let Ok(canvas) = el.dyn_into::<web_sys::HtmlCanvasElement>() else {
                return;
            };
            let Ok(Some(ctx_obj)) = canvas.get_context("2d") else {
                return;
            };
            let Ok(ctx) = ctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
                return;
            };
            *slot = Some((canvas, ctx));
        }

        let Some((canvas, ctx)) = slot.as_ref() else {
            return;
        };

        if canvas.width() != target_w {
            canvas.set_width(target_w);
        }
        if canvas.height() != target_h {
            canvas.set_height(target_h);
        }

        if ctx
            .draw_image_with_html_video_element_and_dw_and_dh(
                video,
                0.0,
                0.0,
                target_w as f64,
                target_h as f64,
            )
            .is_err()
        {
            return;
        }

        let Ok(img_data) = ctx.get_image_data(0.0, 0.0, target_w as f64, target_h as f64) else {
            return;
        };
        let bytes = img_data.data();

        render_queue.0.write_texture(
            wgpu::ImageCopyTexture {
                texture: &gpu_image.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &bytes.0,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(4 * target_w),
                rows_per_image: Some(target_h),
            },
            wgpu::Extent3d {
                width: target_w,
                height: target_h,
                depth_or_array_layers: 1,
            },
        );
    });
}

/// Transfers `<video>` frames to the curved IMAX screen texture:
/// - On WebGPU: zero-copy `copy_external_image_to_texture`
/// - On WebGL2: 2D canvas `write_texture` fallback (throttled to ~30fps for HP Slimline 290)
#[cfg(target_arch = "wasm32")]
fn copy_video_frame_to_gpu(
    screen_handle: Option<Res<ScreenTextureHandle>>,
    gpu_images: Res<RenderAssets<GpuImage>>,
    render_queue: Res<RenderQueue>,
    render_adapter: Res<RenderAdapter>,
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

    let seq = video.dataset().get("frameSeq").unwrap_or_default();
    if seq.is_empty() || seq == state.last_frame_seq {
        return;
    }

    let vw = video.video_width().min(gpu_image.size.x);
    let vh = video.video_height().min(gpu_image.size.y);
    if vw == 0 || vh == 0 {
        return;
    }

    let is_webgpu = render_adapter.0.get_info().backend == wgpu::Backend::BrowserWebGpu;
    if is_webgpu {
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
    } else {
        let now_ms = window.performance().map(|p| p.now()).unwrap_or(0.0);
        if now_ms - state.last_upload_ms < 32.0 {
            return;
        }
        state.last_upload_ms = now_ms;
        state.last_frame_seq = seq;
        upload_via_canvas_fallback(&doc, &video, gpu_image, &render_queue);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn copy_video_frame_to_gpu() {}
