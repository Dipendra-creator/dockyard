//! Images list and image details.

use super::components::*;
use super::container_detail::code_view;
use crate::app::*;
use crate::assets::Icon;
use crate::format;
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, AnyElement, ClickEvent, Context, Div, FontWeight, Window};
use std::collections::HashSet;
use std::rc::Rc;

const W_CHECK: f32 = 44.;
const W_DOT: f32 = 30.;
const W_ACTIONS: f32 = 148.;

pub struct ImageRow {
    pub key: String,
    pub id: String,
    pub repo: String,
    pub tag: String,
    pub created: i64,
    pub size: i64,
    pub in_use: bool,
}

impl AppView {
    pub fn image_rows(&self, query: &str) -> Vec<ImageRow> {
        let used: HashSet<&str> = self.containers.iter().map(|c| c.image_id.as_str()).collect();
        let q = query.to_lowercase();
        let mut rows: Vec<ImageRow> = Vec::new();
        for img in &self.images {
            for (repo, tag) in img.repo_tag_pairs() {
                let row = ImageRow {
                    key: format!("{}|{}:{}", img.id, repo, tag),
                    id: img.id.clone(),
                    repo,
                    tag,
                    created: img.created,
                    size: img.size,
                    in_use: used.contains(img.id.as_str()),
                };
                if q.is_empty()
                    || row.repo.to_lowercase().contains(&q)
                    || row.tag.to_lowercase().contains(&q)
                    || img.short_id().starts_with(&q)
                {
                    rows.push(row);
                }
            }
        }
        let (key, asc) = self.images_ui.sort;
        rows.sort_by(|a, b| {
            let o = match key {
                SortKey::Tag => a.tag.cmp(&b.tag),
                SortKey::Id => a.id.cmp(&b.id),
                SortKey::Created => a.created.cmp(&b.created),
                SortKey::Size => a.size.cmp(&b.size),
                _ => a.repo.to_lowercase().cmp(&b.repo.to_lowercase()).then(a.tag.cmp(&b.tag)),
            };
            if asc {
                o
            } else {
                o.reverse()
            }
        });
        rows
    }

    fn image_header_cell(&self, id: &'static str, label: &'static str, key: SortKey, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let (k, asc) = self.images_ui.sort;
        div()
            .id(id)
            .h_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .child(label)
            .when(k == key, |d| d.child(icon(if asc { Icon::ArrowUp } else { Icon::ArrowDown }, 15., BLUE())))
            .on_click(cx.listener(move |this, _, _, cx| {
                let (k, asc) = this.images_ui.sort;
                this.images_ui.sort = if k == key { (key, !asc) } else { (key, true) };
                cx.notify();
            }))
    }

