//! Activity (live engine event log) and Disk usage / cleanup pages.

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::format;
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, FontWeight, Window};
use std::collections::HashSet;

fn action_colors(kind: &str, action: &str) -> (u32, u32) {
    let a = action.split(':').next().unwrap_or(action);
    match a {
        "start" | "unpause" | "create" | "connect" | "mount" | "pull" | "tag" | "import" | "load" => (GREEN(), GREEN_BG()),
        "die" | "kill" | "oom" | "destroy" | "delete" | "untag" | "remove" => (RED_FG(), RED_BG()),
        "stop" | "pause" | "restart" | "disconnect" | "unmount" => (ORANGE(), ORANGE_BG()),
        _ if action.contains("unhealthy") => (RED_FG(), RED_BG()),
        _ if action.contains("healthy") => (GREEN(), GREEN_BG()),
        _ => {
            let _ = kind;
            (BETA_TEXT(), BETA_BG())
        }
    }
}

impl AppView {
    pub fn render_activity(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let q = self.activity_ui.search.read(cx).text().to_lowercase();
        let focused = self.activity_ui.search.read(cx).is_focused(window);
        let kind = self.activity_ui.kind;
        let paused = self.activity_ui.paused;
        let entries: Vec<ActivityEntry> = self
            .activity
            .iter()
            .filter(|e| kind.map(|k| e.kind == k).unwrap_or(true))
            .filter(|e| {
                q.is_empty()
                    || e.name.to_lowercase().contains(&q)
                    || e.action.to_lowercase().contains(&q)
                    || e.detail.to_lowercase().contains(&q)
            })
            .take(600)
            .cloned()
            .collect();
        let known: HashSet<&str> = self.containers.iter().map(|c| c.id.as_str()).collect();

        let seg = |id: &'static str, label: &'static str, k: Option<&'static str>, cx: &mut Context<Self>| {
            segment(id, label, kind == k).on_click(cx.listener(move |this, _, _, cx| {
                this.activity_ui.kind = k;
                cx.notify();
            }))
        };

