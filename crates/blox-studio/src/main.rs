//! Agent Blox Studio shell (GPUI). Deliberately NOT a Roblox Studio clone:
//! our own layout, our own declarative `world.json` format. Every edit here
//! goes through the same blox-core API the CLI (and later MCP) uses, so a
//! human and an AI agent are equal clients of the core.

use blox_core::World;
use gpui::{
    div, prelude::*, px, rgb, size, App, Bounds, Context, FocusHandle, Focusable, Render,
    Window, WindowBounds, WindowOptions,
};
use gpui_platform::application;
use std::path::PathBuf;

const BG: u32 = 0x14231a;
const PANEL: u32 = 0x1d3325;
const PANEL2: u32 = 0x24402e;
const TEXT: u32 = 0xeaf5ec;
const MUTED: u32 = 0x9db8a6;
const ACCENT: u32 = 0x66bb6a;

fn hex_to_rgb(hex: &str) -> u32 {
    u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x888888)
}

struct Studio {
    world: World,
    path: PathBuf,
    selected: Option<usize>,
    status: String,
    focus: FocusHandle,
}

impl Studio {
    fn new(path: PathBuf, cx: &mut Context<Self>) -> Self {
        let (world, status) = match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| World::from_json(&t))
        {
            Ok(w) => {
                let s = format!("Opened {}", path.display());
                (w, s)
            }
            Err(e) => (
                World::from_json(include_str!("../../../world.json")).expect("bundled world"),
                format!("Could not open {} ({e}); showing bundled world", path.display()),
            ),
        };
        Self { world, path, selected: None, status, focus: cx.focus_handle() }
    }
    fn save(&mut self) {
        match std::fs::write(&self.path, self.world.to_json() + "\n") {
            Ok(()) => self.status = format!("Saved {}", self.path.display()),
            Err(e) => self.status = format!("Save failed: {e}"),
        }
    }
}

impl Focusable for Studio {
    fn focus_handle(&self, _cx: &App) -> FocusHandle { self.focus.clone() }
}

impl Render for Studio {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target = self.world.minigame.target;
        let problems = self.world.validate();
        // Top-down preview geometry: fit ground into ~520x400 box.
        let (gw, gd) = (self.world.ground.size[0], self.world.ground.size[1]);
        let scale = (520.0 / gw).min(400.0 / gd);
        let px_of = |x: f32| (x + gw / 2.0) * scale;
        let pz_of = |z: f32| (z + gd / 2.0) * scale;

        let mut preview = div()
            .relative()
            .w(px(gw * scale))
            .h(px(gd * scale))
            .bg(rgb(hex_to_rgb(&self.world.ground.color)))
            .rounded_md()
            .overflow_hidden();
        for (i, e) in self.world.entities.iter().enumerate() {
            let selected = self.selected == Some(i);
            preview = preview.child(
                div()
                    .absolute()
                    .left(px(px_of(e.pos[0]) - e.size[0] * scale / 2.0))
                    .top(px(pz_of(e.pos[1]) - e.size[2] * scale / 2.0))
                    .w(px((e.size[0] * scale).max(4.0)))
                    .h(px((e.size[2] * scale).max(4.0)))
                    .bg(rgb(hex_to_rgb(e.roof_color.as_deref().unwrap_or(&e.color))))
                    .rounded_sm()
                    .when(selected, |d| d.border_2().border_color(rgb(0xffeb3b))),
            );
        }
        for b in &self.world.berries {
            preview = preview.child(
                div().absolute()
                    .left(px(px_of(b[0]) - 3.0)).top(px(pz_of(b[1]) - 3.0))
                    .w(px(6.0)).h(px(6.0)).rounded_full().bg(rgb(0xe53935)),
            );
        }
        // Spawn (blue) + rabbit (white)
        preview = preview
            .child(div().absolute().left(px(px_of(self.world.spawn[0]) - 5.0))
                .top(px(pz_of(self.world.spawn[1]) - 5.0)).w(px(10.0)).h(px(10.0))
                .rounded_full().bg(rgb(0x42a5f5)).border_2().border_color(rgb(0xffffff)))
            .child(div().absolute().left(px(px_of(self.world.rabbit.pos[0]) - 5.0))
                .top(px(pz_of(self.world.rabbit.pos[1]) - 5.0)).w(px(10.0)).h(px(10.0))
                .rounded_full().bg(rgb(0xffffff)).border_2().border_color(rgb(0xf8bbd0)));

