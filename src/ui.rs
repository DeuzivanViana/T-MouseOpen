//! User interface (egui), "Graphite" layout: dark monochrome theme, a sidebar with
//! the pages and the battery, readout tiles and cards with their Apply row at the bottom.

use crate::protocol::{self as p, ButtonAction, ButtonMap, Command, DpiColors, DpiConfig, LightingConfig, PowerConfig, SensorConfig, Status, DPI_STAGES};
use crate::state::Saved;
use crate::worker::{Event, Request, Worker};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Shadow, Stroke, StrokeKind, Vec2};
use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};

// ------------------------------------------------------------------ theme
// Monochrome palette: blacks and grays, near-white accent.
const BG: Color32 = Color32::from_rgb(0x05, 0x05, 0x05);
const SIDEBAR: Color32 = Color32::from_rgb(0x08, 0x08, 0x08);
const CARD: Color32 = Color32::from_rgb(0x0d, 0x0d, 0x0d);
const CARD_HI: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
const HOVER: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);
const BORDER: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1e);
const BORDER_HI: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3a);
const WELL: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
const TEXT: Color32 = Color32::from_rgb(0xed, 0xed, 0xed);
const MUTED: Color32 = Color32::from_rgb(0x86, 0x86, 0x86);
const FAINT: Color32 = Color32::from_rgb(0x55, 0x55, 0x55);
const ACCENT: Color32 = Color32::from_rgb(0xed, 0xed, 0xed);
const ON_ACCENT: Color32 = Color32::from_rgb(0x05, 0x05, 0x05);
const OK: Color32 = Color32::from_rgb(0x4a, 0xb8, 0x86);
const WARN: Color32 = Color32::from_rgb(0xd9, 0xa4, 0x41);
const BAD: Color32 = Color32::from_rgb(0xe0, 0x5a, 0x52);
const GAP: f32 = 12.0;
const RADIUS: u8 = 12;

pub fn apply_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.window_stroke = Stroke::new(1.0, BORDER_HI);
    v.window_corner_radius = CornerRadius::same(14);
    v.window_shadow = Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(200) };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(180) };
    v.menu_corner_radius = CornerRadius::same(10);
    v.extreme_bg_color = WELL;
    v.faint_bg_color = CARD_HI;
    v.selection.bg_fill = Color32::from_rgb(0xbd, 0xbd, 0xbd);
    v.selection.stroke = Stroke::new(1.0, ON_ACCENT);
    v.hyperlink_color = ACCENT;
    v.override_text_color = Some(TEXT);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(8);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.bg_fill = CARD_HI;
    v.widgets.inactive.weak_bg_fill = CARD_HI;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.bg_fill = HOVER;
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_HI);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT);
    // "active" also sets the strong (bold) text color, so it must stay light.
    v.widgets.active.bg_fill = BORDER_HI;
    v.widgets.active.weak_bg_fill = BORDER_HI;
    v.widgets.active.bg_stroke = Stroke::new(1.0, MUTED);
    v.widgets.active.fg_stroke = Stroke::new(1.5, TEXT);
    v.widgets.open.bg_fill = HOVER;
    v.widgets.open.weak_bg_fill = HOVER;
    v.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_HI);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        s.spacing.button_padding = Vec2::new(14.0, 6.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.slider_rail_height = 4.0;
        use egui::TextStyle::*;
        s.text_styles.insert(Body, FontId::proportional(13.5));
        s.text_styles.insert(Button, FontId::proportional(13.5));
        s.text_styles.insert(Small, FontId::proportional(11.5));
        s.text_styles.insert(Heading, FontId::proportional(18.0));
        s.text_styles.insert(Monospace, FontId::monospace(12.5));
    });
}

// ------------------------------------------------------------------ building blocks

/// Card frame: inner margin + border = 2 * 18 + 2.
const CARD_CHROME: f32 = 38.0;
/// Minimum space between a card's body and its footer (the Apply row).
const FOOTER_GAP: f32 = 14.0;
const SIDEBAR_W: f32 = 224.0;

fn card_frame() -> Frame {
    Frame::NONE
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::same(18))
}

/// Card title row: bold title, optional muted hint on the right.
fn card_title(ui: &mut egui::Ui, title: &str, hint: Option<&str>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(14.5).strong().color(TEXT));
        if let Some(h) = hint {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(h).size(11.5).color(MUTED));
            });
        }
    });
}

/// Small uppercase caption (column headers, tile captions).
fn caption(text: &str) -> RichText {
    RichText::new(text.to_uppercase()).size(10.5).strong().color(MUTED)
}

/// Small rounded chip with text.
fn pill_label(ui: &mut egui::Ui, text: &str, color: Color32) {
    Frame::NONE
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(color));
        });
}

/// Key/value row with a hairline under it.
fn kv(ui: &mut egui::Ui, k: &str, v: impl Into<RichText>) {
    ui.horizontal(|ui| {
        ui.set_min_height(30.0);
        ui.label(RichText::new(k).color(MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(v.into()));
    });
    let r = ui.min_rect();
    let y = ui.cursor().top() - 2.0;
    ui.painter().line_segment([pos2(r.left(), y), pos2(r.right(), y)], Stroke::new(1.0, BORDER));
}

fn status_dot(ui: &mut egui::Ui, col: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 5.0, col.gamma_multiply(0.25));
    ui.painter().circle_filled(r.center(), 3.2, col);
}

