//! The user settings panel and its transient opacity preview.
use super::{Workbench, list_widget::text_button, parse_query};
use crate::file_dialog::FileDialog;
use crate::settings_editor::ValueType;
use config::service::Target;
use gpui::{AnyElement, Bounds, Context, ImgResourceLoader, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Window, canvas, div, prelude::*, px, relative};
use serde_json::{Value, json};
use std::{cell::Cell, path::PathBuf, rc::Rc};

const PATH: &str = "editor.backgroundImage";
const OPACITY: &str = "editor.backgroundImageOpacity";
const FIT: &str = "editor.backgroundImageFit";
const POSITION: &str = "editor.backgroundImagePosition";

impl Workbench {
    pub(super) fn background_controls_enabled(&self, index: usize) -> bool {
        let editor = &self.settings_editor;
        editor.open && editor.target == Target::UserLocal && !editor.inspections[index].has_policy_value && parse_query(&editor.search.value).language_filter.is_none()
    }

    fn save_background(&mut self, key: &str, value: Value, cx: &mut Context<Self>) {
        self.settings_write_now(cx);
        let Some(index) = self.settings_editor.model.index_of(key) else { return };
        if self.background_controls_enabled(index) {
            self.settings_editor.value = None;
            self.write_setting(index, Some(value), false, cx);
        }
    }

    fn choose_background(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = FileDialog {
            title: Some("Choose Editor Background".into()),
            files: true,
            filters: vec![("Images".into(), ["png", "jpg", "jpeg", "webp", "bmp"].map(String::from).to_vec())],
            ..FileDialog::default()
        };
        let picked = self.show_open_dialog(dialog, cx);
        cx.spawn_in(window, async move |workbench, cx| {
            let Some(path) = picked.await.unwrap_or_default().into_iter().next() else { return };
            if path.is_absolute() && let Some(path) = path.to_str() {
                let _ = workbench.update(cx, |workbench, cx| workbench.save_background(PATH, json!(path), cx));
            }
        }).detach();
    }

