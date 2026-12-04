//! Networks list and details (not available in Docker Desktop).

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::format;
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, AnyElement, ClickEvent, Context, FontWeight, Window};

impl AppView {
    /// Containers attached to a network: (id, name, ip, running).
    pub fn network_members(&self, name: &str) -> Vec<(String, String, String, bool)> {
        self.containers
            .iter()
            .filter_map(|c| {
                c.networks()
                    .into_iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, ep)| (c.id.clone(), c.name(), ep.ip_address, c.is_running()))
            })
            .collect()
    }

    pub fn render_networks(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.networks_ui.detail.is_some() {
            return self.render_network_detail(cx);
        }
        let q = self.networks_ui.search.read(cx).text().to_lowercase();
        let focused = self.networks_ui.search.read(cx).is_focused(window);
        let mut nets: Vec<_> = self
            .networks
            .iter()
            .filter(|n| q.is_empty() || n.name.to_lowercase().contains(&q) || n.driver.contains(&q))
            .cloned()
            .collect();
        nets.sort_by(|a, b| a.is_builtin().cmp(&b.is_builtin()).reverse().then(a.name.cmp(&b.name)));
        let count = nets.len();

        let head = div()
            .h(px(36.))
            .flex_none()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(rgb(TABLE_HEAD_LINE()))
            .text_size(px(14.5))
            .font_weight(FontWeight::MEDIUM)
            .child(fixed(30.))
            .child(grow(div(), 2.2).child("Name"))
            .child(grow(div(), 0.9).child("Driver"))
            .child(grow(div(), 1.5).child("Subnet"))
            .child(grow(div(), 1.2).child("Gateway"))
            .child(grow(div(), 0.9).child("Containers"))
            .child(grow(div(), 1.1).child("Created"))
            .child(
                fixed(110.)
                    .h_full()
                    .flex()
                    .items_center()
                    .pl(px(10.))
                    .border_l_1()
                    .border_color(rgb(TABLE_HEAD_LINE()))
                    .child("Actions"),
            );

        let mut body = div()
            .id("networks-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.networks_ui.scroll)
            .flex()
            .flex_col();
        if nets.is_empty() {
            body = body.child(empty_state(Icon::Network, if self.loaded.networks { "No networks found" } else { "Loading networks…" }, "Networks let containers talk to each other."));
        }
        for (ix, n) in nets.into_iter().enumerate() {
            let members = self.network_members(&n.name);
            let in_use = !members.is_empty();
            let (id1, id2, id3, name3) = (n.id.clone(), n.id.clone(), n.id.clone(), n.name.clone());
            let builtin = n.is_builtin();
            body = body.child(
                div()
                    .id(("nrow", ix))
                    .h(px(ROW_H()))
                    .flex_none()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(TABLE_LINE()))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(ROW_HOVER())))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.networks_ui.detail = Some(id1.clone());
                        cx.notify();
                    }))
                    .child(fixed(30.).flex().items_center().pl(px(8.)).child(if in_use { status_dot(Dot::Running) } else { div().size(px(10.)) }))
                    .child(
                        grow(div(), 2.2)
                            .pr(px(10.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(link(("nname", ix), n.name.clone()))
                            .when(builtin, |d| d.child(pill("built-in", TEXT_MUTED(), SURFACE_HI())))
                            .when(n.internal, |d| d.child(pill("internal", ORANGE(), ORANGE_BG()))),
                    )
                    .child(grow(div(), 0.9).pr(px(10.)).text_color(rgb(TEXT_SECONDARY())).child(n.driver.clone()))
                    .child(grow(div(), 1.5).pr(px(10.)).child(div().truncate().child(n.subnet())))
                    .child(grow(div(), 1.2).pr(px(10.)).child(div().truncate().child(n.gateway())))
                    .child(grow(div(), 0.9).pr(px(10.)).child(format!("{}", members.len())))
                    .child(grow(div(), 1.1).pr(px(10.)).text_color(rgb(TEXT_MUTED())).child(
                        n.created.as_deref().map(format::ago_rfc3339).unwrap_or_else(|| "-".into()),
                    ))
                    .child(
                        fixed(110.)
                            .h_full()
                            .flex()
                            .items_center()
                            .pl(px(10.))
                            .border_l_1()
                            .border_color(rgb(TABLE_HEAD_LINE()))
                            .child(icon_button(("nmore", ix), Icon::More, 17., BLUE()).on_click(cx.listener(
                                move |this, e: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.menu = Some(MenuState { kind: MenuKind::Network(id2.clone()), pos: e.position() });
                                    cx.notify();
                                },
                            )))
                            .child(div().ml(px(10.)).mr(px(9.)).w(px(1.)).h(px(20.)).bg(rgb(TABLE_LINE())))
                            .child(
                                icon_button(("ndel", ix), Icon::Trash, 18., if builtin { TEXT_MUTED() } else { RED() })
                                    .when(builtin, |d| d.opacity(0.4))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        if !builtin {
                                            this.confirm(DeleteAction::Networks(vec![(id3.clone(), name3.clone())]), cx);
                                        }
                                    })),
                            ),
                    ),
            );
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(24.))
            .child(
                page_header("Networks")
                    .child(pill("NEW", BETA_TEXT(), BETA_BG()))
                    .child(div().flex_1())
                    .child(primary_button("net-create", "Create").on_click(cx.listener(|this, _, window, cx| this.open_create_network(window, cx)))),
            )
            .child(
                div()
                    .mt(px(10.))
                    .text_size(px(13.5))
                    .text_color(rgb(TEXT_MUTED()))
                    .child("See how containers are connected, which IPs they use, and clean up networks nobody uses."),
            )
            .child(
                div()
                    .mt(px(18.))
                    .mb(px(12.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(14.))
                    .child(search_field(&self.networks_ui.search, focused, 242.))
                    .child(div().flex_1())
                    .child(secondary_button("net-prune", "Clean up unused").on_click(cx.listener(|this, _, _, cx| this.confirm(DeleteAction::Prune("networks"), cx)))),
            )
            .child(head)
            .child(body)
            .child(
                div()
                    .h(px(46.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(format!("Showing {count} item{}", if count == 1 { "" } else { "s" })),
            )
            .into_any_element()
    }

    fn render_network_detail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(id) = self.networks_ui.detail.clone() else { return div().into_any_element() };
        let Some(n) = self.networks.iter().find(|n| n.id == id).cloned() else {
            return div().into_any_element();
        };
        let members = self.network_members(&n.name);
        let labels = n
            .labels
            .as_ref()
            .map(|l| {
                let mut v: Vec<String> = l.iter().map(|(k, v)| format!("{k}={v}")).collect();
                v.sort();
                v.join("\n")
            })
            .unwrap_or_default();
        let (del_id, del_name, copy_id) = (n.id.clone(), n.name.clone(), n.id.clone());
        let builtin = n.is_builtin();
        div()
            .id("network-detail")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(20.))
            .pb(px(20.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(icon_button("net-back", Icon::ArrowLeft, 20., TEXT()).on_click(cx.listener(|this, _, _, cx| {
                        this.networks_ui.detail = None;
                        cx.notify();
                    })))
                    .child(div().text_size(px(19.)).font_weight(FontWeight::SEMIBOLD).child(n.name.clone()))
                    .child(pill(n.driver.clone(), TEXT_SECONDARY(), SURFACE_HI()))
                    .when(builtin, |d| d.child(pill("built-in", TEXT_MUTED(), SURFACE_HI())))
                    .child(div().flex_1())
                    .child(secondary_button("net-copy", "Copy ID").on_click(cx.listener(move |this, _, _, cx| this.copy_to_clipboard(copy_id.clone(), "Network ID", cx))))
                    .when(!builtin, |d| {
                        d.child(danger_button("net-del", "Delete").on_click(cx.listener(move |this, _, _, cx| {
                            this.confirm(DeleteAction::Networks(vec![(del_id.clone(), del_name.clone())]), cx)
                        })))
                    }),
            )
            .child(
                div()
                    .mt(px(18.))
                    .flex()
                    .gap(px(14.))
                    .child(
                        card("DETAILS")
                            .flex_1()
                            .child(field("ID", n.id.chars().take(24).collect::<String>()))
                            .child(field("Driver", n.driver.clone()))
                            .child(field("Scope", n.scope.clone()))
                            .child(field("Subnet", n.subnet()))
                            .child(field("Gateway", n.gateway()))
                            .child(field("IPv6", if n.enable_ipv6 { "enabled" } else { "disabled" }))
                            .child(field("Internal", if n.internal { "yes (no outside access)" } else { "no" }))
                            .child(field("Attachable", if n.attachable { "yes" } else { "no" }))
                            .child(field("Created", n.created.as_deref().map(format::ago_rfc3339).unwrap_or_else(|| "-".into()))),
                    )
                    .when(!labels.is_empty(), |d| d.child(card("LABELS").flex_1().child(div().font_family(MONO()).text_size(px(12.)).child(labels.clone())))),
            )
            .child(
                div()
                    .mt(px(24.))
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("Connected containers ({})", members.len())),
            )
            .child(if members.is_empty() {
                div().mt(px(8.)).text_size(px(13.5)).text_color(rgb(TEXT_MUTED())).child("No containers are attached to this network.")
            } else {
                div().mt(px(8.)).flex().flex_col().children(members.into_iter().enumerate().map(|(ix, (cid, name, ip, running))| {
                    div()
                        .h(px(36.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .border_b_1()
                        .border_color(rgb(TABLE_LINE()))
                        .child(status_dot(if running { Dot::Running } else { Dot::Stopped }))
                        .child(grow(div(), 2.0).child(link(("net-member", ix), name).on_click(cx.listener(move |this, _, window, cx| this.open_container(cid.clone(), window, cx)))))
                        .child(grow(div(), 1.0).font_family(MONO()).text_size(px(12.5)).text_color(rgb(TEXT_SECONDARY())).child(if ip.is_empty() { "-".to_string() } else { ip }))
                }))
            })
            .into_any_element()
    }
}