/// Phone-style battery: rounded body, terminal nub, level fill and a bolt while charging.
fn battery_icon(ui: &mut egui::Ui, pct: u8, charging: bool, level: Color32) {
    use egui::Shape;
    let (rect, _) = ui.allocate_exact_size(vec2(34.0, 17.0), egui::Sense::hover());
    let painter = ui.painter();
    let body = Rect::from_min_size(rect.min, vec2(30.0, 17.0));
    let nub = Rect::from_center_size(pos2(body.right() + 2.2, body.center().y), vec2(3.0, 7.0));
    painter.rect_stroke(body, CornerRadius::same(5), Stroke::new(1.4, MUTED), StrokeKind::Inside);
    painter.rect_filled(nub, CornerRadius { nw: 0, sw: 0, ne: 2, se: 2 }, MUTED);
    let inner = body.shrink(2.8);
    let w = inner.width() * (pct.min(100) as f32 / 100.0);
    if w > 0.5 {
        let fill = Rect::from_min_size(inner.min, vec2(w.max(2.0), inner.height()));
        painter.rect_filled(fill, CornerRadius::same(3), level);
    }
    if charging {
        let c = body.center();
        // Bolt as two convex triangles (a single bolt polygon is concave).
        let upper = vec![pos2(c.x + 2.0, c.y - 6.5), pos2(c.x - 4.0, c.y + 1.1), pos2(c.x + 0.8, c.y + 1.1)];
        let lower = vec![pos2(c.x - 0.8, c.y - 1.1), pos2(c.x + 4.0, c.y - 1.1), pos2(c.x - 2.0, c.y + 6.5)];
        painter.add(Shape::convex_polygon(upper, TEXT, Stroke::NONE));
        painter.add(Shape::convex_polygon(lower, TEXT, Stroke::NONE));
    }
}

/// App mark: a mouse outline.
fn logo(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(22.0, 30.0), egui::Sense::hover());
    let p = ui.painter();
    let body = Rect::from_center_size(r.center(), vec2(14.0, 22.0));
    p.rect_stroke(body, CornerRadius::same(7), Stroke::new(1.6, TEXT), StrokeKind::Middle);
    p.line_segment([pos2(body.center().x, body.top() + 4.0), pos2(body.center().x, body.top() + 8.5)], Stroke::new(1.6, TEXT));
}

/// On/off switch. Returns true when toggled.
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> bool {
    let size = vec2(30.0, 16.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let track = CARD_HI.lerp_to_gamma(ACCENT, t);
    let stroke = if resp.hovered() { BORDER_HI } else { BORDER };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(8), track);
    p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, stroke.lerp_to_gamma(ACCENT, t)), StrokeKind::Inside);
    let x = egui::lerp((rect.left() + 8.0)..=(rect.right() - 8.0), t);
    p.circle_filled(pos2(x, rect.center().y), 5.0, MUTED.lerp_to_gamma(ON_ACCENT, t));
    resp.changed()
}

/// Stage number; clickable when `enabled`. The active stage is drawn bright.
fn stage_number(ui: &mut egui::Ui, n: usize, active: bool, enabled: bool) -> egui::Response {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), sense);
    let col = if active || (enabled && resp.hovered()) {
        TEXT
    } else if enabled {
        MUTED
    } else {
        FAINT
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, n.to_string(), FontId::proportional(13.0), col);
    if enabled && !active {
        resp.on_hover_text("Make this the active stage")
    } else {
        resp
    }
}

/// LED color dot.
fn color_dot(ui: &mut egui::Ui, rgb: [u8; 3], on: bool) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
    let c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    ui.painter().circle_filled(r.center(), 5.0, if on { c } else { c.gamma_multiply(0.35) });
}

fn primary(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).color(ON_ACCENT).strong())
        .fill(ACCENT)
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(84.0, 32.0))
}

fn secondary(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).color(TEXT))
        .fill(CARD_HI)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, 32.0))
}

/// Readout tile: caption, big value with unit, and a sub line.
fn tile(ui: &mut egui::Ui, caption_text: &str, value: &str, unit: &str, sub: &str) {
    card_frame().inner_margin(Margin::symmetric(18, 16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(caption(caption_text));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new(value).size(30.0).strong().color(TEXT));
            if !unit.is_empty() {
                ui.label(RichText::new(unit).size(13.0).color(MUTED));
            }
        });
        ui.label(RichText::new(sub).small().color(MUTED));
    });
}

/// Sidebar navigation row.
fn nav_item(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), egui::Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::same(8), CARD_HI);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(8), CARD);
    }
    let col = if selected || resp.hovered() { TEXT } else { MUTED };
    p.text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(13.5), col);
    resp
}

// ------------------------------------------------------------------ app

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Performance,
    Buttons,
    Sensor,
    Lighting,
    Device,
}

impl Tab {
    const ALL: [Tab; 5] = [Tab::Performance, Tab::Buttons, Tab::Lighting, Tab::Sensor, Tab::Device];
    fn name(self) -> &'static str {
        match self {
            Tab::Performance => "Performance",
            Tab::Buttons => "Buttons",
            Tab::Sensor => "Sensor & power",
            Tab::Lighting => "Lighting",
            Tab::Device => "Device",
        }
    }
    fn subtitle(self) -> &'static str {
        match self {
            Tab::Performance => "How fast and how far the cursor moves.",
            Tab::Buttons => "What each button does and the DPI indicator colors.",
            Tab::Sensor => "Tracking options, sleep timer and click debounce.",
            Tab::Lighting => "Effect, speed and brightness of the mouse lighting.",
            Tab::Device => "Receiver details and factory reset.",
        }
    }
}

/// Commands waiting for the user's OK before they are sent.
struct Confirm {
    title: String,
    body: String,
    cmds: Vec<Command>,
    danger: bool,
}

enum Conn {
    Searching(String),
    Connected { name: String, version: String },
}