        let mut list = div()
            .id("activity-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.activity_ui.scroll)
            .flex()
            .flex_col();
        if entries.is_empty() {
            list = list.child(empty_state(
                Icon::Activity,
                "No activity yet",
                "Container, image, volume and network events from the engine appear here as they happen.",
            ));
        }
        let mut last_day = String::new();
        for (ix, e) in entries.into_iter().enumerate() {
            let dt = chrono::DateTime::from_timestamp(e.time, 0)
                .map(|t| t.with_timezone(&chrono::Local));
            let day = dt.map(|t| t.format("%A, %b %e").to_string()).unwrap_or_default();
            if day != last_day {
                list = list.child(
                    div()
                        .pt(px(14.))
                        .pb(px(6.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_MUTED()))
                        .child(day.clone()),
                );
                last_day = day;
            }
            let (fg, bg) = action_colors(&e.kind, &e.action);
            let icon_kind = match e.kind.as_str() {
                "container" => Icon::Containers,
                "image" => Icon::Images,
                "volume" => Icon::Volumes,
                _ => Icon::Network,
            };
            let is_container = e.kind == "container" && known.contains(e.id.as_str());
            let id = e.id.clone();
            list = list.child(
                div()
                    .id(("act", ix))
                    .h(px(34.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .px(px(8.))
                    .border_b_1()
                    .border_color(rgb(TABLE_LINE()))
                    .text_size(px(13.5))
                    .hover(|s| s.bg(rgb(ROW_HOVER())))
                    .child(
                        div()
                            .w(px(70.))
                            .flex_none()
                            .font_family(MONO())
                            .text_size(px(12.))
                            .text_color(rgb(TEXT_MUTED()))
                            .child(dt.map(|t| t.format("%H:%M:%S").to_string()).unwrap_or_default()),
                    )
                    .child(icon(icon_kind, 15., ICON_MUTED()))
                    .child(div().w(px(150.)).flex_none().flex().child(pill(format::truncate(&e.action, 22), fg, bg)))
                    .child(
                        div().w(px(280.)).flex_none().min_w_0().child(if is_container {
                            link(("act-link", ix), e.name.clone())
                                .on_click(cx.listener(move |this, _, window, cx| this.open_container(id.clone(), window, cx)))
                                .into_any_element()
                        } else {
                            div().truncate().child(e.name.clone()).into_any_element()
                        }),
                    )
                    .child(div().flex_1().min_w_0().truncate().text_color(rgb(TEXT_MUTED())).child(e.detail.clone()))
                    .child(div().flex_none().text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child(format::ago(e.time))),
            );
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(24.))
            .pb(px(12.))
            .child(page_header("Activity").child(pill("NEW", BETA_TEXT(), BETA_BG())))
            .child(
                div()
                    .mt(px(10.))
                    .text_size(px(13.5))
                    .text_color(rgb(TEXT_MUTED()))
                    .child("A live feed of everything happening in the engine, including recent history the engine still remembers."),
            )
            .child(
                div()
                    .mt(px(18.))
                    .mb(px(8.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(14.))
                    .child(search_field(&self.activity_ui.search, focused, 242.))
                    .child(
                        segmented()
                            .child(seg("ak-all", "All", None, cx))
                            .child(seg("ak-c", "Containers", Some("container"), cx))
                            .child(seg("ak-i", "Images", Some("image"), cx))
                            .child(seg("ak-v", "Volumes", Some("volume"), cx))
                            .child(seg("ak-n", "Networks", Some("network"), cx)),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("act-pause")
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .cursor_pointer()
                            .child(toggle("act-pause-t", paused))
                            .child(div().text_size(px(13.)).text_color(rgb(ICON_MUTED())).child("Pause"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.activity_ui.paused = !this.activity_ui.paused;
                                cx.notify();
                            })),
                    )
                    .child(secondary_button("act-clear", "Clear").on_click(cx.listener(|this, _, _, cx| {
                        this.activity.clear();
                        cx.notify();
                    }))),
            )
            .child(list)
            .into_any_element()
    }

    pub fn render_disk(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(df) = self.df.clone() else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(TEXT_MUTED()))
                .child("Calculating disk usage…")
                .into_any_element();
        };
        let running: HashSet<&str> = self.containers.iter().filter(|c| c.is_running() || c.is_paused()).map(|c| c.id.as_str()).collect();
        let used_images: HashSet<&str> = self.containers.iter().map(|c| c.image_id.as_str()).collect();

        let images = df.images.clone().unwrap_or_default();
        let unused_images: Vec<_> = images.iter().filter(|i| !used_images.contains(i.id.as_str())).collect();
        let unused_size: i64 = unused_images.iter().map(|i| i.size.max(0)).sum();
        let dangling: Vec<_> = images
            .iter()
            .filter(|i| i.repo_tags.as_ref().map(|t| t.is_empty() || t.iter().all(|t| t == "<none>:<none>")).unwrap_or(true))
            .collect();
        let dangling_size: i64 = dangling.iter().map(|i| i.size.max(0)).sum();

        let stopped_size: i64 = df
            .containers
            .iter()
            .flatten()
            .filter(|c| !running.contains(c.id.as_str()))
            .filter_map(|c| c.size_rw)
            .sum();
        let stopped_count = self.containers.iter().filter(|c| !c.is_running() && !c.is_paused()).count();

        let vols = df.volumes.clone().unwrap_or_default();
        let unused_vols: Vec<_> = vols.iter().filter(|v| v.usage_data.as_ref().map(|u| u.ref_count == 0).unwrap_or(false)).collect();
        let unused_vol_size: i64 = unused_vols.iter().filter_map(|v| v.usage_data.as_ref()).map(|u| u.size.max(0)).sum();

        let build_total = df.build_cache_size();
        let build_reclaim: i64 = df.build_cache.iter().flatten().filter(|b| !b.in_use && !b.shared).map(|b| b.size.max(0)).sum();

        let parts = [
            ("Images", df.layers_size, BLUE()),
            ("Containers", df.containers_size(), GREEN()),
            ("Volumes", df.volumes_size(), ORANGE()),
            ("Build cache", build_total, 0xc678dd),
        ];
        let total: i64 = parts.iter().map(|p| p.1.max(0)).sum::<i64>().max(1);
        let reclaimable = unused_size + stopped_size + unused_vol_size + build_reclaim;

        let mut bar = div().h(px(14.)).w_full().flex().rounded(px(7.)).overflow_hidden().bg(rgb(SURFACE_HI()));
        for (_, size, color) in parts {
            let frac = size.max(0) as f32 / total as f32;
            if frac > 0.002 {
                bar = bar.child(grow(div(), frac).h_full().bg(rgb(color)));
            }
        }
        let mut legend = div().flex().gap(px(22.)).mt(px(10.)).text_size(px(13.));
        for (label, size, color) in parts {
            legend = legend.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(div().size(px(9.)).rounded_full().bg(rgb(color)))
                    .child(div().text_color(rgb(TEXT_SECONDARY())).child(label))
                    .child(div().text_color(rgb(TEXT_MUTED())).child(format::size(size))),
            );
        }

