//! Small reusable building blocks styled after Docker Desktop.

use crate::assets::Icon;
use crate::theme::*;
use gpui::{
    canvas, div, fill, point, prelude::*, px, rgb, rgba, size, svg, AnyElement, Bounds, Div,
    ElementId, Entity, Hsla, PathBuilder, SharedString, Stateful, Svg,
};

use super::text_input::TextInput;

pub fn icon(i: Icon, sz: f32, color: u32) -> Svg {
    svg()
        .path(i.path())
        .size(px(sz))
        .flex_none()
        .text_color(rgb(color))
}

/// Sets flex-grow with a zero basis so siblings share space by weight.
pub fn grow(mut d: Div, weight: f32) -> Div {
    d.style().flex_grow = Some(weight);
    d.style().flex_shrink = Some(1.0);
    d.style().flex_basis = Some(px(0.).into());
    d.min_w_0().overflow_hidden()
}

pub fn fixed(w: f32) -> Div {
    div().w(px(w)).flex_none()
}

pub fn beta_badge() -> Div {
    div()
        .px(px(5.))
        .h(px(15.))
        .flex()
        .items_center()
        .rounded(px(3.))
        .bg(rgb(BETA_BG()))
        .text_color(rgb(BETA_TEXT()))
        .text_size(px(10.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child("BETA")
}

pub fn checkbox(id: impl Into<ElementId>, checked: bool, partial: bool) -> Stateful<Div> {
    let on = checked || partial;
    div()
        .id(id)
        .size(px(15.))
        .flex_none()
        .rounded(px(2.))
        .border_1()
        .border_color(rgb(if on { BLUE() } else { CHECKBOX_BORDER() }))
        .when(on, |d| d.bg(rgb(BLUE())))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.border_color(rgb(BLUE())))
        .when(checked, |d| d.child(icon(Icon::Check, 11., TEXT())))
        .when(partial && !checked, |d| d.child(icon(Icon::Minus, 11., TEXT())))
}

pub fn toggle(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(27.))
        .h(px(14.))
        .flex_none()
        .rounded_full()
        .bg(rgb(if on { TOGGLE_ON() } else { CHECKBOX_BORDER() }))
        .relative()
        .cursor_pointer()
        .child(
            div()
                .absolute()
                .top(px(-2.))
                .left(px(if on { 11. } else { -1. }))
                .size(px(18.))
                .rounded_full()
                .bg(rgb(if on { BLUE() } else { TOGGLE_KNOB() }))
                .shadow_sm(),
        )
}

pub fn icon_button(id: impl Into<ElementId>, i: Icon, sz: f32, color: u32) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(sz + 14.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(|s| s.bg(rgba(HOVER_OVERLAY())))
        .active(|s| s.bg(rgba(ACTIVE_OVERLAY())))
        .child(icon(i, sz, color))
}

pub fn primary_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(32.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(px(4.))
        .bg(rgb(BLUE()))
        .text_color(rgb(TEXT()))
        .text_size(px(13.5))
        .font_weight(gpui::FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|s| s.bg(rgb(BLUE_HOVER())))
        .child(label.into())
}

pub fn secondary_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(32.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(BLUE()))
        .text_color(rgb(BLUE()))
        .text_size(px(13.5))
        .font_weight(gpui::FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|s| s.bg(rgba(accent_alpha(0x1f))))
        .child(label.into())
}

pub fn danger_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(32.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .bg(rgb(RED()))
        .text_color(rgb(TEXT()))
        .text_size(px(13.5))
        .font_weight(gpui::FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|s| s.bg(rgb(RED_HOVER())))
        .child(label.into())
}

