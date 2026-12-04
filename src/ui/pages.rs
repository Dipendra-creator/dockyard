//! Builds (build cache), Docker Hub search and Settings pages.

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::format;
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, FontWeight, Window};

impl AppView {
    pub fn render_builds(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let records = self
            .df
            .as_ref()
            .and_then(|d| d.build_cache.clone())
            .unwrap_or_default();
        let mut records = records;
        records.sort_by(|a, b| {
            let la = a.last_used_at.as_deref().and_then(format::parse_rfc3339).unwrap_or(0);
            let lb = b.last_used_at.as_deref().and_then(format::parse_rfc3339).unwrap_or(0);
            lb.cmp(&la)
        });
        let total: i64 = records.iter().map(|r| r.size.max(0)).sum();
        let reclaimable: i64 = records.iter().filter(|r| !r.in_use).map(|r| r.size.max(0)).sum();

        let mut body = div()
            .id("builds-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.page_scroll)
            .flex()
            .flex_col();
        if records.is_empty() {
            body = body.child(empty_state(
                Icon::Builds,
                if self.loaded.df { "No build cache" } else { "Loading build cache…" },
                "Build cache records from `docker build` show up here.",
            ));
        }
        for (ix, r) in records.iter().take(500).enumerate() {
            let desc = if r.description.is_empty() { r.id.clone() } else { r.description.clone() };
            body = body.child(
                div()
                    .id(("brow", ix))
                    .min_h(px(ROW_H()))
                    .flex_none()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(TABLE_LINE()))
                    .text_size(px(13.5))
                    .hover(|s| s.bg(rgb(ROW_HOVER())))
                    .child(fixed(30.).flex().items_center().pl(px(8.)).child(if r.in_use {
                        status_dot(Dot::Running)
                    } else {
                        div().size(px(10.))
                    }))
                    .child(grow(div(), 4.0).pr(px(12.)).child(div().truncate().child(desc)))
                    .child(grow(div(), 1.0).pr(px(10.)).text_color(rgb(TEXT_MUTED())).child(r.kind.clone()))
                    .child(grow(div(), 0.9).pr(px(10.)).child(format::size(r.size)))
                    .child(grow(div(), 1.1).pr(px(10.)).text_color(rgb(TEXT_MUTED())).child(
                        r.last_used_at.as_deref().map(format::ago_rfc3339).unwrap_or_else(|| "-".into()),
                    ))
                    .child(grow(div(), 0.6).text_color(rgb(TEXT_MUTED())).child(format!("{}", r.usage_count)))
                    .child(grow(div(), 0.6).text_color(rgb(TEXT_MUTED())).child(if r.shared { "yes" } else { "no" })),
            );
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(24.))
            .child(page_header("Builds"))
            .child(
                div()
                    .mt(px(12.))
                    .flex()
                    .border_b_1()
                    .border_color(rgb(TABLE_LINE()))
                    .child(tab("b-cache", "Build cache", true)),
            )
            .child(
                div()
                    .mt(px(18.))
                    .mb(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(18.))
                    .text_size(px(14.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_color(rgb(GREEN())).child(format::size(total)))
                    .child(div().text_color(rgb(TEXT_MUTED())).child(format!(
                        "{} records · {} reclaimable",
                        records.len(),
                        format::size(reclaimable)
                    )))
                    .child(div().flex_1())
                    .child(icon_button("b-refresh", Icon::Refresh, 15., BLUE()).on_click(cx.listener(|this, _, _, cx| {
                        this.schedule_refresh(RefreshSet { df: true, ..Default::default() }, cx)
                    })))
                    .child(secondary_button("b-prune", "Clean up build cache").on_click(cx.listener(|this, _, _, cx| {
                        this.confirm(DeleteAction::Prune("build"), cx)
                    }))),
            )
            .child(
                div()
                    .h(px(36.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(TABLE_HEAD_LINE()))
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(fixed(30.))
                    .child(grow(div(), 4.0).child("Step"))
                    .child(grow(div(), 1.0).child("Type"))
                    .child(grow(div(), 0.9).child("Size"))
                    .child(grow(div(), 1.1).child("Last used"))
                    .child(grow(div(), 0.6).child("Uses"))
                    .child(grow(div(), 0.6).child("Shared")),
            )
            .child(body)
            .child(div().h(px(16.)).flex_none())
            .into_any_element()
    }

    pub fn render_hub(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let focused = self.hub_ui.search.read(cx).is_focused(window);
        let mut body = div()
            .id("hub-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.hub_ui.scroll)
            .flex()
            .flex_col();
        match (&self.hub_ui.results, self.hub_ui.loading) {
            (_, true) => body = body.child(div().p(px(20.)).text_color(rgb(TEXT_MUTED())).child("Searching Docker Hub…")),
            (None, false) => {
                body = body.child(empty_state(
                    Icon::Hub,
                    "Search Docker Hub",
                    "Find images on Docker Hub, then pull or run them locally. Press Enter to search.",
                ))
            }
            (Some(Err(e)), false) => body = body.child(div().p(px(20.)).text_color(rgb(RED())).child(e.clone())),
            (Some(Ok(list)), false) if list.is_empty() => {
                body = body.child(empty_state(Icon::Search, "No results", "Try a different search term."))
            }
            (Some(Ok(list)), false) => {
                for (ix, r) in list.iter().enumerate() {
                    let (pull, run) = (r.name.clone(), r.name.clone());
                    body = body.child(
                        div()
                            .id(("hub", ix))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(16.))
                            .py(px(12.))
                            .px(px(4.))
                            .border_b_1()
                            .border_color(rgb(TABLE_LINE()))
                            .hover(|s| s.bg(rgb(ROW_HOVER())))
                            .child(icon(Icon::Images, 26., ICON_MUTED()))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(div().text_size(px(14.5)).font_weight(FontWeight::SEMIBOLD).child(r.name.clone()))
                                            .when(r.is_official, |d| {
                                                d.child(
                                                    div()
                                                        .px(px(6.))
                                                        .rounded(px(3.))
                                                        .bg(rgb(GREEN_BG()))
                                                        .text_color(rgb(GREEN()))
                                                        .text_size(px(10.5))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .child("Docker Official Image"),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .text_color(rgb(TEXT_MUTED()))
                                            .truncate()
                                            .child(if r.description.is_empty() {
                                                "No description".to_string()
                                            } else {
                                                r.description.clone()
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_size(px(13.))
                                    .text_color(rgb(TEXT_MUTED()))
                                    .child(icon(Icon::Star, 13., ORANGE()))
                                    .child(format!("{}", r.star_count)),
                            )
                            .child(secondary_button(("hub-pull", ix), "Pull").on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.open_pull_modal(Some(pull.clone()), window, cx);
                                    this.submit_pull(cx);
                                },
                            )))
                            .child(primary_button(("hub-run", ix), "Run").on_click(cx.listener(
                                move |this, _, window, cx| this.open_run_modal(run.clone(), window, cx),
                            ))),
                    );
                }
            }
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(24.))
            .child(page_header("Docker Hub"))
            .child(
                div()
                    .mt(px(20.))
                    .mb(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(search_field(&self.hub_ui.search, focused, 460.))
                    .child(primary_button("hub-search", "Search").on_click(cx.listener(|this, _, _, cx| {
                        let t = this.hub_ui.search.read(cx).text().to_string();
                        this.search_hub(t, cx);
                    }))),
            )
            .child(body)
            .into_any_element()
    }
}
