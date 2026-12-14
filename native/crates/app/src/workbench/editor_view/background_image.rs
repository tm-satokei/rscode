//! A fixed image below the text and decorations, clipped by the text viewport.
use super::Workbench;
use gpui::{Div, ImgResourceLoader, ObjectFit, canvas, div, img, prelude::*};
use serde_json::Value;
use std::path::PathBuf;

impl Workbench {
    pub(super) fn editor_background_image(&self) -> Option<Div> {
        self.background_layer(None)
    }

    pub(in crate::workbench) fn background_layer(&self, preview_opacity: Option<u8>) -> Option<Div> {
        let settings = self.settings.lock().unwrap();
        // Never load a file selected by a workspace or extension default.
        let user = &settings.configuration.local_user;
        let Value::String(path) = user.get_value(Some("editor.backgroundImage"))? else {
            return None;
        };
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return None;
        }
        let opacity = user.get_value(Some("editor.backgroundImageOpacity")).and_then(|v| v.as_f64()).unwrap_or(0.15).clamp(0., 1.) as f32;
        let opacity = preview_opacity.map_or(opacity, |percent| f32::from(percent) / 100.);
        if opacity == 0. {
            return None;
        }
        let fit = match user.get_value(Some("editor.backgroundImageFit")).as_ref().and_then(Value::as_str) {
            Some("contain") => ObjectFit::Contain,
            Some("fill") => ObjectFit::Fill,
            _ => ObjectFit::Cover,
        };
        let position = user.get_value(Some("editor.backgroundImagePosition"));
        let (x, y) = alignment(position.as_ref().and_then(Value::as_str).unwrap_or("center"));
        let layer = div().debug_selector(|| "editor-background-image".into()).absolute().inset_0().opacity(opacity);
        if (x, y) == (0.5, 0.5) || matches!(fit, ObjectFit::Fill) {
            return Some(layer.child(img(path).size_full().object_fit(fit)));
        }
        // GPUI centers its img element. For another anchor, shift the fitted rectangle
        // by the unused space (negative for a crop), keeping the same cache and clip.
        let resource = path.into();
        Some(layer.child(canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let Some(Ok(data)) = window.use_asset::<ImgResourceLoader>(&resource, cx) else { return };
                if data.frame_count() == 0 {
                    return;
                }
                let mut image = fit.get_bounds(bounds, data.size(0));
                image.origin.x = bounds.origin.x + (bounds.size.width - image.size.width) * x;
                image.origin.y = bounds.origin.y + (bounds.size.height - image.size.height) * y;
                let _ = window.paint_image(bounds, image, Default::default(), data, 0, false);
            },
        ).size_full()))
    }
}

fn alignment(position: &str) -> (f32, f32) {
    match position {
        "top-left" => (0., 0.),
        "top" => (0.5, 0.),
        "top-right" => (1., 0.),
        "left" => (0., 0.5),
        "right" => (1., 0.5),
        "bottom-left" => (0., 1.),
        "bottom" => (0.5, 1.),
        "bottom-right" => (1., 1.),
        _ => (0.5, 0.5),
    }
}