pub fn link(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .min_w_0()
        .truncate()
        .text_color(rgb(BLUE()))
        .underline()
        .cursor_pointer()
        .hover(|s| s.text_color(rgb(BLUE_HOVER())))
        .child(text.into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dot {
    Running,
    Stopped,
    Partial,
    Paused,
    Error,
}

pub fn status_dot(state: Dot) -> Div {
    let base = div().size(px(10.)).flex_none().rounded_full();
    match state {
        Dot::Running => base.bg(rgb(GREEN())),
        Dot::Stopped => base.border_1().border_color(rgb(TEXT_MUTED())),
        Dot::Paused => base.bg(rgb(ORANGE())),
        Dot::Error => base.bg(rgb(RED())),
        Dot::Partial => base
            .border_1()
            .border_color(rgb(GREEN()))
            .flex()
            .justify_start()
            .overflow_hidden()
            .child(div().w(px(4.)).h_full().bg(rgb(GREEN()))),
    }
}

pub fn page_header(title: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .child(
            div()
                .text_size(px(18.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT()))
                .child(title.to_string()),
        )
}

pub fn give_feedback(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(12.5))
        .text_color(rgb(BLUE()))
        .cursor_pointer()
        .child(div().underline().child("Give feedback"))
        .child(icon(Icon::External, 11., BLUE()))
}

/// Search field with a magnifier icon, styled like Docker Desktop's.
pub fn search_field(input: &Entity<TextInput>, focused: bool, width: f32) -> Div {
    div()
        .w(px(width))
        .h(px(33.5))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(if focused { INPUT_FOCUS() } else { INPUT_BORDER() }))
        .text_size(px(14.))
        .text_color(rgb(TEXT()))
        .child(icon(Icon::Search, 16., TEXT()))
        .child(input.clone())
}

/// A labeled text field used in dialogs.
pub fn form_field(label: &str, input: &Entity<TextInput>, focused: bool, hint: Option<&str>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(12.5))
                .text_color(rgb(TEXT_SECONDARY()))
                .child(label.to_string()),
        )
        .child(
            div()
                .h(px(34.))
                .flex()
                .items_center()
                .px(px(10.))
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(if focused { INPUT_FOCUS() } else { INPUT_BORDER() }))
                .bg(rgb(CONTENT_BG()))
                .text_size(px(13.5))
                .text_color(rgb(TEXT()))
                .child(input.clone()),
        )
        .when_some(hint, |d, h| {
            d.child(
                div()
                    .text_size(px(11.5))
                    .text_color(rgb(TEXT_MUTED()))
                    .child(h.to_string()),
            )
        })
}

pub fn menu_panel() -> Div {
    div()
        .min_w(px(200.))
        .py(px(6.))
        .rounded(px(6.))
        .bg(rgb(MENU_BG()))
        .border_1()
        .border_color(rgb(MENU_BORDER()))
        .shadow_lg()
        .flex()
        .flex_col()
        .text_size(px(13.5))
        .text_color(rgb(TEXT()))
}

pub fn menu_item(
    id: impl Into<ElementId>,
    i: Option<Icon>,
    label: impl Into<SharedString>,
    danger: bool,
) -> Stateful<Div> {
    let color = if danger { RED() } else { TEXT() };
    div()
        .id(id)
        .h(px(32.))
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(10.))
        .text_color(rgb(color))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(MENU_HOVER())))
        .when_some(i, |d, i| d.child(icon(i, 15., if danger { RED() } else { ICON_MUTED() })))
        .child(label.into())
}

pub fn menu_separator() -> Div {
    div().my(px(5.)).h(px(1.)).bg(rgb(MENU_BORDER()))
}

pub fn empty_state(i: Icon, title: &str, body: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .py(px(60.))
        .child(icon(i, 44., TEXT_MUTED()))
        .child(
            div()
                .text_size(px(16.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT()))
                .child(title.to_string()),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_center()
                .text_size(px(13.5))
                .text_color(rgb(TEXT_MUTED()))
                .child(body.to_string()),
        )
}

pub fn tab(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(40.))
        .px(px(4.))
        .mr(px(22.))
        .flex()
        .items_center()
        .border_b_2()
        .border_color(if active {
            rgb(BLUE()).into()
        } else {
            Hsla::transparent_black()
        })
        .text_size(px(14.))
        .text_color(rgb(if active { TEXT() } else { TEXT_MUTED() }))
        .when(active, |d| d.font_weight(gpui::FontWeight::MEDIUM))
        .cursor_pointer()
        .hover(|s| s.text_color(rgb(TEXT())))
        .child(label.into())
}

pub fn kv_row(key: &str, value: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_start()
        .py(px(7.))
        .border_b_1()
        .border_color(rgb(TABLE_LINE()))
        .text_size(px(13.5))
        .child(
            div()
                .w(px(190.))
                .flex_none()
                .text_color(rgb(TEXT_MUTED()))
                .child(key.to_string()),
        )
        .child(div().flex_1().min_w_0().text_color(rgb(TEXT())).child(value.into()))
}