pub struct App {
    tx: Sender<Request>,
    rx: Receiver<Event>,
    conn: Conn,
    status: Option<Status>,
    saved: Saved,
    polling_choice: u16,
    dpi: DpiConfig,
    busy: bool,
    toast: Option<(String, Color32)>,
    log: VecDeque<String>,
    show_log: bool,
    confirm: Option<Confirm>,
    /// First step of the factory-reset confirmation.
    reset_armed: bool,
    first_status: bool,
    /// Commands sent to the worker and not answered yet, in order.
    pending: VecDeque<Command>,
    tab: Tab,
    buttons: ButtonMap,
    dpi_colors: DpiColors,
    lift_off: u8,
    debounce: u8,
    lighting: LightingConfig,
    power: PowerConfig,
    sensor: SensorConfig,
    /// Natural heights measured on the previous frame (left column, right column).
    natural: (f32, f32),
    /// Height of the row above the cards (readouts or notice) on the previous frame.
    tiles_h: f32,
    /// Height of the sidebar's bottom block (battery + connection) on the previous frame.
    sidebar_bottom_h: f32,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        demo: bool,
        initial: Option<Box<dyn crate::device::Backend>>,
        sudo_mode: bool,
        note: Option<String>,
    ) -> Self {
        apply_theme(&cc.egui_ctx);
        let (req_tx, req_rx) = channel();
        let (ev_tx, ev_rx) = channel();
        let ctx = cc.egui_ctx.clone();
        Worker::spawn(req_rx, ev_tx, Box::new(move || ctx.request_repaint()), demo, initial, sudo_mode);
        let saved = Saved::load();
        let mut app = Self {
            tx: req_tx,
            rx: ev_rx,
            conn: Conn::Searching("Looking for the receiver…".into()),
            status: None,
            polling_choice: saved.polling_hz.unwrap_or(1000),
            dpi: saved.dpi.unwrap_or_default(),
            buttons: saved.buttons.unwrap_or_default(),
            dpi_colors: saved.dpi_colors.unwrap_or_default(),
            lift_off: saved.lift_off_mm.unwrap_or(p::LIFT_OFF_DEFAULT_MM),
            debounce: saved.debounce_ms.unwrap_or(p::DEBOUNCE_DEFAULT_MS),
            lighting: saved.lighting.unwrap_or_default(),
            power: saved.power.unwrap_or_default(),
            sensor: saved.sensor.unwrap_or_default(),
            tab: Tab::Performance,
            saved,
            busy: false,
            toast: None,
            log: VecDeque::new(),
            show_log: false,
            confirm: None,
            reset_armed: false,
            first_status: true,
            pending: VecDeque::new(),
            natural: (0.0, 0.0),
            tiles_h: 0.0,
            sidebar_bottom_h: 0.0,
        };
        if let Some(n) = note {
            app.push_log(n);
        }
        app
    }

    fn push_log(&mut self, s: String) {
        let t = time_hms();
        self.log.push_back(format!("{t}  {s}"));
        while self.log.len() > 300 {
            self.log.pop_front();
        }
    }

    fn handle_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Event::Searching(msg) => {
                    if !matches!(&self.conn, Conn::Searching(m) if *m == msg) {
                        self.push_log(msg.clone());
                    }
                    self.conn = Conn::Searching(msg);
                }
                Event::Connected { name, version } => {
                    self.push_log(format!("connected: {name} (version {version})"));
                    self.conn = Conn::Connected { name, version };
                    self.first_status = true;
                }
                Event::Disconnected(msg) => {
                    self.push_log(format!("disconnected: {msg}"));
                    self.conn = Conn::Searching(format!("Disconnected: {msg}"));
                    self.status = None;
                    self.busy = false;
                    self.pending.clear();
                }
                Event::Status(st) => {
                    if self.status.map(|s| s.raw) != Some(st.raw) {
                        self.push_log(format!("status 04: {}", p::hex(&st.raw)));
                    }
                    if self.first_status {
                        self.first_status = false;
                        if let Some(hz) = st.polling_hz() {
                            self.polling_choice = hz;
                        }
                        if (st.dpi_stage() as usize) < DPI_STAGES {
                            self.dpi.active = st.dpi_stage();
                            self.dpi.enabled_mask |= 1 << st.dpi_stage();
                        }
                    }
                    self.status = Some(st);
                }
                Event::Sent { label, frames, ok } => {
                    for (f, a) in &frames {
                        self.push_log(format!("SET 06: {}", p::hex(&f[..29])));
                        self.push_log(format!("ack 06: {}", p::hex(&a[..4])));
                    }
                    let cmd = self.pending.pop_front();
                    if ok {
                        self.toast = Some((format!("{label} applied"), OK));
                        match cmd {
                            Some(Command::Polling(hz)) => self.saved.polling_hz = Some(hz),
                            Some(Command::Dpi(c)) => self.saved.dpi = Some(c),
                            Some(Command::Buttons(b)) => self.saved.buttons = Some(b),
                            Some(Command::DpiColors(c)) => self.saved.dpi_colors = Some(c),
                            Some(Command::LiftOff(mm)) => self.saved.lift_off_mm = Some(mm),
                            Some(Command::Lighting(l)) => self.saved.lighting = Some(l),
                            Some(Command::Power(pw)) => self.saved.power = Some(pw),
                            Some(Command::Sensor(se)) => self.saved.sensor = Some(se),
                            Some(Command::Debounce(ms)) => self.saved.debounce_ms = Some(ms),
                            Some(Command::FactoryReset) => {
                                // The mouse is back to its own defaults: forget what we stored.
                                self.saved = Saved::default();
                                self.dpi = DpiConfig::default();
                                self.buttons = ButtonMap::default();
                                self.dpi_colors = DpiColors::default();
                                self.lift_off = p::LIFT_OFF_DEFAULT_MM;
                                self.debounce = p::DEBOUNCE_DEFAULT_MS;
                                self.lighting = LightingConfig::default();
                                self.power = PowerConfig::default();
                                self.sensor = SensorConfig::default();
                                self.first_status = true;
                            }
                            None => {}
                        }
                        self.saved.store();
                    } else {
                        self.toast = Some((format!("{label}: the mouse did not acknowledge"), BAD));
                        // The worker stops a batch at the first failure.
                        self.pending.clear();
                    }
                    self.busy = !self.pending.is_empty();
                }
                Event::Log(s) => self.push_log(s),
                Event::Error(s) => {
                    // A rejected command also ends its batch.
                    self.pending.clear();
                    self.busy = false;
                    self.toast = Some((s.clone(), BAD));
                    self.push_log(format!("error: {s}"));
                }
            }
        }
    }

    fn send(&mut self, cmds: Vec<Command>) {
        if cmds.is_empty() {
            return;
        }
        self.pending.extend(cmds.iter().cloned());
        self.busy = true;
        self.toast = None;
        let _ = self.tx.send(Request::Send(cmds));
    }

    /// Sends commands straight away (every command has been verified on the mouse).
    fn request(&mut self, cmds: Vec<Command>) {
        self.send(cmds);
    }

    /// Connected and the mouse has reported its status at least once (2.4G link is up).
    fn ready(&self) -> bool {
        matches!(self.conn, Conn::Connected { .. }) && self.status.is_some()
    }

    // -------------------------------------------------------------- layout pieces

    /// Draws a card at least `min_height` tall (outer): title, body, then the footer
    /// pushed to the bottom edge. Returns the natural outer height, so columns can be
    /// equalized on the next frame.
    #[allow(clippy::too_many_arguments)]
    fn card(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        hint: Option<&str>,
        min_height: f32,
        body: impl FnOnce(&mut Self, &mut egui::Ui),
        footer: impl FnOnce(&mut Self, &mut egui::Ui),
    ) -> f32 {
        let mut natural = 0.0;
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Left-aligned (not justified) layout, so wrapped text keeps normal word spacing.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            card_title(ui, title, hint);
            ui.add_space(10.0);
            body(self, ui);
            // Footer height measured on the previous frame.
            let fid = egui::Id::NULL.with(("card_footer_h", title));
            let footer_h: f32 = ui.data(|d| d.get_temp(fid)).unwrap_or(0.0);
            let body_h = ui.cursor().top() - ui.min_rect().top();
            natural = body_h + FOOTER_GAP + footer_h + CARD_CHROME;
            ui.add_space(FOOTER_GAP + (min_height - natural).max(0.0));
            let y0 = ui.cursor().top();
            footer(self, ui);
            let h = (ui.min_rect().bottom() - y0).max(0.0);
            if (h - footer_h).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(fid, h));
                ui.ctx().request_repaint();
            }
            });
        });
        natural
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            logo(ui);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("TMouseOpen").size(14.5).strong().color(TEXT));
                ui.label(RichText::new("YDX-GM009 · 2.4G").size(11.0).color(MUTED));
            });
        });
        ui.add_space(22.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        for t in Tab::ALL {
            if nav_item(ui, t.name(), self.tab == t).clicked() {
                self.tab = t;
                self.reset_armed = false;
            }
        }
        // Battery card and connection line sit at the bottom (their height is from last frame).
        ui.add_space((ui.available_height() - self.sidebar_bottom_h).max(12.0));
        let y0 = ui.cursor().top();
        ui.spacing_mut().item_spacing.y = 6.0;
        Frame::NONE
            .fill(CARD)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(CornerRadius::same(RADIUS))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(caption("Battery"));
                match self.status {
                    Some(st) => {
                        let b = st.battery();
                        let col = if b <= 15 { BAD } else if b <= 35 { WARN } else { OK };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            battery_icon(ui, b, st.charge_state() == 1, col);
                            ui.label(RichText::new(format!("{b}%")).size(18.0).strong().color(TEXT));
                        });
                        ui.label(RichText::new(st.charge_text()).small().color(MUTED));
                    }
                    None => {
                        ui.label(RichText::new("—").size(18.0).strong().color(MUTED));
                        ui.label(RichText::new("No report from the mouse").small().color(MUTED));
                    }
                }
            });
        ui.add_space(8.0);
        let (txt, col) = match &self.conn {
            Conn::Connected { name, .. } if self.status.is_some() => (format!("Connected · {}", short_node(name)), OK),
            Conn::Connected { name, .. } => (format!("Waiting for the mouse · {}", short_node(name)), WARN),
            Conn::Searching(m) => (m.clone(), BAD),
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            status_dot(ui, col);
            ui.label(RichText::new(txt).size(11.5).color(MUTED));
        });
        let h = ui.min_rect().bottom() - y0;
        if (h - self.sidebar_bottom_h).abs() > 0.5 {
            self.sidebar_bottom_h = h;
            ui.ctx().request_repaint();
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(self.tab.name()).size(22.0).strong().color(TEXT));
                ui.label(RichText::new(self.tab.subtitle()).color(MUTED));
            });
            if let (Some(st), Conn::Connected { version, .. }) = (self.status, &self.conn) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    pill_label(ui, &format!("{} · firmware {version}", st.sensor_name()), MUTED);
                });
            }
        });
    }

    /// Shown in place of the readouts while there is no status from the mouse.
    fn waiting_notice(&mut self, ui: &mut egui::Ui) {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let searching = matches!(self.conn, Conn::Searching(_));
                let col = if searching { BAD } else { WARN };
                ui.add(egui::Spinner::new().size(18.0).color(col));
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    if searching {
                        ui.label(RichText::new("No receiver connected").color(BAD));
                        ui.label(RichText::new("Plug in the 2.4G receiver. If it is plugged in, check the permissions (udev rule or sudo -E).").small().color(MUTED));
                    } else {
                        ui.label(RichText::new("Waiting for the first status report from the mouse (up to ~5 s).").color(WARN));
                        ui.label(RichText::new("If it takes longer, move the mouse to wake it up.").small().color(MUTED));
                    }
                });
                if let Some(hz) = self.saved.polling_hz {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        pill_label(ui, &format!("Last applied polling rate · {hz} Hz"), MUTED);
                    });
                }
            });
        });
    }

    /// Readouts row on the Performance page: polling, DPI and lift-off at a glance.
    fn readouts(&mut self, ui: &mut egui::Ui) {
        let Some(st) = self.status else { return };
        ui.spacing_mut().item_spacing.x = GAP;
        ui.columns_const(|[c1, c2, c3]| {
            let hz = st.polling_hz().map(|h| h.to_string()).unwrap_or_else(|| format!("0x{:02x}", st.polling_code()));
            let max = st.max_polling().map(|h| format!("Receiver max {h} Hz")).unwrap_or_else(|| "Receiver max ?".into());
            tile(c1, "Polling rate", &hz, "Hz", &max);
            let stage = st.dpi_stage();
            let dpi = self.saved.dpi.map(|d| d.stages[stage.min(6) as usize]);
            let dpi_txt = dpi.map(|d| d.to_string()).unwrap_or_else(|| "—".into());
            tile(c2, "DPI", &dpi_txt, "DPI", &format!("Stage {} of {DPI_STAGES}", stage + 1));
            let (lod, sub) = match self.saved.lift_off_mm {
                Some(mm) => (mm.to_string(), "Last applied by this app"),
                None => ("—".into(), "Not set by this app yet"),
            };
            tile(c3, "Lift-off", &lod, "mm", sub);
        });
    }

    fn polling_card(&mut self, ui: &mut egui::Ui, min_height: f32) -> f32 {
        self.card(
            ui,
            "Polling rate",
            None,
            min_height,
            |s, ui| {
                // Segmented control: only the rates this receiver accepts (status byte 8), like the official software.
                let max = s.status.and_then(|st| st.max_polling()).unwrap_or(1000);
                Frame::NONE
                    .fill(WELL)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(3))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        let rates: Vec<u16> = p::POLLING.iter().map(|(hz, _)| *hz).filter(|hz| *hz <= max).collect();
                        let n = rates.len().max(1) as f32;
                        let w = ((ui.available_width() - 3.0 * (n - 1.0)) / n).floor();
                        ui.horizontal(|ui| {
                            for hz in rates {
                                let sel = s.polling_choice == hz;
                                let btn = egui::Button::new(RichText::new(hz.to_string()).strong().color(if sel { ON_ACCENT } else { MUTED }))
                                    .fill(if sel { ACCENT } else { Color32::TRANSPARENT })
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(w, 32.0));
                                if ui.add(btn).clicked() {
                                    s.polling_choice = hz;
                                }
                            }
                        });
                    });
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!("How often the mouse reports its position to the PC. Higher rates feel smoother and use more battery. This receiver accepts up to {max} Hz."))
                        .small()
                        .color(MUTED),
                );
            },
            |s, ui| {
                let supported = s.status.is_some_and(|st| st.supports_polling(s.polling_choice));
                let enabled = s.ready() && !s.busy && supported;
                ui.horizontal(|ui| {
                    if ui.add_enabled(enabled, primary("Apply")).clicked() {
                        s.request(vec![Command::Polling(s.polling_choice)]);
                    }
                });
            },
        )
    }

    fn device_card(&mut self, ui: &mut egui::Ui, min_height: f32) -> f32 {
        self.card(
            ui,
            "Device",
            None,
            min_height,
            |s, ui| {
                let link = match &s.conn {
                    Conn::Connected { name, .. } => RichText::new(name.as_str()),
                    Conn::Searching(_) => RichText::new("not connected").color(BAD),
                };
                kv(ui, "Receiver", link);
                match s.status {
                    Some(st) => {
                        kv(ui, "Sensor", st.sensor_name());
                        if let Conn::Connected { version, .. } = &s.conn {
                            kv(ui, "Firmware (likely)", version.as_str());
                        }
                        kv(ui, "Receiver max rate", st.max_polling().map(|h| format!("{h} Hz")).unwrap_or_else(|| "?".into()));
                        kv(ui, "Battery", format!("{}% · {}", st.battery(), st.charge_text()));
                    }
                    None => {
                        kv(ui, "Sensor", RichText::new("—").color(MUTED));
                    }
                }
                let hz = s.saved.polling_hz.map(|h| format!("{h} Hz")).unwrap_or_else(|| "—".into());
                kv(ui, "Last applied polling rate", RichText::new(hz).color(MUTED));
            },
            |_, _| {},
        )
    }

    fn dpi_card(&mut self, ui: &mut egui::Ui, min_height: f32) -> f32 {
        let sensor_ok = self.status.map(|s| s.sensor_code() == p::PAW3311);
        self.card(
            ui,
            "DPI stages",
            Some("The DPI button cycles enabled stages"),
            min_height,
            |s, ui| {
                egui::Grid::new("dpi").num_columns(4).spacing(Vec2::new(14.0, 6.0)).min_row_height(30.0).show(ui, |ui| {
                    ui.label(caption("On"));
                    ui.label(caption("#"));
                    ui.label(caption("Value"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(caption("LED")));
                    ui.end_row();
                    for i in 0..DPI_STAGES {
                        let bit = 1u8 << i;
                        let mut on = s.dpi.enabled_mask & bit != 0;
                        if toggle(ui, &mut on) {
                            if on {
                                s.dpi.enabled_mask |= bit;
                            } else if s.dpi.enabled_mask & !bit & 0x7F != 0 {
                                s.dpi.enabled_mask &= !bit;
                                if s.dpi.active as usize == i {
                                    s.dpi.active = s.dpi.enabled_mask.trailing_zeros() as u8;
                                }
                            }
                        }
                        let on = s.dpi.enabled_mask & bit != 0;
                        let active = s.dpi.active as usize == i;
                        if stage_number(ui, i + 1, active, on).clicked() && on {
                            s.dpi.active = i as u8;
                        }
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(on, |ui| {
                                let v = &mut s.dpi.stages[i];
                                let text = RichText::new(format!("{v} DPI")).strong().color(if on { TEXT } else { FAINT });
                                egui::ComboBox::from_id_salt(("dpi-stage", i))
                                    .selected_text(text)
                                    .width(118.0)
                                    .height(280.0)
                                    .show_ui(ui, |ui| {
                                        for d in (p::PAW3311_DPI_MIN..=p::PAW3311_DPI_MAX).step_by(p::PAW3311_DPI_STEP as usize) {
                                            ui.selectable_value(v, d, RichText::new(format!("{d}")).monospace());
                                        }
                                    });
                            });
                            if active {
                                ui.label(RichText::new("active").size(11.0).color(MUTED));
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            color_dot(ui, s.dpi_colors.colors[i], on);
                        });
                        ui.end_row();
                    }
                });
            },
            |s, ui| {
                ui.horizontal(|ui| {
                    let enabled = s.ready() && !s.busy && sensor_ok == Some(true);
                    if ui.add_enabled(enabled, primary("Apply DPI")).clicked() {
                        match s.dpi.validate() {
                            Ok(()) => s.request(vec![Command::Dpi(s.dpi)]),
                            Err(e) => s.toast = Some((e.to_string(), BAD)),
                        }
                    }
                    if ui.add(secondary("Defaults")).clicked() {
                        s.dpi = DpiConfig::default();
                    }
                    if sensor_ok == Some(false) {
                        ui.label(RichText::new("sensor is not a PAW3311: DPI disabled").small().color(WARN));
                    }
                });
            },
        )
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        let r = ui.max_rect();
        ui.painter().line_segment([pos2(r.left() - 24.0, r.top() - 8.0), pos2(r.right() + 24.0, r.top() - 8.0)], Stroke::new(1.0, BORDER));
        ui.horizontal(|ui| {
            let label = if self.show_log { "Hide log" } else { "Show log" };
            if ui.add(egui::Button::new(RichText::new(label).size(12.0).color(MUTED)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, BORDER)).corner_radius(CornerRadius::same(8))).clicked() {
                self.show_log = !self.show_log;
            }
            ui.label(RichText::new(format!("{} entries", self.log.len())).small().color(FAINT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.busy {
                    ui.label(RichText::new("sending…").color(MUTED));
                    ui.add(egui::Spinner::new().size(14.0));
                } else if let Some((t, c)) = &self.toast {
                    ui.label(RichText::new(t).color(*c));
                    status_dot(ui, *c);
                }
            });
        });
        if self.show_log {
            ui.add_space(4.0);
            Frame::NONE.fill(WELL).stroke(Stroke::new(1.0, BORDER))
                .corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(110.0).stick_to_bottom(true).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for l in &self.log {
                            ui.label(RichText::new(l).monospace().color(MUTED));
                        }
                    });
                });
        }
    }

    fn confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.confirm else { return };
        let (title, body, danger) = (c.title.clone(), c.body.clone(), c.danger);
        let mut close = false;
        let mut go = false;
        egui::Modal::new(egui::Id::unique("confirm_cmd"))
            .frame(card_frame().inner_margin(Margin::same(22)).stroke(Stroke::new(1.0, BORDER_HI)).corner_radius(CornerRadius::same(16)))
            .show(ctx, |ui| {
                ui.set_width(380.0);
                let col = if danger { BAD } else { WARN };
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 15.0, col.gamma_multiply(0.15));
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, "!", FontId::proportional(17.0), col);
                    ui.label(RichText::new(title).heading().strong());
                });
                ui.add_space(8.0);
                ui.label(RichText::new(body).color(MUTED));
                ui.add_space(16.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if danger { "Restore" } else { "Apply" };
                    let btn = if danger {
                        egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
                            .fill(BAD)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(96.0, 32.0))
                    } else {
                        primary(label)
                    };
                    if ui.add(btn).clicked() {
                        go = true;
                        close = true;
                    }
                    if ui.add(secondary("Cancel")).clicked() {
                        close = true;
                    }
                });
            });
        if close {
            let c = self.confirm.take();
            if go {
                if let Some(c) = c {
                    self.send(c.cmds);
                }
            }
        }
    }

    // -------------------------------------------------------------- other pages

    fn can_send(&self) -> bool {
        self.ready() && !self.busy
    }

    /// "Apply" + "Defaults" row used in card footers. Returns (apply, defaults).
    fn apply_row(&self, ui: &mut egui::Ui, apply_label: &str) -> (bool, bool) {
        let mut out = (false, false);
        ui.horizontal(|ui| {
            out.0 = ui.add_enabled(self.can_send(), primary(apply_label)).clicked();
            out.1 = ui.add(secondary("Defaults")).clicked();
        });
        out
    }

    fn labeled_toggle(ui: &mut egui::Ui, on: &mut bool, title: &str, help: &str) {
        ui.horizontal(|ui| {
            ui.set_min_height(42.0);
            toggle(ui, on);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(title).color(TEXT));
                ui.label(RichText::new(help).small().color(MUTED));
            });
        });
    }

    fn buttons_card(&mut self, ui: &mut egui::Ui, min_height: f32) -> f32 {
        self.card(
            ui,
            "Button assignment",
            None,
            min_height,
            |s, ui| {
                ui.label(RichText::new("Choose what each button does. At least one button must stay a left click.").small().color(MUTED));
                ui.add_space(8.0);
                egui::Grid::new("buttons").num_columns(2).spacing(Vec2::new(16.0, 8.0)).min_row_height(30.0).show(ui, |ui| {
                    for (i, name) in p::BUTTON_NAMES.iter().enumerate() {
                        ui.label(RichText::new(*name).color(MUTED));
                        let cur = &mut s.buttons.buttons[i];
                        egui::ComboBox::from_id_salt(("btn", i)).selected_text(cur.name()).width(170.0).show_ui(ui, |ui| {
                            for a in ButtonAction::ALL {
                                ui.selectable_value(cur, a, a.name());
                            }
                        });
                        ui.end_row();
                    }
                });
                if let Err(e) = s.buttons.validate() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(e.to_string()).small().color(BAD));
                }
            },
            |s, ui| {
                let (apply, defaults) = s.apply_row(ui, "Apply buttons");
                if apply && s.buttons.validate().is_ok() {
                    s.request(vec![Command::Buttons(s.buttons)]);
                }
                if defaults {
                    s.buttons = ButtonMap::default();
                }
            },
        )
    }

    fn colors_card(&mut self, ui: &mut egui::Ui, min_height: f32) -> f32 {
        self.card(
            ui,
            "DPI stage LED colors",
            None,
            min_height,
            |s, ui| {
                ui.label(RichText::new("Color the DPI indicator shows for each stage (if your mouse has one).").small().color(MUTED));
                ui.add_space(8.0);
                egui::Grid::new("colors").num_columns(4).spacing(Vec2::new(18.0, 12.0)).show(ui, |ui| {
                    for i in 0..8 {
                        ui.horizontal(|ui| {
                            let active = s.status.map(|st| st.dpi_stage() as usize == i).unwrap_or(false);
                            stage_number(ui, i + 1, active, false);
                            ui.color_edit_button_srgb(&mut s.dpi_colors.colors[i]);
                        });
                        if i % 4 == 3 {
                            ui.end_row();
                        }
                    }
                });
            },
            |s, ui| {
                let (apply, defaults) = s.apply_row(ui, "Apply colors");
                if apply {
                    s.request(vec![Command::DpiColors(s.dpi_colors)]);
                }
                if defaults {
                    s.dpi_colors = DpiColors::default();
                }
            },
        )
    }

    fn sensor_card(&mut self, ui: &mut egui::Ui, min_height: f32) -> f32 {
        self.card(
            ui,
            "Sensor",
            None,
            min_height,
            |s, ui| {
                Self::labeled_toggle(ui, &mut s.sensor.angle_snap, "Angle snap", "Straightens slightly curved horizontal and vertical movements.");
                Self::labeled_toggle(ui, &mut s.sensor.motion_sync, "Motion sync", "Aligns sensor reads with USB polling for steadier tracking.");
                Self::labeled_toggle(ui, &mut s.sensor.ripple_control, "Ripple control", "Smooths jitter at high DPI, at the cost of a little latency.");
                ui.add_space(10.0);
                ui.label(RichText::new("Lift-off distance").color(TEXT));
                ui.label(RichText::new("Height at which the sensor stops tracking when you lift the mouse.").small().color(MUTED));
                ui.add_space(4.0);
                segmented(ui, "lod", &mut s.lift_off, &[(1, "1 mm"), (2, "2 mm")]);
            },
            |s, ui| {
                let (apply, defaults) = s.apply_row(ui, "Apply sensor");
                if apply {
                    s.request(vec![Command::Sensor(s.sensor), Command::LiftOff(s.lift_off)]);
                }
                if defaults {
                    s.sensor = SensorConfig::default();
                    s.lift_off = p::LIFT_OFF_DEFAULT_MM;
                }
            },
        )
    }

    fn power_card(&mut self, ui: &mut egui::Ui, min_height: f32) -> f32 {
        self.card(
            ui,
            "Power & buttons",
            None,
            min_height,
            |s, ui| {
                ui.label(RichText::new("Sleep after").color(TEXT));
                ui.label(RichText::new("Minutes without movement before the mouse goes to sleep.").small().color(MUTED));
                ui.add_space(4.0);
                ui.spacing_mut().slider_width = (ui.available_width() - 90.0).max(120.0);
                ui.add(egui::Slider::new(&mut s.power.sleep_minutes, 1..=p::SLEEP_MAX_MIN).suffix(" min"));
                ui.add_space(6.0);
                Self::labeled_toggle(ui, &mut s.power.led_off_while_moving, "LED off while moving", "Turns the lighting off while the mouse is in use to save battery.");
                ui.add_space(10.0);
                ui.label(RichText::new("Button debounce").color(TEXT));
                ui.label(RichText::new("Ignores repeated contacts within this time. Raise it if you get double clicks.").small().color(MUTED));
                ui.add_space(4.0);
                ui.add(egui::Slider::new(&mut s.debounce, 0..=p::DEBOUNCE_MAX_MS).suffix(" ms"));
            },
            |s, ui| {
                let (apply, defaults) = s.apply_row(ui, "Apply power");
                if apply {
                    s.request(vec![Command::Power(s.power), Command::Debounce(s.debounce)]);
                }
                if defaults {
                    s.power = PowerConfig::default();
                    s.debounce = p::DEBOUNCE_DEFAULT_MS;
                }
            },
        )
    }

    fn lighting_card(&mut self, ui: &mut egui::Ui, min_height: f32) -> f32 {
        let current = self.status.map(|s| s.lighting_mode());
        let hint = current.map(|m| format!("Now: {}", p::lighting_mode_name(m).unwrap_or("unknown")));
        self.card(
            ui,
            "Lighting effect",
            hint.as_deref(),
            min_height,
            |s, ui| {
                ui.label(RichText::new("Effect, speed and brightness of the mouse lighting (if your mouse has RGB).").small().color(MUTED));
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for (code, name) in p::LIGHTING_MODES {
                        let sel = s.lighting.mode == code;
                        let btn = egui::Button::new(RichText::new(name).color(if sel { ON_ACCENT } else { TEXT }))
                            .fill(if sel { ACCENT } else { CARD_HI })
                            .stroke(Stroke::new(1.0, if sel { ACCENT } else { BORDER }))
                            .corner_radius(CornerRadius::same(16))
                            .min_size(Vec2::new(0.0, 30.0));
                        if ui.add(btn).clicked() {
                            s.lighting.mode = code;
                        }
                    }
                });
                ui.add_space(14.0);
                let off = s.lighting.mode == 0;
                ui.add_enabled_ui(!off, |ui| {
                    egui::Grid::new("light").num_columns(2).spacing(Vec2::new(16.0, 10.0)).show(ui, |ui| {
                        ui.label(RichText::new("Speed").color(MUTED));
                        segmented(ui, "speed", &mut s.lighting.speed, &[(0, "Slow"), (1, "Medium"), (2, "Fast")]);
                        ui.end_row();
                        ui.label(RichText::new("Brightness").color(MUTED));
                        segmented(ui, "bright", &mut s.lighting.brightness, &[(0, "1"), (1, "2"), (2, "3"), (3, "4")]);
                        ui.end_row();
                        ui.label(RichText::new("Direction").color(MUTED));
                        segmented(ui, "dir", &mut s.lighting.direction, &[(0, "Forward"), (1, "Reverse")]);
                        ui.end_row();
                    });
                });
            },
            |s, ui| {
                let (apply, defaults) = s.apply_row(ui, "Apply lighting");
                if apply {
                    s.request(vec![Command::Lighting(s.lighting)]);
                }
                if defaults {
                    s.lighting = LightingConfig::default();
                }
            },
        )
    }

    fn reset_card(&mut self, ui: &mut egui::Ui, min_height: f32) -> f32 {
        self.card(
            ui,
            "Restore factory settings",
            None,
            min_height,
            |_, ui| {
                ui.label(RichText::new("Puts every setting stored in the mouse back to its factory value: DPI, polling rate, buttons, lighting and power. The values saved by this app are cleared too.").color(MUTED));
                ui.add_space(6.0);
                ui.label(RichText::new("Firmware update and receiver pairing are not available in this app on purpose.").small().color(FAINT));
            },
            |s, ui| {
                ui.horizontal(|ui| {
                    let danger = egui::Button::new(RichText::new("Restore factory settings…").color(BAD).strong())
                        .fill(BAD.gamma_multiply(0.10))
                        .stroke(Stroke::new(1.0, BAD.gamma_multiply(0.5)))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(0.0, 32.0));
                    if ui.add_enabled(s.can_send(), danger).clicked() {
                        s.reset_armed = true;
                    }
                    if s.reset_armed && ui.add(secondary("Cancel")).clicked() {
                        s.reset_armed = false;
                    }
                });
                if s.reset_armed {
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Step 1 of 2: are you sure? This cannot be undone from the app.").color(WARN));
                        if ui.add_enabled(s.can_send(), secondary("Yes, continue")).clicked() {
                            s.reset_armed = false;
                            s.confirm = Some(Confirm {
                                title: "Restore factory settings?".into(),
                                body: "Step 2 of 2. The mouse will forget all custom settings and go back to its factory values.".into(),
                                cmds: vec![Command::FactoryReset],
                                danger: true,
                            });
                        }
                    });
                }
            },
        )
    }

    /// Stores the natural column heights; a change means the layout needs one more frame.
    fn set_natural(&mut self, n: (f32, f32), ctx: &egui::Context) {
        if (n.0 - self.natural.0).abs() > 0.5 || (n.1 - self.natural.1).abs() > 0.5 {
            self.natural = n;
            ctx.request_repaint();
        }
    }

    /// Two cards side by side with equal height (heights cached in `natural`).
    fn two_columns(&mut self, ui: &mut egui::Ui, col_h: f32, left: fn(&mut Self, &mut egui::Ui, f32) -> f32, right: fn(&mut Self, &mut egui::Ui, f32) -> f32) {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.columns_const(|[l, r]| {
            let a = left(self, l, col_h);
            let b = right(self, r, col_h);
            self.set_natural((a, b), l.ctx());
        });
    }
}

