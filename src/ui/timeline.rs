//! Timeline multi-track: geser, trim, potong, snap, gelombang suara, dan gambar kecil.
use super::App;
use super::theme::{Palette, pal};
use super::cards::{Card, clip_name};
use crate::commands::{ClipPatch, Command, Edge};
use crate::model::*;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use egui_phosphor::regular as ic;
use std::collections::HashMap;

const HEAD: f32 = 122.0;
const RULER: f32 = 26.0;

pub struct Timeline {
    /// Piksel per detik.
    zoom: f32,
    scroll: f64,
    drag: Option<Drag>,
    thumbs: HashMap<(u64, usize), egui::TextureHandle>,
    /// Paskan seluruh proyek ke lebar timeline pada gambar berikutnya.
    pub fit: bool,
}
impl Default for Timeline {
    fn default() -> Self {
        Timeline { zoom: 60.0, scroll: 0.0, drag: None, thumbs: HashMap::new(), fit: false }
    }
}
#[derive(Clone, Copy)]
struct Drag {
    clip: u64,
    kind: Kind,
    /// Jarak pegangan dari awal klip.
    grab: Ticks,
    /// Posisi jari atau kursor terakhir.
    at: Pos2,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Move,
    Trim(Edge),
}

fn height(k: TrackKind) -> f32 {
    match k {
        TrackKind::Video => 58.0,
        TrackKind::Audio => 44.0,
        TrackKind::Text => 32.0,
    }
}