/// A simple area/line chart drawn with GPUI paths. `values` are plotted
/// right-aligned over `capacity` slots so the chart scrolls as data arrives.
pub fn line_chart(values: Vec<f32>, capacity: usize, max: f32, color: u32) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<gpui::Pixels>, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let left = f32::from(bounds.left());
            let top = f32::from(bounds.top());
            for i in 0..=4 {
                let y = top + h * i as f32 / 4.0;
                window.paint_quad(fill(
                    Bounds::new(point(px(left), px(y)), size(px(w), px(1.))),
                    rgba(GRID()),
                ));
            }
            if values.len() < 2 || w <= 0.0 {
                return;
            }
            let max = if max <= 0.0 { 1.0 } else { max };
            let cap = capacity.max(2) as f32;
            let step = w / (cap - 1.0);
            let start = cap - values.len() as f32;
            let pts: Vec<(f32, f32)> = values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let x = left + (start + i as f32) * step;
                    let y = top + h - (v / max).clamp(0.0, 1.0) * (h - 2.0) - 1.0;
                    (x, y)
                })
                .collect();

            let mut area = PathBuilder::fill();
            area.move_to(point(px(pts[0].0), px(top + h)));
            for (x, y) in &pts {
                area.line_to(point(px(*x), px(*y)));
            }
            area.line_to(point(px(pts[pts.len() - 1].0), px(top + h)));
            area.close();
            if let Ok(path) = area.build() {
                window.paint_path(path, rgba((color << 8) | 0x2e));
            }

            let mut line = PathBuilder::stroke(px(1.5));
            line.move_to(point(px(pts[0].0), px(pts[0].1)));
            for (x, y) in pts.iter().skip(1) {
                line.line_to(point(px(*x), px(*y)));
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .size_full()
    .into_any_element()
}

/// A compact line chart without grid lines, for table rows.
pub fn sparkline(values: Vec<f32>, capacity: usize, max: f32, color: u32) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<gpui::Pixels>, _, window, _| {
            if values.len() < 2 {
                return;
            }
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let left = f32::from(bounds.left());
            let top = f32::from(bounds.top());
            let max = if max <= 0.0 { 1.0 } else { max };
            let cap = capacity.max(2) as f32;
            let step = w / (cap - 1.0);
            let start = cap - values.len() as f32;
            let mut line = PathBuilder::stroke(px(1.2));
            for (i, v) in values.iter().enumerate() {
                let x = left + (start + i as f32) * step;
                let y = top + h - (v / max).clamp(0.0, 1.0) * (h - 2.0) - 1.0;
                if i == 0 {
                    line.move_to(point(px(x), px(y)));
                } else {
                    line.line_to(point(px(x), px(y)));
                }
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .size_full()
    .into_any_element()
}

/// Small rounded label, e.g. "unhealthy".
pub fn pill(text: impl Into<SharedString>, fg: u32, bg: u32) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .h(px(17.))
        .flex()
        .items_center()
        .rounded(px(9.))
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(px(11.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .child(text.into())
}

/// Segmented control button.
pub fn segment(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(28.))
        .px(px(11.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.5))
        .cursor_pointer()
        .when(active, |d| d.bg(rgb(SELECTED_BG())).text_color(rgb(TEXT())))
        .when(!active, |d| d.text_color(rgb(TEXT_MUTED())).hover(|s| s.text_color(rgb(TEXT()))))
        .child(label.into())
}

pub fn segmented() -> Div {
    div()
        .flex()
        .items_center()
        .rounded(px(5.))
        .border_1()
        .border_color(rgb(INPUT_BORDER()))
        .overflow_hidden()
}

/// A titled card used by overview/dashboard pages.
pub fn card(title: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(16.))
        .rounded(px(8.))
        .bg(rgb(SURFACE()))
        .border_1()
        .border_color(rgb(CARD_BORDER()))
        .child(
            div()
                .mb(px(8.))
                .text_size(px(12.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT_MUTED()))
                .child(title.into()),
        )
}

/// Compact key/value row for cards.
pub fn field(key: &str, value: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .py(px(4.))
        .text_size(px(13.))
        .child(div().w(px(130.)).flex_none().text_color(rgb(TEXT_MUTED())).child(key.to_string()))
        .child(div().flex_1().min_w_0().text_color(rgb(TEXT())).child(value.into()))
}
