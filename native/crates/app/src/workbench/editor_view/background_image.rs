//! A fixed image below the text and decorations, clipped by the text viewport.
use super::Workbench;
use gpui::{Div, ObjectFit, div, img, prelude::*};
use serde_json::Value;
use std::path::PathBuf;

impl Workbench {
    pub(super) fn editor_background_image(&self) -> Option<Div> {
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
        if opacity == 0. {
            return None;
        }
        let fit = match user.get_value(Some("editor.backgroundImageFit")).as_ref().and_then(Value::as_str) {
            Some("contain") => ObjectFit::Contain,
            Some("fill") => ObjectFit::Fill,
            _ => ObjectFit::Cover,
        };
        // GPUI loads and caches the path asynchronously. Only the image inherits this opacity.
        Some(div().debug_selector(|| "editor-background-image".into()).absolute().inset_0().opacity(opacity).child(img(path).size_full().object_fit(fit)))
    }
}