    pub(super) fn background_controls(&self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let path = self.settings_editor.inspections[index].value.as_str().unwrap_or_default();
        let percent = self.settings_editor.background_drag.unwrap_or_else(|| (self.setting(OPACITY).as_f64().unwrap_or(0.15).clamp(0., 1.) * 100.).round() as u8);
        let fit = self.setting(FIT);
        let position = self.setting(POSITION);
        let message = if path.is_empty() {
            Some("Choose an image to preview it here.")
        } else if !std::path::Path::new(path).is_absolute() {
            Some("Enter an absolute image path.")
        } else {
            match window.use_asset::<ImgResourceLoader>(&PathBuf::from(path).into(), cx) {
                Some(Err(_)) => Some("Unable to load this image."),
                None => Some("Loading image…"),
                _ => None,
            }
        };
        let preview = div().debug_selector(|| "background-preview".into()).relative().overflow_hidden().w_full().h(px(104.)).rounded(px(5.))
            .bg(self.color("editor.background")).text_color(self.color("editor.foreground")).border_1().border_color(self.color("settings.focusedRowBorder"))
            .children(self.background_layer(self.settings_editor.background_drag, window, cx))
            .child(div().absolute().inset_0().flex().items_center().justify_center().child(message.unwrap_or("fn main() { println!(\"Hello, world!\"); }")));
        let buttons = div().flex().gap(px(8.))
            .child(text_button(self, "Choose Image…", true).id("background-choose").debug_selector(|| "background-choose".into())
                .on_click(cx.listener(|workbench, _, window, cx| workbench.choose_background(window, cx))))
            .when(!path.is_empty(), |row| row.child(text_button(self, "Remove", false).id("background-remove").debug_selector(|| "background-remove".into())
                .on_click(cx.listener(|workbench, _, _, cx| workbench.save_background(PATH, json!(""), cx)))));
        let mut modes = div().flex().gap(px(4.));
        for (key, label) in [("cover", "Cover"), ("contain", "Contain"), ("fill", "Fill")] {
            modes = modes.child(text_button(self, label, fit == key).id(key).debug_selector(move || format!("background-{key}"))
                .on_click(cx.listener(move |workbench, _, _, cx| workbench.save_background(FIT, json!(key), cx))));
        }
        let mut grid = div().flex().flex_col().gap(px(3.));
        for keys in [["top-left", "top", "top-right"], ["left", "center", "right"], ["bottom-left", "bottom", "bottom-right"]] {
            let mut row = div().flex().gap(px(3.));
            for key in keys {
                let selected = position == key;
                let cell = div().id(format!("background-position-{key}")).debug_selector(move || format!("background-position-{key}"))
                    .size(px(22.)).rounded(px(4.)).flex().items_center().justify_center()
                    .bg(self.color(if selected { "button.background" } else { "button.secondaryBackground" }))
                    .child(div().size(px(if selected { 9. } else { 5. })).rounded_full().bg(self.color(if selected { "button.foreground" } else { "button.secondaryForeground" })))
                    .when(fit != "fill", |cell| cell.cursor_pointer().hover(|s| s.bg(self.color("button.hoverBackground")))
                        .on_click(cx.listener(move |workbench, _, _, cx| workbench.save_background(POSITION, json!(key), cx))));
                row = row.child(cell);
            }
            grid = grid.child(row);
        }
        let controls = div().flex().flex_col().flex_1().min_w_0().gap(px(6.)).child(modes)
            .child(div().flex().justify_between().child("Opacity").child(format!("{percent}%")))
            .child(self.background_slider(percent, cx));
        let placement = div().flex().flex_col().items_center().gap(px(4.)).when(fit == "fill", |d| d.opacity(0.4)).child("Position").child(grid);
        div().w_full().max_w(px(420.)).flex().flex_col().gap(px(8.))
            .child(self.text_control(index, ValueType::String, window, cx))
            .child(buttons).child(preview)
            .child(div().flex().gap(px(20.)).child(controls).child(placement)).into_any_element()
    }

    fn background_slider(&self, percent: u8, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let measured = bounds.clone();
        let fraction = f32::from(percent) / 100.;
        let accent = self.color("button.background");
        let track = div().relative().flex_1().h(px(4.)).rounded_full().bg(self.color("scrollbarSlider.background"))
            .child(canvas(move |area, _, _| measured.set(area), |_, _, _, _| ()).absolute().inset_0())
            .child(div().w(relative(fraction)).h_full().rounded_full().bg(accent))
            .child(div().absolute().left(relative(fraction)).ml(px(-7.)).top(px(-5.)).size(px(14.)).rounded_full().bg(accent).border_1().border_color(self.color("foreground")));
        let value = move |x: Pixels| {
            let area = bounds.get();
            (((x - area.left()) / area.size.width).clamp(0., 1.) * 100.).round() as u8
        };
        let start = value.clone();
        let drag = value.clone();
        let finish = move |workbench: &mut Workbench, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>| {
            if workbench.settings_editor.background_drag.take().is_some() {
                workbench.save_background(OPACITY, json!(f64::from(value(event.position.x)) / 100.), cx);
                cx.notify();
            }
        };
        div().id("background-opacity").debug_selector(|| "background-opacity".into()).h(px(22.)).px(px(7.)).flex().items_center().cursor_pointer().child(track)
            .on_mouse_down(MouseButton::Left, cx.listener(move |workbench, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                workbench.settings_editor.background_drag = Some(start(event.position.x));
                cx.notify();
            }))
            .on_mouse_move(cx.listener(move |workbench, event: &MouseMoveEvent, _, cx| {
                if workbench.settings_editor.background_drag.is_some() {
                    workbench.settings_editor.background_drag = Some(drag(event.position.x));
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(finish.clone()))
            .on_mouse_up_out(MouseButton::Left, cx.listener(finish))
    }
}