/// "hidraw3" from "/dev/hidraw3"; other names unchanged.
fn short_node(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// Segmented control over a small set of values.
fn segmented(ui: &mut egui::Ui, id: &str, value: &mut u8, options: &[(u8, &str)]) {
    Frame::NONE
        .fill(WELL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.push_id(id, |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.horizontal(|ui| {
                    for (v, name) in options {
                        let sel = *value == *v;
                        let btn = egui::Button::new(RichText::new(*name).strong().color(if sel { ON_ACCENT } else { MUTED }))
                            .fill(if sel { ACCENT } else { Color32::TRANSPARENT })
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(64.0, 28.0));
                        if ui.add(btn).clicked() {
                            *value = *v;
                        }
                    }
                });
            });
        });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_events();
        let ctx = ui.ctx().clone();

        egui::Panel::left("sidebar")
            .exact_size(SIDEBAR_W)
            .resizable(false)
            .frame(Frame::NONE.fill(SIDEBAR).stroke(Stroke::new(1.0, BORDER)).inner_margin(Margin { left: 16, right: 16, top: 20, bottom: 16 }))
            .show_separator_line(false)
            .show(ui, |ui| self.sidebar(ui));

        egui::Panel::top("header")
            .frame(Frame::NONE.fill(BG).inner_margin(Margin { left: 24, right: 24, top: 22, bottom: 14 }))
            .show_separator_line(false)
            .show(ui, |ui| self.header(ui));

        egui::Panel::bottom("footer")
            .frame(Frame::NONE.fill(BG).inner_margin(Margin { left: 24, right: 24, top: 10, bottom: 10 }))
            .show_separator_line(false)
            .show(ui, |ui| self.footer(ui));

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(BG).inner_margin(Margin { left: 24, right: 24, top: 6, bottom: 12 }))
            .show(ui, |ui| {
                // Both columns get the same height: the larger of the free space (minus the
                // top row measured last frame) and what either column needs, so the cards
                // always end on the same line. A few px of slack so rounding never triggers the scroll bar.
                let col_h = (ui.available_height() - self.tiles_h - 14.0).max(self.natural.0).max(self.natural.1);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let top = ui.cursor().top();
                    if self.status.is_none() {
                        self.waiting_notice(ui);
                    } else if self.tab == Tab::Performance {
                        self.readouts(ui);
                    }
                    let used = ui.cursor().top() - top;
                    let tiles_h = if used > 0.0 {
                        ui.add_space(GAP - ui.spacing().item_spacing.y);
                        used - ui.spacing().item_spacing.y + GAP
                    } else {
                        0.0
                    };
                    if (tiles_h - self.tiles_h).abs() > 0.5 {
                        self.tiles_h = tiles_h;
                        ctx.request_repaint();
                    }
                    match self.tab {
                        Tab::Performance => self.two_columns(ui, col_h, Self::polling_card, Self::dpi_card),
                        Tab::Buttons => self.two_columns(ui, col_h, Self::buttons_card, Self::colors_card),
                        Tab::Sensor => self.two_columns(ui, col_h, Self::sensor_card, Self::power_card),
                        Tab::Lighting => {
                            let a = self.lighting_card(ui, col_h);
                            self.set_natural((a, 0.0), &ctx);
                        }
                        Tab::Device => self.two_columns(ui, col_h, Self::device_card, Self::reset_card),
                    }
                });
            });

        self.confirm_modal(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.tx.send(Request::Shutdown);
    }
}

fn time_hms() -> String {
    // local time via libc (no extra dependencies)
    let mut t: libc::time_t = 0;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: valid pointers for time/localtime_r.
    unsafe {
        libc::time(&mut t);
        libc::localtime_r(&t, &mut tm);
    }
    format!("{:02}:{:02}:{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec)
}