/// Yang belum ada di timeline HP.
#[derive(Clone, Copy, PartialEq)]
enum Lack {
    Media,
    Audio,
    Text,
}
/// Jalur kosong bertuliskan ajakan, mulai dari detik ke-0.
fn prompt(ui: &mut egui::Ui, row: Rect, zero: f32, icon: &str, label: &str, c: Palette) -> bool {
    let tile = Rect::from_min_size(pos2(zero - 46.0, row.top()), vec2(40.0, row.height()));
    ui.painter().rect_filled(tile, 5, c.raised);
    ui.painter().text(tile.center(), Align2::CENTER_CENTER, icon, FontId::proportional(16.0), c.dim);
    let r = Rect::from_min_max(pos2(zero.max(row.left()), row.top()), row.max);
    let resp = ui.interact(r, egui::Id::unique(("ajakan", label)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    ui.painter().rect_filled(r, 5, c.raised);
    ui.painter().text(pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, format!("{}  {label}", ic::PLUS), FontId::proportional(12.5), c.dim);
    resp.clicked()
}

impl App {
    /// Benar bila klip berada di track utama dan magnetnya menyala.
    pub(crate) fn packed(&self, clips: &[u64]) -> bool {
        self.settings.pack && self.p.tracks.iter().find(|t| t.kind == TrackKind::Video).is_some_and(|t| !clips.is_empty() && clips.iter().all(|id| t.clips.iter().any(|c| c.id == *id)))
    }
    pub(crate) fn zoom_timeline(&mut self, factor: f32) {
        let old = self.tl.zoom;
        self.tl.zoom = (self.tl.zoom * factor).clamp(2.0, 800.0);
        let x = (secs(self.playhead) - self.tl.scroll) * old as f64;
        self.tl.scroll = (secs(self.playhead) - x / self.tl.zoom as f64).max(0.0);
    }
    /// Lebar kepala track.
    fn head(&self) -> f32 {
        if self.small { 40.0 } else { HEAD }
    }
    fn snap(&self, t: Ticks, skip: &[u64]) -> (Ticks, bool) {
        if !self.settings.snap {
            return (t, false);
        }
        let near = (8.0 / self.tl.zoom as f64 * TPS as f64) as Ticks;
        let mut v = self.p.snap_points(skip);
        v.push(self.playhead);
        v.into_iter().filter(|x| (x - t).abs() <= near).min_by_key(|x| (x - t).abs()).map_or((t, false), |x| (x, true))
    }

    fn tool_bar(&mut self, ui: &mut egui::Ui, c: Palette) {
        let (u, r) = {
            let e = self.editor.lock().unwrap();
            (e.undo_label().map(String::from), e.redo_label().map(String::from))
        };
        let btn = |ui: &mut egui::Ui, on: bool, icon: &str, name: &str, tip: &str| super::theme::icon_btn(ui, on, icon, name, tip);
        ui.spacing_mut().item_spacing.x = 3.0;
        if btn(ui, u.is_some(), ic::ARROW_U_UP_LEFT, "Urungkan", &format!("{}, Ctrl+Z", u.as_deref().unwrap_or("tidak ada"))) {
            self.undo();
        }
        if btn(ui, r.is_some(), ic::ARROW_U_UP_RIGHT, "Ulangi", &format!("{}, Ctrl+Y", r.as_deref().unwrap_or("tidak ada"))) {
            self.redo();
        }
        ui.separator();
        let any = self.p.clips().next().is_some();
        let sel = !self.selection.is_empty() || self.range_selection.is_some_and(|(a, b)| b > a);
        if btn(ui, any, ic::SCISSORS, "Potong", "S") {
            self.split();
        }
        if btn(ui, any, ic::ARROW_LINE_RIGHT, "Buang bagian kiri", "Q") {
            self.trim_to_playhead(Edge::Start);
        }
        if btn(ui, any, ic::ARROW_LINE_LEFT, "Buang bagian kanan", "W") {
            self.trim_to_playhead(Edge::End);
        }
        if btn(ui, sel, ic::TRASH, "Hapus", "Delete") {
            self.delete(false);
        }
        if btn(ui, sel, ic::ARROWS_IN_LINE_HORIZONTAL, "Hapus dan rapatkan", "Shift+Delete") {
            self.delete(true);
        }
        let blade = ui.add(egui::Button::new(RichText::new("Pisau").color(if self.blade_mode { c.on_accent } else { c.text })).fill(if self.blade_mode { c.accent } else { c.raised }));
        blade.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, self.blade_mode, "Mode pisau"));
        if blade.on_hover_text("Mode pisau (B): klik klip untuk memotong di titik itu. A untuk mode pilih.").clicked() {
            self.blade_mode = !self.blade_mode;
            if self.blade_mode {
                self.marquee_drag = None;
                self.say("Mode pisau menyala. Klik klip di timeline untuk memotong di titik itu.");
            }
        }
        if let Some((a, b)) = self.range_selection.filter(|(a, b)| b > a) {
            ui.label(RichText::new(format!("Rentang I/O {:.2} dtk", secs(b - a))).color(c.accent).small());
            if ui.small_button("Batal rentang").clicked() {
                self.range_selection = None;
                self.range_anchor = None;
                self.marquee_drag = None;
            }
        }
        ui.separator();
        if btn(ui, any, ic::BOOKMARK_SIMPLE, "Penanda", "M") {
            self.toggle_marker();
        }
        let one = self.selection.first().and_then(|id| self.p.find(*id)).filter(|(t, _)| !t.locked).map(|(t, c)| (t.kind, c.clone()));
        let kind = one.as_ref().and_then(|(_, c)| c.media_id()).and_then(|m| self.p.media(m)).map(|m| m.kind);
        let seen = one.as_ref().is_some_and(|(t, _)| *t != TrackKind::Audio);
        let video = seen && kind == Some(MediaKind::Video);
        let id = one.as_ref().map_or(0, |(_, c)| c.id);
        if btn(ui, video, ic::SNOWFLAKE, "Gambar diam", "sisipkan 3 detik di garis putar") {
            self.freeze(id);
        }
        if btn(ui, matches!(kind, Some(MediaKind::Video | MediaKind::Audio)), ic::REWIND, "Putar mundur", "") {
            self.derive(id, crate::derive::Kind::Reverse);
        }
        if btn(ui, seen, ic::FLIP_HORIZONTAL, "Cerminkan", "") {
            let v = !one.as_ref().unwrap().1.transform.flip_h;
            self.run(Command::SetClip { clip: id, set: ClipPatch { flip_h: Some(v), ..Default::default() } });
        }
        if btn(ui, seen, ic::FLIP_VERTICAL, "Balik atas bawah", "") {
            let v = !one.as_ref().unwrap().1.transform.flip_v;
            self.run(Command::SetClip { clip: id, set: ClipPatch { flip_v: Some(v), ..Default::default() } });
        }
        if btn(ui, seen, ic::ARROW_CLOCKWISE, "Putar 90 derajat", "") {
            self.turn(id);
        }
        if btn(ui, video, ic::FILM_SLATE, "Potong per adegan", "") {
            self.split_scenes(id);
        }
        let many = ui.add_enabled_ui(sel, |ui| ui.menu_button(RichText::new(ic::STACK).size(17.0), |ui| self.join_menu(ui)).response).inner;
        many.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, sel, "Gabungkan klip"));
        many.on_hover_text("Gabung klip, klip gabungan, dan layar terbagi");
        // Di HP semua alat berderet ke samping dan bisa digulir.
        ui.with_layout(if self.small { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) }, |ui| {
            if ui.button("Paskan").on_hover_text("Tampilkan seluruh proyek").clicked() {
                self.tl.fit = true;
            }
            let old = self.tl.zoom;
            if btn(ui, true, ic::MAGNIFYING_GLASS_PLUS, "Perbesar", "Ctrl + roda mouse") {
                self.tl.zoom = (self.tl.zoom * 1.4).min(800.0);
            }
            if !self.small {
                ui.spacing_mut().slider_width = 110.0;
                let r = ui.add(egui::Slider::new(&mut self.tl.zoom, 2.0..=800.0).logarithmic(true).show_value(false));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Perbesar timeline"));
            }
            if btn(ui, true, ic::MAGNIFYING_GLASS_MINUS, "Perkecil", "") {
                self.tl.zoom = (self.tl.zoom / 1.4).max(2.0);
            }
            if self.tl.zoom != old {
                // Garis putar tetap di tempatnya saat diperbesar.
                let x = (secs(self.playhead) - self.tl.scroll) * old as f64;
                self.tl.scroll = (secs(self.playhead) - x / self.tl.zoom as f64).max(0.0);
            }
            ui.separator();
            ui.menu_button(RichText::new(ic::PLUS).size(16.0), |ui| {
                for (k, l) in [(TrackKind::Video, "Video"), (TrackKind::Audio, "Audio"), (TrackKind::Text, "Teks")] {
                    if ui.button(format!("Track {l}")).clicked() {
                        self.run(Command::AddTrack { kind: k });
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("Tambah track");
            let toggle = |ui: &mut egui::Ui, on: bool, icon: &str, name: &str, tip: &str| {
                let r = ui.add(egui::Button::new(RichText::new(icon).size(17.0).color(if on { c.accent } else { c.dim })).fill(Color32::TRANSPARENT).min_size(super::theme::finger(ui)));
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, name));
                r.on_hover_text(tip).clicked()
            };
            if toggle(ui, self.settings.snap, ic::MAGNET, "Snap", "Snap: menempel ke tepi klip, penanda, dan garis putar (N)") {
                self.toggle_snap();
            }
            if toggle(ui, self.settings.pack, ic::MAGNET_STRAIGHT, "Magnet track utama", "Magnet track utama: klip video utama selalu rapat tanpa celah (P)") {
                self.toggle_pack();
            }
            let rec = self.recorder.is_some();
            let m = ui.add(egui::Button::new(RichText::new(if rec { ic::STOP_CIRCLE } else { ic::MICROPHONE }).size(17.0).color(if rec { c.danger } else { c.text })).fill(Color32::TRANSPARENT).min_size(super::theme::finger(ui)));
            m.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if rec { "Berhenti merekam" } else { "Rekam suara" }));
            if m.on_hover_text(if rec { "Berhenti dan simpan rekaman" } else { "Rekam suara dari mikrofon di garis putar" }).clicked() {
                self.toggle_record();
            }
        });
    }

    /// Pilihan untuk beberapa klip sekaligus.
    fn join_menu(&mut self, ui: &mut egui::Ui) {
        let many = self.selection.len() > 1;
        let group = self.selection.iter().any(|c| self.p.clip(*c).is_some_and(|c| matches!(c.content, Content::Group(_))));
        if !many && !group {
            ui.label("Pilih beberapa klip dulu dengan Ctrl + klik.");
        }
        for (on, l, key, f) in [(many, "Gabung klip", "", App::merge as fn(&mut App)), (many, "Klip gabungan", "Ctrl+G", App::group), (group, "Urai klip gabungan", "Ctrl+Shift+G", App::ungroup)] {
            if ui.add_enabled(on, egui::Button::new(l).shortcut_text(key)).clicked() {
                f(self);
                ui.close();
            }
        }
        ui.add_enabled_ui(many, |ui| {
            ui.menu_button("Layar terbagi", |ui| {
                ui.set_max_width(230.0);
                ui.horizontal_wrapped(|ui| {
                    for l in Layout::ALL {
                        if super::ponsel::layout_tile(ui, *l) {
                            self.split_screen(*l);
                            ui.close();
                        }
                    }
                });
            });
        });
    }

    pub(crate) fn timeline(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let hp = self.small;
        let bar = if hp { 0.0 } else { 38.0 };
        let head = self.head();
        if !hp {
            egui::Panel::top("alat-timeline").exact_size(bar).frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| {
                ui.horizontal_centered(|ui| self.tool_bar(ui, c));
            });
        }
        ui.take_available_space();
        let full = ui.max_rect().with_min_y(ui.max_rect().top() + bar);
        // Di HP kepala track ikut bergeser bersama isinya, jadi jalurnya selebar layar.
        let lane = Rect::from_min_max(pos2(full.left() + if hp { 0.0 } else { head }, full.top()), full.max);
        if self.tl.fit && lane.width() > 50.0 {
            self.tl.fit = false;
            let d = secs(self.p.duration());
            self.tl.zoom = if d > 0.0 { ((if hp { lane.width() * 0.4 } else { lane.width() - 60.0 }) as f64 / d).clamp(if hp { 12.0 } else { 2.0 }, if hp { 60.0 } else { 200.0 }) as f32 } else { 60.0 };
            self.tl.scroll = 0.0;
        }
        // Zoom dan geser dengan roda mouse.
        if ui.rect_contains_pointer(full) {
            let (z, s, shift) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta(), i.modifiers.shift));
            if z != 1.0
                && let Some(m) = ui.input(|i| i.pointer.hover_pos())
            {
                let at = self.tl.scroll + ((m.x - lane.left()) / self.tl.zoom) as f64;
                self.tl.zoom = (self.tl.zoom * z).clamp(2.0, 800.0);
                self.tl.scroll = (at - ((m.x - lane.left()) / self.tl.zoom) as f64).max(0.0);
            }
            let dx = if shift && s.x == 0.0 { s.y } else { s.x };
            if dx != 0.0 {
                self.tl.scroll = (self.tl.scroll - (dx / self.tl.zoom) as f64).max(0.0);
            }
        }
        // Di HP garis putar diam di tengah dan jari menggeser timeline di bawahnya.
        if hp && self.tl.drag.is_none() {
            let (on, dx) = ui.input(|i| {
                let p = &i.pointer;
                (p.press_origin().is_some_and(|q| full.contains(q)) && p.is_decidedly_dragging() && i.multi_touch().is_none(), p.delta().x)
            });
            if on && dx != 0.0 {
                self.player.pause();
                self.seek(self.playhead - ticks((dx / self.tl.zoom) as f64));
            }
            self.tl.scroll = secs(self.playhead) - (lane.width() / 2.0 / self.tl.zoom) as f64;
        }
        // Ikuti garis putar saat diputar.
        if !hp && self.player.playing() {
            let x = (secs(self.playhead) - self.tl.scroll) as f32 * self.tl.zoom;
            if x > lane.width() * 0.92 || x < 0.0 {
                self.tl.scroll = (secs(self.playhead) - (lane.width() * 0.08 / self.tl.zoom) as f64).max(0.0);
            }
        }
        let (zoom, scroll) = (self.tl.zoom, self.tl.scroll);
        let x_of = move |t: Ticks| lane.left() + ((secs(t) - scroll) * zoom as f64) as f32;
        let t_of = move |x: f32| ticks(scroll + ((x - lane.left()) / zoom) as f64);
        // Marquee seperti Photoshop/desktop: seret membentuk kotak seleksi,
        // klip/sequence yang kena kotak terpilih. Kotak hanya tampil selama
        // mouse ditahan; setelah dilepas hanya highlight klip yang menetap.
        // Klik biasa tetap memilih satu klip/garis putar. Alt+seret dan seret
        // bilah nama klip tetap memindahkan klip; pegangan tepi tetap trim.
        let mut marquee_released = false;
        if !hp && !self.blade_mode {
            let body_lane = Rect::from_min_max(pos2(lane.left(), lane.top() + RULER), lane.max);
            let (pressed, dragging, released, pos, alt) = ui.input(|i| {
                let p = &i.pointer;
                (p.button_pressed(egui::PointerButton::Primary), p.is_decidedly_dragging(), p.any_released(), p.latest_pos().or(p.interact_pos()), i.modifiers.alt)
            });
            if pos.is_some_and(|q| body_lane.contains(q)) {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            }
            if pressed && !alt {
                if let Some(q) = pos.filter(|q| body_lane.contains(*q)) {
                    self.marquee_drag = Some((q, q));
                }
            }
            if (dragging || released) && !alt {
                if let (Some((origin, _)), Some(q)) = (self.marquee_drag, pos) {
                    self.marquee_drag = Some((origin, q));
                }
            }
            marquee_released = released && self.marquee_drag.is_some();
        } else {
            self.marquee_drag = None;
        }

        // Penggaris
        let ruler = Rect::from_min_size(lane.min, vec2(lane.width(), RULER));
        let rr = ui.interact(ruler, ui.scope_id().with("penggaris"), Sense::click_and_drag());
        rr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Penggaris waktu"));
        if (rr.clicked() || rr.dragged() && !hp)
            && let Some(q) = rr.interact_pointer_pos()
        {
            if rr.clicked() {
                self.selection.clear();
                self.range_selection = None;
                self.range_anchor = None;
            }
            let t = t_of(q.x);
            let t = if rr.dragged() { t } else { self.snap(t, &[]).0 };
            self.seek(t / self.p.frame_ticks() * self.p.frame_ticks());
        }
        let paint = ui.painter().with_clip_rect(full.shrink2(vec2(2.0, 0.0)));
        paint.rect_filled(Rect::from_min_size(full.min, vec2(full.width(), RULER)), 0, c.panel);
        let step = [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0].into_iter().find(|s| s * zoom as f64 >= 70.0).unwrap_or(1800.0);
        let rp = paint.with_clip_rect(ruler);
        let mut k = (scroll / step).floor();
        while (k * step - scroll) * (zoom as f64) < lane.width() as f64 {
            if k < 0.0 {
                k += 1.0;
                continue;
            }
            let x = x_of(ticks(k * step));
            if hp {
                // Angka dan titik, tanpa garis.
                let s = ticks(k * step);
                let f = FontId::proportional(11.0);
                let label = if step < 1.0 { format!("{:.1}f", k * step) } else { format!("{:02}:{:02}", s / TPS / 60, s / TPS % 60) };
                rp.text(pos2(x, ruler.center().y), Align2::CENTER_CENTER, label, f, c.dim);
                rp.circle_filled(pos2(x_of(ticks((k + 0.5) * step)), ruler.center().y), 1.2, c.dim);
                k += 1.0;
                continue;
            }
            rp.vline(x, ruler.bottom() - 8.0..=ruler.bottom(), Stroke::new(1.0, c.dim));
            let s = k * step;
            let label = if step < 1.0 { format!("{}:{:05.2}", (s / 60.0) as i64, s % 60.0) } else { super::clock(ticks(s)) };
            rp.text(pos2(x + 4.0, ruler.top() + 4.0), Align2::LEFT_TOP, label, FontId::proportional(11.0), c.dim);
            for j in 1..5 {
                rp.vline(x_of(ticks(s + step * j as f64 / 5.0)), ruler.bottom() - 4.0..=ruler.bottom(), Stroke::new(1.0, c.line));
            }
            k += 1.0;
        }

        if hp {
            // Waktu sekarang dan panjang proyek, tetap di kiri penggaris.
            let two = |t: Ticks| format!("{:02}:{:02}", t / TPS / 60, t / TPS % 60);
            let f = FontId::proportional(12.0);
            let a = paint.layout_no_wrap(two(self.playhead), f.clone(), c.text);
            let b = paint.layout_no_wrap(format!(" / {}", two(self.p.duration())), f, c.dim);
            let r = Rect::from_min_size(full.min, vec2(a.size().x + b.size().x + 22.0, RULER));
            paint.rect_filled(r, 0, c.panel);
            let at = pos2(r.left() + 12.0, r.center().y - a.size().y / 2.0);
            let w = a.size().x;
            paint.galley(at, a, c.text);
            paint.galley(at + vec2(w, 0.0), b, c.dim);
        }

        let body = Rect::from_min_max(pos2(full.left(), full.top() + RULER), full.max);
        let p = self.p.clone();
        let mut lanes: Vec<(u64, TrackKind, Rect)> = vec![];
        let mut cmds: Vec<Command> = vec![];
        let mut guide: Option<Ticks> = None;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
        egui::ScrollArea::vertical().auto_shrink(false).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let total: f32 = p.tracks.iter().map(|t| height(t.kind) + 3.0).sum();
            ui.add_space(if hp { 6.0 } else { ((body.height() - total) / 3.0).clamp(4.0, 60.0) });
            // Komputer: yang paling depan di atas. HP: video utama dulu, lalu overlay, audio, dan teks.
            let mut order: Vec<&Track> = p.tracks.iter().rev().collect();
            if hp {
                let rank = |t: &Track| match t.kind {
                    TrackKind::Video => 0,
                    TrackKind::Audio => 1,
                    TrackKind::Text => 2,
                };
                order = p.tracks.iter().collect();
                order.sort_by_key(|t| rank(t));
                // Track kosong diganti ajakan di bawah.
                let main = p.tracks.iter().find(|t| t.kind == TrackKind::Video).map(|t| t.id);
                order.retain(|t| !t.clips.is_empty() || Some(t.id) == main);
            }
            let mut add = None;
            let empty = |k: TrackKind| p.tracks.iter().filter(|t| t.kind == k).all(|t| t.clips.is_empty());
            for t in order {
                let (row, bg) = ui.allocate_exact_size(vec2(body.width(), height(t.kind)), Sense::click());
                let lr = Rect::from_min_max(pos2(lane.left(), row.top()), row.max);
                lanes.push((t.id, t.kind, lr));
                ui.painter().rect_filled(if hp { lr.with_min_x(x_of(0).max(lr.left())) } else { lr }, 0, c.bg);
                if bg.clicked()
                    && let Some(q) = bg.interact_pointer_pos()
                    && q.x > lane.left()
                {
                    self.selection.clear();
                    self.range_selection = None;
                    self.range_anchor = None;
                    if !hp {
                        self.seek(t_of(q.x) / p.frame_ticks() * p.frame_ticks());
                    }
                }
                let hr = Rect::from_min_size(pos2(if hp { x_of(0) - head - 6.0 } else { row.left() }, row.top()), vec2(head, row.height()));
                if hr.right() > full.left() {
                    self.track_head(ui, t, hr, c, &mut cmds);
                }
                for cl in &t.clips {
                    let r = Rect::from_min_max(pos2(x_of(cl.start), row.top() + 1.0), pos2(x_of(cl.end()).max(x_of(cl.start) + 2.0), row.bottom() - 1.0));
                    if r.right() < lane.left() || r.left() > lane.right() {
                        continue;
                    }
                    self.clip(ui, &p, t, cl, r, lr, c, &mut cmds);
                }
                if hp && Some(t.id) == p.tracks.iter().find(|t| t.kind == TrackKind::Video).map(|t| t.id) {
                    if t.clips.is_empty() && prompt(ui, row, x_of(0), ic::PLUS, "Tambahkan video atau foto", c) {
                        add = Some(Lack::Media);
                    }
                    // Tombol + putih selalu di tepi kanan track utama.
                    let b = Rect::from_center_size(pos2(row.right() - 26.0, row.center().y), vec2(34.0, 34.0));
                    let r = ui.interact(b, egui::Id::unique("tambah-klip"), Sense::click());
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Tambah klip"));
                    ui.painter().rect_filled(b, 7, Color32::WHITE);
                    ui.painter().text(b.center(), Align2::CENTER_CENTER, ic::PLUS, FontId::proportional(20.0), Color32::from_gray(20));
                    if r.clicked() {
                        add = Some(Lack::Media);
                    }
                }
            }
            if hp {
                for (k, icon, l, what) in [(TrackKind::Audio, ic::MUSIC_NOTE, "Tambahkan audio", Lack::Audio), (TrackKind::Text, ic::TEXT_T, "Tambahkan teks", Lack::Text)] {
                    if empty(k) {
                        let (row, _) = ui.allocate_exact_size(vec2(body.width(), 32.0), Sense::hover());
                        if prompt(ui, row, x_of(0), icon, l, c) {
                            add = Some(what);
                        }
                    }
                }
            }
            match add {
                Some(Lack::Media) => self.ask(super::Want::Place(false)),
                Some(l) => {
                    self.tab = if l == Lack::Audio { super::Tab::Audio } else { super::Tab::Text };
                    self.sheet = Some(super::Sheet::Tools);
                }
                None => {}
            }
        });
        // Penanda: titik di penggaris dan garis tipis di track.
        let mp = paint.with_clip_rect(lane);
        for m in &p.markers {
            let x = x_of(*m);
            if x >= lane.left() && x <= lane.right() {
                mp.vline(x, body.y_range(), Stroke::new(1.0, c.accent.gamma_multiply(0.35)));
                mp.circle_filled(pos2(x, ruler.bottom() - 4.0), 3.0, c.accent);
            }
        }
        // Media dari panel kiri dijatuhkan ke timeline.
        let drop = ui.interact(body, ui.scope_id().with("jatuh"), Sense::hover());
        if let Some(q) = ui.input(|i| i.pointer.hover_pos()).filter(|q| lane.contains(*q)) {
            let hover = egui::DragAndDrop::payload::<u64>(ui.ctx());
            if let Some(m) = hover.as_ref().and_then(|m| p.media(**m)) {
                let (t, s) = self.snap(t_of(q.x).max(0), &[]);
                if s {
                    guide = Some(t);
                }
                let len = if m.kind == MediaKind::Image { 5 * TPS } else { m.duration };
                let lr = lanes.iter().find(|l| l.2.contains(q)).map_or(Rect::from_min_size(pos2(lane.left(), q.y - 20.0), vec2(1.0, 40.0)), |l| l.2);
                paint.with_clip_rect(lane).rect_filled(Rect::from_min_max(pos2(x_of(t), lr.top()), pos2(x_of(t + len), lr.bottom())), 5, c.accent.gamma_multiply(0.4));
                if let Some(m) = drop.dnd_release_payload::<u64>() {
                    let track = lanes.iter().find(|l| l.2.contains(q)).map(|l| l.0);
                    cmds.push(Command::AddClip { media: *m, track, start: Some(secs(t)), src_in: None, src_out: None });
                }
            }
        }
        // Kartu efek, filter, transisi, teks, atau stiker.
        let mut placed = None;
        if let Some(q) = ui.input(|i| i.pointer.hover_pos()).filter(|q| lane.contains(*q))
            && let Some(k) = egui::DragAndDrop::payload::<Card>(ui.ctx())
        {
            let at = self.snap(t_of(q.x).max(0), &[]).0;
            let under = lanes.iter().find(|l| l.2.contains(q) && l.1 != TrackKind::Audio).and_then(|l| p.track(l.0)).filter(|t| !t.locked).and_then(|t| t.clips.iter().find(|c| t_of(q.x) >= c.start && t_of(q.x) < c.end())).map(|c| c.id);
            let on_clip = matches!(*k, Card::Fx(_) | Card::Filter(_) | Card::Transition(_));
            let lp = paint.with_clip_rect(lane);
            match under.filter(|_| on_clip).and_then(|id| p.find(id)) {
                Some((t, cl)) => {
                    let lr = lanes.iter().find(|l| l.0 == t.id).unwrap().2;
                    lp.rect(Rect::from_min_max(pos2(x_of(cl.start), lr.top() + 1.0), pos2(x_of(cl.end()), lr.bottom() - 1.0)), 5, c.accent.gamma_multiply(0.3), Stroke::new(2.0, c.accent), StrokeKind::Inside);
                }
                None => {
                    lp.rect_filled(Rect::from_min_max(pos2(x_of(at), q.y - 14.0), pos2(x_of(at + 3 * TPS), q.y + 14.0)), 5, c.accent.gamma_multiply(0.4));
                }
            }
            if let Some(k) = drop.dnd_release_payload::<Card>() {
                placed = Some((*k, under.filter(|_| on_clip), at));
            }
        }
        // Bayangan saat menggeser atau trim; perubahan baru diterapkan saat dilepas.
        if let Some(d) = self.tl.drag
            && let Some((t, cl)) = p.find(d.clip)
        {
            // Saat jari diangkat, posisi terbaru sudah kosong; posisi interaksi masih ada.
            let m = ui.input(|i| i.pointer.latest_pos().or(i.pointer.interact_pos())).unwrap_or(d.at);
            if let Some(d) = &mut self.tl.drag {
                d.at = m;
            }
            let up = ui.input(|i| i.pointer.any_released() || !i.pointer.any_down());
            // Gulir otomatis di tepi.
            if m.x > lane.right() - 24.0 {
                self.tl.scroll += 6.0 / zoom as f64;
                ui.ctx().request_repaint();
            } else if m.x < lane.left() + 24.0 && self.tl.scroll > 0.0 {
                self.tl.scroll = (self.tl.scroll - 6.0 / zoom as f64).max(0.0);
                ui.ctx().request_repaint();
            }
            let lp = paint.with_clip_rect(Rect::from_min_max(pos2(lane.left(), body.top()), body.max));
            let own = lanes.iter().find(|l| l.0 == t.id).map(|l| l.2).unwrap_or(lane);
            let ripple = ui.input(|i| i.modifiers.alt);
            let fr = p.frame_ticks();
            match d.kind {
                Kind::Move => {
                    let raw = (t_of(m.x) - d.grab).max(0) / fr * fr;
                    let dur = cl.duration();
                    let skip: Vec<u64> = if self.selection.contains(&cl.id) { self.selection.clone() } else { vec![cl.id] };
                    let ((a, sa), (b, sb)) = (self.snap(raw, &skip), self.snap(raw + dur, &skip));
                    let start = match (sa, sb) {
                        (true, true) if (b - dur - raw).abs() < (a - raw).abs() => {
                            guide = Some(b);
                            b - dur
                        }
                        (true, _) => {
                            guide = Some(a);
                            a
                        }
                        (_, true) => {
                            guide = Some(b);
                            b - dur
                        }
                        _ => raw,
                    }
                    .max(0);
                    let to = lanes.iter().find(|l| l.2.y_range().contains(m.y) && l.1 == t.kind).unwrap_or(&(t.id, t.kind, own)).clone();
                    for id in &skip {
                        if let Some((ot, o)) = p.find(*id) {
                            let lr = if *id == cl.id { to.2 } else { lanes.iter().find(|l| l.0 == ot.id).map_or(own, |l| l.2) };
                            let s = o.start + start - cl.start;
                            lp.rect(Rect::from_min_max(pos2(x_of(s), lr.top() + 1.0), pos2(x_of(s + o.duration()), lr.bottom() - 1.0)), 5, c.accent.gamma_multiply(0.35), Stroke::new(1.5, c.accent), StrokeKind::Inside);
                        }
                    }
                    if up {
                        let main = p.tracks.iter().find(|t| t.kind == TrackKind::Video).map(|t| t.id);
                        if self.settings.pack && Some(to.0) == main && t.id == to.0 && skip.len() == 1 {
                            // Track utama rapat: menggeser berarti mengubah urutan.
                            let mid = |c: &Clip| if c.id == cl.id { start + c.duration() / 2 } else { c.start + c.duration() / 2 };
                            let mut v: Vec<&Clip> = t.clips.iter().collect();
                            v.sort_by_key(|c| mid(c));
                            cmds.push(Command::ArrangeClips { clips: v.iter().map(|c| c.id).collect(), start: 0.0 });
                        } else if start != cl.start || to.0 != t.id {
                            cmds.push(if skip.len() > 1 { Command::MoveClips { clips: skip, delta: secs(start - cl.start) } } else { Command::MoveClip { clip: cl.id, start: secs(start), track: Some(to.0) } });
                        }
                        self.tl.drag = None;
                    }
                }
                Kind::Trim(e) => {
                    let (x, s) = self.snap((t_of(m.x) / fr * fr).max(0), &[cl.id]);
                    if s {
                        guide = Some(x);
                    }
                    let (a, b) = if e == Edge::Start { (x.min(cl.end() - fr), cl.end()) } else { (cl.start, x.max(cl.start + fr)) };
                    lp.rect(Rect::from_min_max(pos2(x_of(a), own.top() + 1.0), pos2(x_of(b), own.bottom() - 1.0)), 5, c.accent.gamma_multiply(0.2), Stroke::new(2.0, c.accent), StrokeKind::Inside);
                    lp.text(pos2(x_of(if e == Edge::Start { a } else { b }), own.top() - 3.0), Align2::CENTER_BOTTOM, format!("{:.2} dtk{}", secs(b - a), if ripple { " · rapatkan" } else { "" }), FontId::proportional(12.0), c.text);
                    if up {
                        let old = if e == Edge::Start { cl.start } else { cl.end() };
                        if x != old {
                            cmds.push(Command::TrimClip { clip: cl.id, edge: e, to: secs(x), ripple: ripple || self.packed(&[cl.id]) });
                        }
                        self.tl.drag = None;
                    }
                }
            }
        }
        let lp = paint.with_clip_rect(lane);
        if let Some((origin, current)) = self.marquee_drag {
            let marquee = Rect::from_two_pos(origin, current);
            if marquee.width() >= 4.0 || marquee.height() >= 4.0 {
                let mut picked = vec![];
                for (track_id, _, lr) in &lanes {
                    if let Some(track) = p.track(*track_id).filter(|t| !t.locked) {
                        for cl in &track.clips {
                            let r = Rect::from_min_max(pos2(x_of(cl.start), lr.top() + 1.0), pos2(x_of(cl.end()).max(x_of(cl.start) + 2.0), lr.bottom() - 1.0));
                            if r.intersects(marquee) {
                                picked.push(cl.id);
                            }
                        }
                    }
                }
                self.selection = picked;
                self.range_selection = None;
                self.range_anchor = None;
                if marquee_released {
                    let n = self.selection.len();
                    self.marquee_drag = None;
                    if n > 0 {
                        self.say(format!("{n} klip terpilih. D hapus, Ctrl+Shift+D atau Shift+Delete hapus dan rapatkan, Esc batal."));
                    }
                } else {
                    lp.rect(marquee.intersect(lane), 0, c.accent.gamma_multiply(0.22), Stroke::new(1.5, c.accent), StrokeKind::Inside);
                }
            } else if marquee_released {
                // Klik biasa di mana saja yang bukan klip langsung deselect.
                // Klik klip ditangani clip() dan tetap memilih klip itu.
                let hit_clip = lanes.iter().any(|(track_id, _, lr)| {
                    p.track(*track_id).is_some_and(|track| {
                        track.clips.iter().any(|cl| {
                            let r = Rect::from_min_max(pos2(x_of(cl.start), lr.top() + 1.0), pos2(x_of(cl.end()).max(x_of(cl.start) + 2.0), lr.bottom() - 1.0));
                            r.contains(current)
                        })
                    })
                });
                if !hit_clip {
                    self.selection.clear();
                    self.range_selection = None;
                    self.range_anchor = None;
                }
                self.marquee_drag = None;
            }
        }
        if let Some((a, b)) = self.range_selection.filter(|(a, b)| b > a) {
            let r = Rect::from_min_max(pos2(x_of(a), lane.top()), pos2(x_of(b), lane.bottom()));
            lp.rect(r, 0, c.accent.gamma_multiply(0.28), Stroke::new(2.0, c.accent), StrokeKind::Inside);
            lp.text(pos2(r.center().x, ruler.center().y), Align2::CENTER_CENTER, format!("Rentang I/O {:.2} dtk", secs(b - a)), FontId::proportional(11.0), c.text);
        }
        if let Some(g) = guide {
            lp.vline(x_of(g), body.y_range(), Stroke::new(1.0, c.ok));
        }
        let x = x_of(self.playhead);
        if hp {
            lp.vline(x, ruler.bottom()..=lane.bottom(), Stroke::new(2.0, c.text));
        } else {
        lp.vline(x, lane.y_range(), Stroke::new(1.5, c.accent));
        lp.add(egui::Shape::convex_polygon(vec![pos2(x - 6.0, lane.top()), pos2(x + 6.0, lane.top()), pos2(x + 6.0, lane.top() + 8.0), pos2(x, lane.top() + 14.0), pos2(x - 6.0, lane.top() + 8.0)], c.accent, Stroke::NONE));
        paint.vline(lane.left(), full.y_range(), Stroke::new(1.0, c.line));
        }
        for m in cmds {
            self.run(m);
        }
        if let Some((k, clip, at)) = placed {
            self.apply_card(k, clip, at);
        }
        if self.tl.thumbs.len() > 900 {
            self.tl.thumbs.clear();
        }
    }

    fn track_head(&mut self, ui: &mut egui::Ui, t: &Track, r: Rect, c: Palette, cmds: &mut Vec<Command>) {
        ui.painter().rect_filled(r, 0, c.panel);
        let mut h = ui.new_child(egui::UiBuilder::new().id_salt(("kepala", t.id)).max_rect(r.shrink2(vec2(8.0, 2.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        h.spacing_mut().item_spacing.x = 2.0;
        h.spacing_mut().button_padding = vec2(4.0, 2.0);
        let icon = match t.kind {
            TrackKind::Video => ic::FILM_STRIP,
            TrackKind::Audio => ic::MUSIC_NOTE,
            TrackKind::Text => ic::TEXT_T,
        };
        if self.small {
            h.spacing_mut().button_padding = vec2(2.0, 6.0);
            h.menu_button(RichText::new(icon).size(17.0).color(if t.locked || t.muted || t.hidden { c.accent } else { c.dim }), |ui| {
                let mut act = |ui: &mut egui::Ui, l: &str, m: Command| {
                    if ui.button(l).clicked() {
                        cmds.push(m);
                        ui.close();
                    }
                };
                let set = |muted, hidden, locked| Command::SetTrack { track: t.id, name: None, muted, hidden, locked };
                act(ui, if t.locked { "Buka kunci" } else { "Kunci" }, set(None, None, Some(!t.locked)));
                if t.kind != TrackKind::Text {
                    act(ui, if t.muted { "Bunyikan" } else { "Bisukan" }, set(Some(!t.muted), None, None));
                }
                if t.kind != TrackKind::Audio {
                    act(ui, if t.hidden { "Tampilkan" } else { "Sembunyikan" }, set(None, Some(!t.hidden), None));
                }
                act(ui, "Rapatkan celah", Command::CloseGaps { track: t.id });
                act(ui, "Hapus track", Command::DeleteTrack { track: t.id });
            });
        } else {
            h.label(RichText::new(icon).color(c.dim)).on_hover_text(&t.name);
        }
        let set = |muted, hidden, locked| Command::SetTrack { track: t.id, name: None, muted, hidden, locked };
        if self.small {
            return;
        }
        h.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let b = |ui: &mut egui::Ui, icon: &str, on: bool, tip: &str| {
                let r = ui.add(egui::Button::new(RichText::new(icon).color(if on { c.accent } else { c.dim })).frame(false));
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("{tip} {}", t.name)));
                r.on_hover_text(format!("{tip} {}", t.name)).clicked()
            };
            ui.menu_button(RichText::new(ic::DOTS_THREE_VERTICAL).color(c.dim), |ui| {
                if ui.button("Rapatkan celah").clicked() {
                    cmds.push(Command::CloseGaps { track: t.id });
                    ui.close();
                }
                if ui.button(RichText::new("Hapus track").color(c.danger)).clicked() {
                    cmds.push(Command::DeleteTrack { track: t.id });
                    ui.close();
                }
            });
            if b(ui, if t.locked { ic::LOCK_SIMPLE } else { ic::LOCK_SIMPLE_OPEN }, t.locked, if t.locked { "Buka kunci" } else { "Kunci" }) {
                cmds.push(set(None, None, Some(!t.locked)));
            }
            if t.kind != TrackKind::Text && b(ui, if t.muted { ic::SPEAKER_SLASH } else { ic::SPEAKER_HIGH }, t.muted, if t.muted { "Bunyikan" } else { "Bisukan" }) {
                cmds.push(set(Some(!t.muted), None, None));
            }
            if t.kind != TrackKind::Audio && b(ui, if t.hidden { ic::EYE_SLASH } else { ic::EYE }, t.hidden, if t.hidden { "Tampilkan" } else { "Sembunyikan" }) {
                cmds.push(set(None, Some(!t.hidden), None));
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn clip(&mut self, ui: &mut egui::Ui, p: &Project, t: &Track, cl: &Clip, r: Rect, lane: Rect, c: Palette, cmds: &mut Vec<Command>) {
        let vis = r.intersect(lane);
        let paint = ui.painter().with_clip_rect(vis.intersect(ui.clip_rect()));
        let media = cl.media_id().and_then(|m| p.media(m));
        let name = clip_name(p, cl);
        let group = matches!(cl.content, Content::Group(_));
        let custom = cl.timeline_color.as_deref();
        let group_color = super::theme::accent_color(ui.ctx(), custom.unwrap_or("ungu"));
        let base = if let Some(id) = custom {
            super::theme::clip_color(ui.ctx(), id)
        } else {
            match t.kind {
                _ if group => super::theme::clip_color(ui.ctx(), "ungu"),
                _ if cl.content == Content::Adjust => c.fx,
                TrackKind::Video => c.video,
                TrackKind::Audio => super::theme::clip_color(ui.ctx(), "hijau"),
                TrackKind::Text => c.title,
            }
        };
        let selected = self.selection.contains(&cl.id);
        let id = ui.scope_id().with(("klip", cl.id));
        let resp = ui.interact(vis, id, if t.locked || self.blade_mode || (self.small && !selected) { Sense::click() } else { Sense::click_and_drag() });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, format!("Klip {name}")));
        let dim = t.hidden || (t.kind == TrackKind::Audio && t.muted);
        paint.rect_filled(r, 5, if dim { base.gamma_multiply(0.4) } else { base });
        if group {
            // Penanda grup: garis warna penuh di atas dan lencana GRUP.
            paint.rect_filled(Rect::from_min_max(r.left_top(), pos2(r.right(), r.top() + 4.0)), 2, group_color);
            let badge = Rect::from_min_size(pos2(r.right() - 48.0, r.top() + 6.0), vec2(42.0, 15.0));
            if badge.left() > r.left() + 24.0 {
                paint.rect_filled(badge, 4, group_color);
                paint.text(badge.center(), Align2::CENTER_CENTER, "GRUP", FontId::new(9.5, egui::FontFamily::Name("bold".into())), Color32::BLACK);
            }
        }

        let strip = t.kind == TrackKind::Video;
        // Di HP gambarnya memenuhi klip, tanpa nama file.
        let bare = self.small && strip && media.is_some();
        let img = Rect::from_min_max(pos2(r.left(), r.top() + if bare { 0.0 } else { 17.0 }), pos2(r.right(), r.bottom() - if bare { 0.0 } else { 1.0 }));
        if strip
            && let Some(m) = media
        {
            self.filmstrip(ui, &paint, m, cl, img, vis);
        }
        // Gelombang suara
        if let Some(m) = media.filter(|m| m.has_audio)
            && !cl.muted
            && !bare
            && (t.kind == TrackKind::Audio || strip)
        {
            let a = self.lib.asset(m);
            if let Some(pcm) = &*a.pcm.read().unwrap() {
                let w = if strip { Rect::from_min_max(pos2(r.left(), r.bottom() - 14.0), r.max) } else { Rect::from_min_max(pos2(r.left(), r.top() + 16.0), r.max) };
                if strip {
                    paint.rect_filled(w, 0, Color32::from_black_alpha(110));
                }
                let col = if strip { Color32::from_white_alpha(170) } else { c.text.gamma_multiply(0.75) };
                let peak = |x: f32| {
                    let t = cl.start + ticks(((x - r.left()) / self.tl.zoom) as f64);
                    (cl.source_time(t).max(0) / TICKS_PER_SAMPLE) as usize / crate::media::PEAK
                };
                let mut x = (vis.left() / 2.0).floor() * 2.0;
                while x < vis.right() {
                    let (i, j) = (peak(x), peak(x + 2.0));
                    let v = pcm.peaks.get(i..(j + 1).max(i + 1).min(pcm.peaks.len())).and_then(|s| s.iter().max()).copied().unwrap_or(0) as f32 / 255.0;
                    let g = cl.value(Prop::Volume, cl.start + ticks(((x - r.left()) / self.tl.zoom) as f64)).min(1.5);
                    let h = (v.sqrt() * g * w.height()).min(w.height()).max(1.0);
                    paint.rect_filled(Rect::from_min_max(pos2(x, w.bottom() - h), pos2(x + 1.4, w.bottom())), 0, col);
                    x += 2.0;
                }
            }
        }
        // Segitiga fade
        let z = self.tl.zoom;
        let px = |t: Ticks| (secs(t) * z as f64) as f32;
        for (len, left) in [(cl.fade_in.max(cl.video_fade_in), true), (cl.fade_out.max(cl.video_fade_out), false)] {
            if len > 0 {
                let (a, b) = if left { (r.left_top(), r.left_top() + vec2(px(len), 0.0)) } else { (r.right_top(), r.right_top() - vec2(px(len), 0.0)) };
                paint.add(egui::Shape::convex_polygon(vec![a, b, pos2(a.x, r.bottom())], Color32::from_black_alpha(100), Stroke::NONE));
            }
        }
        let mut label = String::new();
        if let Some(m) = media
            && m.kind == MediaKind::Image
        {
            label += ic::IMAGE;
            label += " ";
        }
        if bare { label.clear() } else { label += &name }
        if !cl.speed.is_normal() {
            label += &format!("  {} {}", ic::GAUGE, cl.speed.label());
        }
        if cl.content != Content::Adjust {
            if !cl.fx.is_empty() {
                label += &format!("  {}", ic::STAR_FOUR);
            }
            if cl.filter.is_some() || cl.grade.is_some() {
                label += &format!("  {}", ic::CIRCLE_HALF);
            }
        }
        if cl.anim_in.is_some() || cl.anim_out.is_some() || cl.anim_loop.is_some() {
            label += &format!("  {}", ic::SPARKLE);
        }
        if cl.muted {
            label += &format!("  {}", ic::SPEAKER_SLASH);
        }
        if bare && !label.is_empty() {
            let g = paint.layout_no_wrap(label.trim().into(), FontId::proportional(11.0), Color32::WHITE);
            let b = Rect::from_min_size(pos2(r.left().max(lane.left()) + 4.0, r.top() + 3.0), g.size() + vec2(8.0, 3.0));
            paint.rect_filled(b, 4, Color32::from_black_alpha(150));
            paint.galley(b.min + vec2(4.0, 1.5), g, Color32::WHITE);
            label.clear();
        }
        if bare && selected {
            paint.text(r.right_top() + vec2(-20.0, 4.0), Align2::RIGHT_TOP, format!("{:.1} dtk", secs(cl.duration())), FontId::proportional(11.0), Color32::WHITE);
        }
        let ty = if t.kind == TrackKind::Text || cl.content == Content::Adjust { r.center().y - 7.0 } else { r.top() + 2.0 };
        paint.text(pos2(r.left().max(lane.left()) + 8.0, ty), Align2::LEFT_TOP, label, FontId::proportional(11.5), c.text);
        for k in cl.keys.values().flatten() {
            let q = pos2(r.left() + px(k.t), r.bottom() - 7.0);
            paint.add(egui::Shape::convex_polygon(vec![q + vec2(0.0, -4.0), q + vec2(4.0, 0.0), q + vec2(0.0, 4.0), q + vec2(-4.0, 0.0)], Color32::WHITE, Stroke::new(1.0, Color32::BLACK)));
        }
        if let Some(tr) = cl.transition {
            let w = px(tr.duration).clamp(10.0, 60.0);
            let b = Rect::from_center_size(pos2(r.left() + w / 4.0, r.center().y), vec2(w, 18.0));
            ui.painter().with_clip_rect(lane.intersect(ui.clip_rect())).rect(b, 4, c.raised, Stroke::new(1.0, c.accent), StrokeKind::Inside);
            if w > 16.0 {
                ui.painter().with_clip_rect(lane.intersect(ui.clip_rect())).text(b.center(), Align2::CENTER_CENTER, ic::ARROWS_LEFT_RIGHT, FontId::proportional(12.0), c.text);
            }
        }
        paint.rect_stroke(r, 5, if selected { Stroke::new(2.0, c.chosen) } else if group { Stroke::new(2.0, group_color) } else { Stroke::new(1.0, Color32::from_black_alpha(70)) }, StrokeKind::Inside);

        if self.blade_mode && !t.locked {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        if resp.clicked() && self.blade_mode && !t.locked {
            if let Some(q) = resp.interact_pointer_pos() {
                let at = cl.start + ticks(((q.x - r.left()) / z) as f64);
                if at > cl.start && at < cl.end() {
                    self.seek(at);
                    cmds.push(Command::SplitClip { clip: Some(cl.id), at: secs(at) });
                }
            }
        } else if resp.clicked() || resp.secondary_clicked() {
            self.range_selection = None;
            self.range_anchor = None;
            let multi = self.multi || ui.input(|i| i.modifiers.command || i.modifiers.shift);
            if multi {
                if selected { self.selection.retain(|x| *x != cl.id) } else { self.selection.push(cl.id) }
            } else if !(resp.secondary_clicked() && selected) {
                self.selection = vec![cl.id];
            }
        }
        if resp.drag_started_by(egui::PointerButton::Primary)
            && let Some(q) = ui.input(|i| i.pointer.press_origin())
        {
            let alt = ui.input(|i| i.modifiers.alt);
            let name_strip = !self.small && q.y <= r.top() + 17.0;
            if self.small || alt || name_strip {
                self.marquee_drag = None;
                self.range_selection = None;
                if !selected {
                    self.selection = vec![cl.id];
                }
                self.tl.drag = Some(Drag { clip: cl.id, kind: Kind::Move, grab: ticks(((q.x - r.left()) / z) as f64), at: q });
            }
        }
        resp.context_menu(|ui| {
            let mut act = |ui: &mut egui::Ui, l: &str, m: Command| {
                if ui.button(l).clicked() {
                    cmds.push(m);
                    ui.close();
                }
            };
            act(ui, "Potong di garis putar", Command::SplitClip { clip: Some(cl.id), at: secs(self.playhead) });
            act(ui, "Potong semua track (Ctrl+Shift+B)", Command::SplitClip { clip: None, at: secs(self.playhead) });
            act(ui, "Gandakan", Command::DuplicateClip { clip: cl.id });
            if media.is_some_and(|m| m.has_audio) {
                if media.is_some_and(|m| m.kind == MediaKind::Video) {
                    act(ui, "Pisahkan audio", Command::DetachAudio { clip: cl.id });
                }
                act(ui, "Cari ketukan musik", Command::AddBeats { clip: cl.id });
                act(ui, "Buang bagian hening", Command::RemoveSilence { clip: cl.id, threshold_db: -38.0, min_silence: 0.6, padding: 0.12 });
            }
            let mut picked_color: Option<Command> = None;
            ui.menu_button("Ganti warna", |ui| {
                for (id, label, ..) in super::theme::ACCENTS {
                    let selected = cl.timeline_color.as_deref() == Some(*id);
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 7.0, super::theme::accent_color(ui.ctx(), id));
                        if ui.selectable_label(selected, *label).clicked() {
                            picked_color = Some(Command::SetClip { clip: cl.id, set: crate::commands::ClipPatch { timeline_color: Some(Some((*id).into())), ..Default::default() } });
                            ui.close();
                        }
                    });
                }
                ui.separator();
                if ui.button("Warna bawaan").clicked() {
                    picked_color = Some(Command::SetClip { clip: cl.id, set: crate::commands::ClipPatch { timeline_color: Some(None), ..Default::default() } });
                    ui.close();
                }
            });
            ui.separator();
            act(ui, "Hapus", Command::DeleteClips { clips: vec![cl.id], ripple: false });
            act(ui, "Hapus dan rapatkan", Command::DeleteClips { clips: vec![cl.id], ripple: true });
            if self.selection.len() > 1 || matches!(cl.content, Content::Group(_)) {
                ui.separator();
                self.join_menu(ui);
            }
            if let Some(cmd) = picked_color {
                cmds.push(cmd);
            }
        });
        // Pegangan trim di kedua tepi
        let grip = if self.small { 16.0 } else { 7.0 };
        if !t.locked && !self.blade_mode && r.width() > 2.0 * grip && (!self.small || selected) {
            for (e, x) in [(Edge::Start, r.left()), (Edge::End, r.right())] {
                let g = Rect::from_min_max(pos2(if e == Edge::Start { x } else { x - grip }, r.top()), pos2(if e == Edge::Start { x + grip } else { x }, r.bottom()));
                if !g.intersects(lane) {
                    continue;
                }
                let h = ui.interact(g.intersect(lane), id.with(e == Edge::Start), Sense::drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
                if h.hovered() || selected {
                    paint.rect_filled(g.shrink2(vec2(2.0, 8.0)), 2, Color32::from_white_alpha(if h.hovered() { 230 } else { 130 }));
                }
                if h.drag_started() {
                    self.marquee_drag = None;
                    self.range_selection = None;
                    self.selection = vec![cl.id];
                    self.tl.drag = Some(Drag { clip: cl.id, kind: Kind::Trim(e), grab: 0, at: g.center() });
                }
            }
        }
    }

    fn filmstrip(&mut self, ui: &egui::Ui, paint: &egui::Painter, m: &Media, cl: &Clip, r: Rect, vis: Rect) {
        let a = self.lib.asset(m);
        let w = (r.height() * m.width as f32 / m.height.max(1) as f32).clamp(12.0, 160.0);
        let mut i = ((vis.left() - r.left()) / w).floor().max(0.0);
        while r.left() + i * w < vis.right() {
            let x = r.left() + i * w;
            i += 1.0;
            let t = cl.source_time(cl.start + ticks((((x - r.left()) + w * 0.5) / self.tl.zoom) as f64));
            let tex = match (&a.proxy, &*a.image.read().unwrap()) {
                (Some(reel), _) if !reel.is_empty() => {
                    // Dibulatkan ke seperempat detik supaya cache tetap kecil.
                    let q = (reel.fps / 4.0).max(1.0) as usize;
                    let k = (reel.index(t) / q * q).min(reel.len() - 1);
                    self.thumb(ui, reel.id, k, || reel.decode(k).ok())
                }
                (_, Some(f)) => self.thumb(ui, f.id, 0, || Some(crate::media::Frame::new(f.w, f.h, f.data.clone()))),
                _ => None,
            };
            if let Some(tex) = tex {
                paint.image(tex, Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height())), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
    }
    /// Gambar kecil dari cache; paling banyak beberapa dibuat per gambar supaya tidak tersendat.
    pub(crate) fn thumb(&mut self, ui: &egui::Ui, reel: u64, k: usize, f: impl FnOnce() -> Option<crate::media::Frame>) -> Option<egui::TextureId> {
        if let Some(t) = self.tl.thumbs.get(&(reel, k)) {
            return Some(t.id());
        }
        let id = egui::Id::unique("jatah-gambar");
        let pass = ui.ctx().cumulative_pass_nr();
        let (n, used) = ui.data(|d| d.get_temp::<(u64, u32)>(id)).unwrap_or((0, 0));
        let used = if n == pass { used } else { 0 };
        if used >= 4 {
            ui.ctx().request_repaint();
            return None;
        }
        ui.data_mut(|d| d.insert_temp(id, (pass, used + 1)));
        let f = f()?;
        let i = image::RgbaImage::from_raw(f.w, f.h, f.data)?;
        let k2 = (112.0 / f.h as f32).min(1.0);
        let i = image::imageops::thumbnail(&i, ((f.w as f32 * k2) as u32).max(1), ((f.h as f32 * k2) as u32).max(1));
        let ci = egui::ColorImage::from_rgba_premultiplied([i.width() as usize, i.height() as usize], i.as_raw());
        let t = ui.ctx().load_texture("gambar-kecil", ci, egui::TextureOptions::LINEAR);
        let r = t.id();
        self.tl.thumbs.insert((reel, k), t);
        Some(r)
    }
}
