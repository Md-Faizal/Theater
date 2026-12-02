use bevy::prelude::*;
use wasm_bindgen::JsCast;

use crate::world::ImaxScreen;

/// Reads frames from the offscreen 2D video buffer canvas (`#cinema-video-buffer`)
/// populated by `web/src/media-bridge.ts` and uploads them to the IMAX screen texture.
pub fn sync_video_texture_frame(
    screen_query: Query<&MeshMaterial3d<StandardMaterial>, With<ImaxScreen>>,
    materials: Res<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    let Some(el) = doc.get_element_by_id("cinema-video-buffer") else {
        return;
    };
    let Ok(canvas) = el.dyn_into::<web_sys::HtmlCanvasElement>() else {
        return;
    };
    if canvas.dataset().get("dirty").as_deref() != Some("1") {
        return;
    }

    let w = canvas.width();
    let h = canvas.height();
    if w == 0 || h == 0 {
        return;
    }

    let Ok(Some(ctx_obj)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
        return;
    };
    let Ok(img_data) = ctx.get_image_data(0.0, 0.0, w as f64, h as f64) else {
        return;
    };

    let Ok(mat_handle) = screen_query.get_single() else {
        return;
    };
    let Some(mat) = materials.get(&mat_handle.0) else {
        return;
    };
    let Some(tex_handle) = mat.base_color_texture.as_ref() else {
        return;
    };
    let Some(image) = images.get_mut(tex_handle) else {
        return;
    };

    if image.width() != w || image.height() != h {
        image.resize(bevy::render::render_resource::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        });
    }
    let bytes = img_data.data().0;
    if image.data.len() == bytes.len() {
        image.data.copy_from_slice(&bytes);
    } else {
        image.data = bytes;
    }
    let _ = canvas.dataset().set("dirty", "0");
}