        let cat = |title: &'static str,
                   color: u32,
                   size: i64,
                   note: String,
                   reclaim: i64,
                   buttons: Vec<gpui::Stateful<gpui::Div>>| {
            let mut c = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .p(px(16.))
                .rounded(px(8.))
                .bg(rgb(SURFACE()))
                .border_1()
                .border_color(rgb(CARD_BORDER()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(div().size(px(9.)).rounded_full().bg(rgb(color)))
                        .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT_SECONDARY())).child(title)),
                )
                .child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child(format::size(size)))
                .child(div().text_size(px(12.5)).text_color(rgb(TEXT_MUTED())).child(note))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(rgb(if reclaim > 0 { GREEN() } else { TEXT_MUTED() }))
                        .child(format!("{} reclaimable", format::size(reclaim))),
                );
            let mut row = div().mt(px(6.)).flex().flex_wrap().gap(px(8.));
            for b in buttons {
                row = row.child(b.h(px(28.)).text_size(px(12.5)));
            }
            c = c.child(row);
            c
        };
        let prune = |id: &'static str, label: &'static str, what: &'static str, cx: &mut Context<Self>| {
            secondary_button(id, label).on_click(cx.listener(move |this, _, _, cx| this.confirm(DeleteAction::Prune(what), cx)))
        };

        // Largest images and volumes.
        let mut biggest_images: Vec<(String, String, i64, bool)> = Vec::new();
        for img in &self.images {
            let name = img
                .repo_tag_pairs()
                .first()
                .map(|(r, t)| format!("{r}:{t}"))
                .unwrap_or_else(|| img.short_id());
            biggest_images.push((img.id.clone(), name, img.size, used_images.contains(img.id.as_str())));
        }
        biggest_images.sort_by(|a, b| b.2.cmp(&a.2));
        let mut biggest_vols: Vec<(String, i64, bool)> = vols
            .iter()
            .map(|v| {
                let u = v.usage_data.clone().unwrap_or_default();
                (v.name.clone(), u.size.max(0), u.ref_count > 0)
            })
            .collect();
        biggest_vols.sort_by(|a, b| b.1.cmp(&a.1));

        let top_list = |title: &'static str, rows: Vec<(usize, String, i64, bool, DeleteAction)>, max: i64, cx: &mut Context<Self>| {
            let mut c = card(title).flex_1().min_w_0();
            for (ix, name, size, used, del) in rows {
                let frac = if max > 0 { size as f32 / max as f32 } else { 0.0 };
                c = c.child(
                    div()
                        .id((title, ix))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .py(px(5.))
                        .text_size(px(13.))
                        .child(if used { status_dot(Dot::Running) } else { div().size(px(10.)) })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(div().truncate().child(name))
                                .child(
                                    div()
                                        .h(px(4.))
                                        .w_full()
                                        .rounded(px(2.))
                                        .bg(rgb(SURFACE_HI()))
                                        .child(div().h_full().w(gpui::relative(frac.max(0.01))).rounded(px(2.)).bg(rgb(BLUE()))),
                                ),
                        )
                        .child(div().w(px(80.)).flex_none().text_right().text_color(rgb(TEXT_SECONDARY())).child(format::size(size)))
                        .child(
                            icon_button((title, ix + 1000), Icon::Trash, 15., if used { TEXT_MUTED() } else { RED() })
                                .when(used, |d| d.opacity(0.35))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !used {
                                        this.confirm(del.clone(), cx)
                                    }
                                })),
                        ),
                );
            }
            c
        };
        let img_max = biggest_images.first().map(|i| i.2).unwrap_or(0);
        let vol_max = biggest_vols.first().map(|v| v.1).unwrap_or(0);
        let img_rows: Vec<_> = biggest_images
            .into_iter()
            .take(8)
            .enumerate()
            .map(|(ix, (id, name, size, used))| (ix, name.clone(), size, used, DeleteAction::Images(vec![(id, name)])))
            .collect();
        let vol_rows: Vec<_> = biggest_vols
            .into_iter()
            .take(8)
            .enumerate()
            .map(|(ix, (name, size, used))| (ix, name.clone(), size, used, DeleteAction::Volumes(vec![name])))
            .collect();

        let b_img1 = prune("d-img-dangling", "Remove dangling", "images", cx);
        let b_img2 = prune("d-img-unused", "Remove all unused", "images-unused", cx);
        let b_ct = prune("d-ct", "Remove stopped", "containers", cx);
        let b_vol1 = prune("d-vol", "Remove unused anonymous", "volumes", cx);
        let b_vol2 = prune("d-vol-all", "Remove all unused", "volumes-all", cx);
        let b_build = prune("d-build", "Clear build cache", "build", cx);
        let img_list = top_list("LARGEST IMAGES", img_rows, img_max, cx);
        let vol_list = top_list("LARGEST VOLUMES", vol_rows, vol_max, cx);

        div()
            .id("disk")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.page_scroll)
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(24.))
            .pb(px(30.))
            .child(
                page_header("Disk usage")
                    .child(pill("NEW", BETA_TEXT(), BETA_BG()))
                    .child(div().flex_1())
                    .child(icon_button("disk-refresh", Icon::Refresh, 16., BLUE()).on_click(cx.listener(|this, _, _, cx| {
                        this.schedule_refresh(RefreshSet { df: true, images: true, volumes: true, containers: true, ..Default::default() }, cx)
                    }))),
            )
            .child(
                div()
                    .mt(px(20.))
                    .flex()
                    .items_baseline()
                    .gap(px(14.))
                    .child(div().text_size(px(30.)).font_weight(FontWeight::BOLD).child(format::size(total)))
                    .child(div().text_size(px(14.)).text_color(rgb(TEXT_MUTED())).child("used by Docker"))
                    .child(div().text_size(px(14.)).text_color(rgb(GREEN())).child(format!("· {} can be reclaimed", format::size(reclaimable)))),
            )
            .child(div().mt(px(14.)).child(bar))
            .child(legend)
            .child(
                div()
                    .mt(px(22.))
                    .flex()
                    .gap(px(14.))
                    .child(cat(
                        "Images",
                        BLUE(),
                        df.layers_size,
                        format!("{} images · {} unused · {} dangling", images.len(), unused_images.len(), dangling.len()),
                        unused_size.max(dangling_size),
                        vec![b_img1, b_img2],
                    ))
                    .child(cat(
                        "Containers",
                        GREEN(),
                        df.containers_size(),
                        format!("{} containers · {} stopped", self.containers.len(), stopped_count),
                        stopped_size,
                        vec![b_ct],
                    )),
            )
            .child(
                div()
                    .mt(px(14.))
                    .flex()
                    .gap(px(14.))
                    .child(cat(
                        "Volumes",
                        ORANGE(),
                        df.volumes_size(),
                        format!("{} volumes · {} unused", vols.len(), unused_vols.len()),
                        unused_vol_size,
                        vec![b_vol1, b_vol2],
                    ))
                    .child(cat(
                        "Build cache",
                        0xc678dd,
                        build_total,
                        format!("{} records", df.build_cache.as_ref().map(|b| b.len()).unwrap_or(0)),
                        build_reclaim,
                        vec![b_build],
                    )),
            )
            .child(div().mt(px(14.)).flex().gap(px(14.)).child(img_list).child(vol_list))
            .into_any_element()
    }
}