    pub fn render_images(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let q = self.images_ui.search.read(cx).text().to_string();
        let rows = self.image_rows(&q);
        let focused = self.images_ui.search.read(cx).is_focused(window);
        let total: i64 = self.images.iter().map(|i| i.size.max(0)).sum();
        let used_ids: HashSet<&str> = self.containers.iter().map(|c| c.image_id.as_str()).collect();
        let in_use: i64 = self
            .images
            .iter()
            .filter(|i| used_ids.contains(i.id.as_str()))
            .map(|i| i.size.max(0))
            .sum();
        let selected: Vec<String> = self.images_ui.selected.iter().cloned().collect();
        let all_keys: Vec<String> = rows.iter().map(|r| r.key.clone()).collect();
        let all_selected = !all_keys.is_empty() && all_keys.iter().all(|k| self.images_ui.selected.contains(k));
        let some_selected = !selected.is_empty();
        let last_refresh = self.images_ui.last_refresh;
        let updates = self.image_updates.values().filter(|s| **s == UpdateState::Available).count();

        let header = div()
            .h(px(36.))
            .flex_none()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(rgb(TABLE_HEAD_LINE()))
            .text_size(px(14.5))
            .font_weight(FontWeight::MEDIUM)
            .child(fixed(W_CHECK).flex().items_center().pl(px(15.)).child(
                checkbox("i-all", all_selected, some_selected && !all_selected).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if all_selected || some_selected {
                            this.images_ui.selected.clear();
                        } else {
                            this.images_ui.selected.extend(all_keys.iter().cloned());
                        }
                        cx.notify();
                    },
                )),
            ))
            .child(fixed(W_DOT))
            .child(grow(div(), 2.0).h_full().child(self.image_header_cell("ih-name", "Name", SortKey::Name, cx)))
            .child(grow(div(), 1.0).h_full().child(self.image_header_cell("ih-tag", "Tag", SortKey::Tag, cx)))
            .child(grow(div(), 1.1).h_full().child(self.image_header_cell("ih-id", "Image ID", SortKey::Id, cx)))
            .child(grow(div(), 1.1).h_full().child(self.image_header_cell("ih-created", "Created", SortKey::Created, cx)))
            .child(grow(div(), 0.9).h_full().child(self.image_header_cell("ih-size", "Size", SortKey::Size, cx)))
            .child(
                fixed(W_ACTIONS)
                    .h_full()
                    .flex()
                    .items_center()
                    .pl(px(10.))
                    .border_l_1()
                    .border_color(rgb(TABLE_HEAD_LINE()))
                    .child("Actions"),
            );

        let mut body = div()
            .id("images-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.images_ui.scroll)
            .flex()
            .flex_col();
        if rows.is_empty() {
            body = body.child(if self.images.is_empty() {
                empty_state(Icon::Images, "No images yet", "Pull an image from Docker Hub to get started.")
            } else {
                empty_state(Icon::Search, "No images found", "Try a different search.")
            });
        }
        let row_count = rows.len();
        for (ix, r) in rows.into_iter().enumerate() {
            body = body.child(self.render_image_row(ix, r, cx));
        }

        let sel_for_delete = selected.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(24.))
            .child(
                page_header("Images").child(
                    give_feedback("i-feedback")
                        .on_click(cx.listener(|_, _, _, cx| cx.open_url("https://github.com/docker/desktop-feedback"))),
                ),
            )
            .child(
                div()
                    .mt(px(12.))
                    .flex()
                    .border_b_1()
                    .border_color(rgb(TABLE_LINE()))
                    .child(tab("img-local", "Local", true))
                    .child(tab("img-hub", "My Hub", false).on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Hub, cx)))),
            )
            .child(
                div()
                    .mt(px(18.))
                    .flex()
                    .items_center()
                    .gap(px(18.))
                    .text_size(px(14.))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(4.))
                            .child(div().font_weight(FontWeight::SEMIBOLD).text_color(rgb(GREEN())).child(format::size(in_use)))
                            .child(div().text_color(rgb(TEXT_MUTED())).child(format!("/ {} in use", format::size(total)))),
                    )
                    .child(div().text_color(rgb(TEXT_MUTED())).child(format!("{} images", self.images.len())))
                    .when(updates > 0, |d| {
                        d.child(pill(format!("{updates} update{} available", if updates == 1 { "" } else { "s" }), BETA_TEXT(), BETA_BG()))
                            .child(link("img-update-all", "Update all").on_click(cx.listener(|this, _, _, cx| this.pull_updates(cx))))
                    })
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(TEXT_MUTED()))
                            .child(format!("Last refresh: {}", format::ago(last_refresh))),
                    )
                    .child(
                        icon_button("img-refresh", Icon::Refresh, 15., BLUE()).on_click(cx.listener(|this, _, _, cx| {
                            this.schedule_refresh(RefreshSet { images: true, containers: true, df: true, ..Default::default() }, cx)
                        })),
                    ),
            )
            .child(
                div()
                    .mt(px(16.))
                    .mb(px(12.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(14.))
                    .child(search_field(&self.images_ui.search, focused, 242.))
                    .child(div().flex_1())
                    .when(some_selected, |d| {
                        d.child(div().text_size(px(13.5)).text_color(rgb(TEXT_MUTED())).child(format!("{} selected", selected.len())))
                            .child(danger_button("img-bulk-delete", "Delete").on_click(cx.listener(move |this, _, _, cx| {
                                let list = sel_for_delete
                                    .iter()
                                    .map(|k| {
                                        let (id, name) = k.split_once('|').unwrap_or((k, k));
                                        (id.to_string(), name.to_string())
                                    })
                                    .collect();
                                this.confirm(DeleteAction::Images(list), cx);
                            })))
                    })
                    .child(
                        secondary_button("img-updates", if self.checking_updates { "Checking…" } else { "Check for updates" })
                            .when(self.checking_updates, |d| d.opacity(0.6))
                            .on_click(cx.listener(|this, _, _, cx| this.check_image_updates(cx))),
                    )
                    .child(secondary_button("img-prune", "Clean up").on_click(cx.listener(|this, _, _, cx| {
                        this.confirm(DeleteAction::Prune("images"), cx)
                    })))
                    .child(primary_button("img-pull", "Pull").on_click(cx.listener(|this, _, window, cx| {
                        this.open_pull_modal(None, window, cx)
                    }))),
            )
            .child(header)
            .child(body)
            .child(
                div()
                    .h(px(46.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(format!("Showing {row_count} item{}", if row_count == 1 { "" } else { "s" })),
            )
            .into_any_element()
    }

    fn render_image_row(&self, ix: usize, r: ImageRow, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.images_ui.selected.contains(&r.key);
        let ref_name = if r.tag == "<none>" {
            r.id.clone()
        } else {
            format!("{}:{}", r.repo, r.tag)
        };
        let (key, id, repo, tag) = (r.key.clone(), r.id.clone(), r.repo.clone(), r.tag.clone());
        let (id2, repo2, tag2) = (id.clone(), repo.clone(), tag.clone());
        let run_ref = ref_name.clone();
        let menu_ref = ref_name.clone();
        let menu_id = id.clone();
        let del_name = ref_name.clone();
        let del_id = id.clone();
        let short = r.id.trim_start_matches("sha256:").chars().take(12).collect::<String>();

        div()
            .id(("irow", ix))
            .group("irow")
            .h(px(ROW_H()))
            .flex_none()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(rgb(TABLE_LINE()))
            .text_size(px(14.5))
            .cursor_pointer()
            .when(selected, |d| d.bg(rgb(ROW_SELECTED())))
            .when(!selected, |d| d.hover(|s| s.bg(rgb(ROW_HOVER()))))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_image(id2.clone(), repo2.clone(), tag2.clone(), cx)
            }))
            .child(fixed(W_CHECK).flex().items_center().pl(px(15.)).child(
                checkbox(("isel", ix), selected, false).on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if !this.images_ui.selected.remove(&key) {
                        this.images_ui.selected.insert(key.clone());
                    }
                    cx.notify();
                })),
            ))
            .child(
                fixed(W_DOT)
                    .flex()
                    .items_center()
                    .child(if r.in_use { status_dot(Dot::Running) } else { div().size(px(10.)) }),
            )
            .child(
                grow(div(), 2.0)
                    .pr(px(10.))
                    .flex()
                    .child(link(("iname", ix), r.repo.clone()).on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.open_image(id.clone(), repo.clone(), tag.clone(), cx)
                    }))),
            )
            .child({
                let reference = format!("{}:{}", r.repo, r.tag);
                let state = self.image_updates.get(&reference).cloned();
                let pull_ref = reference.clone();
                grow(div(), 1.0)
                    .pr(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().min_w_0().truncate().child(r.tag.clone()))
                    .when_some(state, |d, st| match st {
                        UpdateState::Available => d.child(
                            div()
                                .id(("upd", ix))
                                .cursor_pointer()
                                .child(pill("update", BETA_TEXT(), BETA_BG()))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.open_pull_modal(Some(pull_ref.clone()), window, cx);
                                    this.submit_pull(cx);
                                })),
                        ),
                        UpdateState::UpToDate => d.child(icon(Icon::Check, 12., GREEN())),
                        UpdateState::Checking => d.child(div().text_size(px(11.)).text_color(rgb(TEXT_MUTED())).child("checking…")),
                        UpdateState::Unknown(_) => d,
                    })
            })
            .child(grow(div(), 1.1).pr(px(10.)).child(div().truncate().child(short)))
            .child(grow(div(), 1.1).pr(px(10.)).child(div().truncate().child(format::ago(r.created))))
            .child(grow(div(), 0.9).pr(px(10.)).child(div().truncate().child(format::size(r.size))))
            .child(
                fixed(W_ACTIONS)
                    .h_full()
                    .flex()
                    .items_center()
                    .pl(px(10.))
                    .border_l_1()
                    .border_color(rgb(TABLE_HEAD_LINE()))
                    .child(icon_button(("irun", ix), Icon::Play, 19., BLUE()).on_click(cx.listener(
                        move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.open_run_modal(run_ref.clone(), window, cx)
                        },
                    )))
                    .child(div().w(px(9.)))
                    .child(icon_button(("imore", ix), Icon::More, 17., BLUE()).on_click(cx.listener(
                        move |this, e: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.menu = Some(MenuState {
                                kind: MenuKind::Image(menu_id.clone(), menu_ref.clone()),
                                pos: e.position(),
                            });
                            cx.notify();
                        },
                    )))
                    .child(div().ml(px(14.)).mr(px(13.)).w(px(1.)).h(px(20.)).bg(rgb(TABLE_LINE())))
                    .child(icon_button(("idel", ix), Icon::Trash, 18., RED()).on_click(cx.listener(
                        move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.confirm(DeleteAction::Images(vec![(del_id.clone(), del_name.clone())]), cx)
                        },
                    ))),
            )
            .into_any_element()
    }

    /// Pulls every image that has an update available, one after another.
    pub fn pull_updates(&mut self, cx: &mut Context<Self>) {
        let refs: Vec<String> = self
            .image_updates
            .iter()
            .filter(|(_, s)| **s == UpdateState::Available)
            .map(|(r, _)| r.clone())
            .collect();
        if refs.is_empty() {
            return;
        }
        for r in &refs {
            self.image_updates.insert(r.clone(), UpdateState::Checking);
        }
        self.push_notification(NotifyKind::Info, format!("Pulling {} updated images…", refs.len()), cx);
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        crate::worker::spawn(move || {
            for r in refs {
                let state = match docker.pull_image(&r, |_| {}) {
                    Ok(()) => {
                        crate::worker::notify(&tx, NotifyKind::Success, format!("Updated {r}"));
                        UpdateState::UpToDate
                    }
                    Err(e) => {
                        crate::worker::notify(&tx, NotifyKind::Error, format!("Couldn't update {r}: {e}"));
                        UpdateState::Unknown(e.to_string())
                    }
                };
                crate::worker::send(&tx, Msg::Update(r, state));
            }
            crate::worker::send(&tx, Msg::Refresh(RefreshSet { images: true, df: true, ..Default::default() }));
        });
    }

    pub fn render_image_detail(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(d) = self.image_detail.as_ref() else {
            return div().into_any_element();
        };
        let img = self.images.iter().find(|i| i.id == d.id).cloned();
        let size = img.as_ref().map(|i| i.size).unwrap_or(0);
        let created = img.as_ref().map(|i| i.created).unwrap_or(0);
        let ref_name = if d.tag == "<none>" || d.tag.is_empty() {
            d.id.clone()
        } else {
            format!("{}:{}", d.name, d.tag)
        };
        let short = d.id.trim_start_matches("sha256:").chars().take(12).collect::<String>();
        let in_use: Vec<(String, String)> = self
            .containers
            .iter()
            .filter(|c| c.image_id == d.id)
            .map(|c| (c.id.clone(), c.name()))
            .collect();
        let tab_sel = d.tab;
        let os_arch = d
            .inspect
            .as_ref()
            .map(|v| {
                format!(
                    "{}/{}",
                    v["Os"].as_str().unwrap_or("?"),
                    v["Architecture"].as_str().unwrap_or("?")
                )
            })
            .unwrap_or_default();

        let content: AnyElement = match tab_sel {
            ImageTab::Inspect => div()
                .flex_1()
                .min_h_0()
                .rounded(px(4.))
                .bg(rgb(CODE_BG()))
                .border_1()
                .border_color(rgb(TABLE_LINE()))
                .overflow_hidden()
                .child(code_view("img-inspect", Rc::new(d.inspect_lines.clone()), &d.inspect_scroll, "Loading…"))
                .into_any_element(),
            ImageTab::Layers => {
                let mut list = div()
                    .id("layers")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&d.scroll)
                    .flex()
                    .flex_col()
                    .text_size(px(13.));
                list = list.child(
                    div()
                        .h(px(34.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .border_b_1()
                        .border_color(rgb(TABLE_HEAD_LINE()))
                        .font_weight(FontWeight::MEDIUM)
                        .child(fixed(46.).pl(px(10.)).child("#"))
                        .child(grow(div(), 5.0).child("Layer"))
                        .child(grow(div(), 0.9).child("Size"))
                        .child(grow(div(), 1.0).child("Created")),
                );
                match &d.history {
                    None => list = list.child(div().p(px(14.)).text_color(rgb(TEXT_MUTED())).child("Loading…")),
                    Some(Err(e)) => list = list.child(div().p(px(14.)).text_color(rgb(RED())).child(e.clone())),
                    Some(Ok(h)) => {
                        let n = h.len();
                        for (ix, layer) in h.iter().rev().enumerate() {
                            let cmd = layer
                                .created_by
                                .trim_start_matches("/bin/sh -c #(nop) ")
                                .trim_start_matches("/bin/sh -c ")
                                .replace('\t', " ");
                            list = list.child(
                                div()
                                    .min_h(px(32.))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .border_b_1()
                                    .border_color(rgb(TABLE_LINE()))
                                    .child(fixed(46.).pl(px(10.)).text_color(rgb(TEXT_MUTED())).child(format!("{}", ix + 1)))
                                    .child(
                                        grow(div(), 5.0)
                                            .pr(px(12.))
                                            .py(px(6.))
                                            .font_family(MONO())
                                            .text_size(px(12.))
                                            .child(format::truncate(&cmd, 400)),
                                    )
                                    .child(grow(div(), 0.9).child(if layer.size > 0 { format::size(layer.size) } else { "0 B".into() }))
                                    .child(grow(div(), 1.0).text_color(rgb(TEXT_MUTED())).child(format::ago(layer.created))),
                            );
                        }
                        let _ = n;
                    }
                }
                list.into_any_element()
            }
        };

        let (run_ref, pull_ref, del_id, del_name, copy_id) =
            (ref_name.clone(), ref_name.clone(), d.id.clone(), ref_name.clone(), d.id.clone());
        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(20.))
            .pb(px(16.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .child(icon_button("img-back", Icon::ArrowLeft, 20., TEXT()).mt(px(-2.)).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.image_detail = None;
                            cx.notify();
                        },
                    )))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(div().text_size(px(19.)).font_weight(FontWeight::SEMIBOLD).truncate().child(ref_name.clone()))
                                    .when(!in_use.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .px(px(7.))
                                                .py(px(1.))
                                                .rounded(px(10.))
                                                .bg(rgb(GREEN_BG()))
                                                .text_color(rgb(GREEN()))
                                                .text_size(px(11.5))
                                                .child("In use"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(16.))
                                    .text_size(px(13.))
                                    .text_color(rgb(TEXT_MUTED()))
                                    .child(
                                        div()
                                            .id("img-copy-id")
                                            .flex()
                                            .items_center()
                                            .gap(px(5.))
                                            .cursor_pointer()
                                            .child(short)
                                            .child(icon(Icon::Copy, 12., TEXT_MUTED()))
                                            .on_click(cx.listener(move |this, _, _, cx| this.copy_to_clipboard(copy_id.clone(), "Image ID", cx))),
                                    )
                                    .child(format::size(size))
                                    .child(format!("Created {}", format::ago(created)))
                                    .when(!os_arch.is_empty(), |d| d.child(os_arch.clone())),
                            ),
                    )
                    .child(primary_button("img-run", "Run").on_click(cx.listener(move |this, _, window, cx| {
                        this.open_run_modal(run_ref.clone(), window, cx)
                    })))
                    .child(secondary_button("img-pull-latest", "Pull").on_click(cx.listener(move |this, _, window, cx| {
                        this.open_pull_modal(Some(pull_ref.clone()), window, cx);
                        this.submit_pull(cx);
                    })))
                    .child(icon_button("img-del", Icon::Trash, 18., RED()).on_click(cx.listener(move |this, _, _, cx| {
                        this.confirm(DeleteAction::Images(vec![(del_id.clone(), del_name.clone())]), cx)
                    }))),
            )
            .when(!in_use.is_empty(), |d| {
                d.child(
                    div()
                        .mt(px(12.))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .child(div().text_color(rgb(TEXT_MUTED())).child("Used by:"))
                        .children(in_use.iter().enumerate().map(|(ix, (id, name))| {
                            let id = id.clone();
                            link(("img-used-by", ix), name.clone())
                                .on_click(cx.listener(move |this, _, window, cx| this.open_container(id.clone(), window, cx)))
                        })),
                )
            })
            .child(
                div()
                    .mt(px(14.))
                    .flex()
                    .flex_none()
                    .border_b_1()
                    .border_color(rgb(TABLE_LINE()))
                    .child(tab("itab-layers", "Image layers", tab_sel == ImageTab::Layers).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(d) = this.image_detail.as_mut() {
                            d.tab = ImageTab::Layers;
                        }
                        cx.notify();
                    })))
                    .child(tab("itab-inspect", "Inspect", tab_sel == ImageTab::Inspect).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(d) = this.image_detail.as_mut() {
                            d.tab = ImageTab::Inspect;
                        }
                        cx.notify();
                    }))),
            )
            .child(div().flex_1().min_h_0().pt(px(12.)).flex().flex_col().child(content))
            .into_any_element()
    }
}