        let mut explorer = div().flex().flex_col().text_sm();
        for (i, e) in self.world.entities.iter().enumerate() {
            let label = format!("{}  {}", if e.kind == "house" { "🏠" } else if e.kind == "tree" { "🌳" } else if e.kind == "bush" { "🌿" } else { "⬜" }, e.name);
            explorer = explorer.child(
                div().id(format!("entity-{i}")).px_2().py_0p5().rounded_md().cursor_pointer()
                    .when(self.selected == Some(i), |d| d.bg(rgb(PANEL2)))
                    .hover(|d| d.bg(rgb(PANEL2)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = Some(i);
                        cx.notify();
                    })),
            );
        }

        let selected_info = match self.selected.and_then(|i| self.world.entities.get(i)) {
            Some(e) => format!(
                "{}\nkind: {}\nid: {}\npos: [{:.1}, {:.1}]\nsize: [{:.1}, {:.1}, {:.1}]\ncollidable: {}",
                e.name, e.kind, e.id, e.pos[0], e.pos[1], e.size[0], e.size[1], e.size[2], e.collidable
            ),
            None => "Click an entity in Explorer.\n\nBlue dot = spawn\nWhite dot = rabbit\nRed dots = berries".to_string(),
        };

        div()
            .size_full().flex().flex_col().bg(rgb(BG)).text_color(rgb(TEXT))
            .track_focus(&self.focus)
            .child(
                div().flex().flex_row().items_center().justify_between()
                    .px_4().py_3().bg(rgb(PANEL))
                    .child(div().text_lg().font_weight(gpui::FontWeight::BOLD)
                        .child(format!("🌱 Agent Blox Studio — {}", self.world.name)))
                    .child(
                        div().id("save").px_4().py_2().rounded_full().bg(rgb(ACCENT)).cursor_pointer()
                            .text_color(rgb(0x10240f)).font_weight(gpui::FontWeight::BOLD)
                            .child("Save world.json")
                            .on_click(cx.listener(|this, _, _, cx| { this.save(); cx.notify(); })),
                    ),
            )
            .child(
                div().flex_1().flex().flex_row().gap_3().p_3().overflow_hidden()
                    .child(
                        div().w(px(220.0)).flex().flex_col().gap_2().p_3().rounded_lg().bg(rgb(PANEL))
                            .child(div().font_weight(gpui::FontWeight::BOLD).child("Explorer"))
                            .child(explorer),
                    )
                    .child(
                        div().flex_1().flex().flex_col().items_center().gap_2().p_3()
                            .rounded_lg().bg(rgb(PANEL))
                            .child(div().font_weight(gpui::FontWeight::BOLD)
                                .child("Map preview (top-down) — agents edit the same world.json via CLI"))
                            .child(preview),
                    )
                    .child(
                        div().w(px(260.0)).flex().flex_col().gap_3().p_3().rounded_lg().bg(rgb(PANEL))
                            .child(div().font_weight(gpui::FontWeight::BOLD).child("Properties"))
                            .child(div().text_sm().child(selected_info))
                            .child(div().h(px(1.0)).bg(rgb(PANEL2)))
                            .child(div().font_weight(gpui::FontWeight::BOLD).child("Minigame: Collect Berry"))
                            .child(
                                div().flex().flex_row().items_center().gap_3()
                                    .child(div().id("target-minus").px_3().py_1().rounded_full().bg(rgb(PANEL2)).cursor_pointer()
                                        .child("−")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let t = this.world.minigame.target.saturating_sub(1);
                                            let _ = this.world.set_target(t.max(1));
                                            this.status = "Target changed (unsaved)".into();
                                            cx.notify();
                                        })))
                                    .child(div().text_lg().child(format!("🍓 target: {target}")))
                                    .child(div().id("target-plus").px_3().py_1().rounded_full().bg(rgb(PANEL2)).cursor_pointer()
                                        .child("+")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let t = this.world.minigame.target + 1;
                                            let _ = this.world.set_target(t);
                                            this.status = "Target changed (unsaved)".into();
                                            cx.notify();
                                        }))),
                            )
                            .child(div().text_sm().text_color(rgb(MUTED)).child(format!(
                                "{} entities · {} berries\n{}",
                                self.world.entities.len(), self.world.berries.len(),
                                if problems.is_empty() { "✓ world valid".to_string() }
                                else { format!("⚠ {}", problems.join("; ")) }
                            ))),
                    ),
            )
            .child(
                div().px_4().py_2().bg(rgb(PANEL)).text_sm().text_color(rgb(MUTED))
                    .child(self.status.clone()),
            )
    }
}

fn main() {
    let path = std::env::args().nth(1).map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("world.json"));
    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1180.0), px(720.0)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            move |window, cx| {
                let view = cx.new(|cx| Studio::new(path.clone(), cx));
                let handle = view.read(cx).focus.clone();
                window.focus(&handle, cx);
                view
            },
        ).detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
}
