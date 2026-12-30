//! Panel wajah, tubuh, kuas, cahaya, dan kunci kamera, berikut cara memakainya langsung di pratinjau.
use super::inspector::{Unit, note, row, section};
use super::lang::S;
use super::theme::{bold, pal};
use super::{App, Goal, Pick};
use crate::commands::{ClipPatch, Command};
use crate::figure::{Beauty, Body, Figure, MAX_PUSH, Paint, Push, Relight, SHAPES, Tint, grid};
use crate::media::Frame;
use crate::model::*;
use crate::scene::{canvas_to_source, source_to_canvas};
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use egui_phosphor::regular as ic;
use std::sync::Arc;

/// Kuas potong latar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Cut {
    QuickKeep,
    Keep,
    QuickErase,
    Erase,
}
impl Cut {
    const ALL: [(Cut, &'static str); 4] = [(Cut::QuickKeep, "Kuas cepat"), (Cut::Keep, "Kuas"), (Cut::QuickErase, "Penghapus cepat"), (Cut::Erase, "Penghapus")];
}
/// Kuas bentuk.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Mold {
    Push,
    Grow,
    Shrink,
}
pub(crate) struct State {
    /// Wajah yang sedang diatur; 0 = semua.
    pub face: u32,
    cut: Cut,
    mold: Mold,
    /// Jari-jari kuas, bagian dari tinggi gambar.
    size: f32,
    power: f32,
    /// Sapuan yang sedang ditarik, di gambar sumber.
    stroke: Vec<(f32, f32)>,
    center: bool,
    keep_size: bool,
}
impl Default for State {
    fn default() -> Self {
        State { face: 0, cut: Cut::QuickKeep, mold: Mold::Push, size: 0.06, power: 0.5, stroke: vec![], center: true, keep_size: false }
    }
}

const LIPS: [(&str, [u8; 3]); 8] = [("Merah klasik", [190, 22, 44]), ("Ceri", [150, 14, 50]), ("Mawar", [206, 74, 100]), ("Koral", [232, 96, 82]), ("Persik", [228, 132, 104]), ("Nude", [178, 104, 88]), ("Plum", [116, 34, 82]), ("Fanta", [226, 40, 126])];
const BLUSH: [(&str, [u8; 3]); 5] = [("Merah muda", [244, 128, 146]), ("Persik", [248, 154, 112]), ("Koral", [240, 112, 100]), ("Mawar", [214, 92, 122]), ("Aprikot", [240, 170, 122])];
const SHADOW: [(&str, [u8; 3]); 6] = [("Cokelat", [124, 78, 54]), ("Emas", [200, 150, 70]), ("Ungu", [124, 80, 156]), ("Biru", [64, 104, 170]), ("Hijau", [70, 128, 98]), ("Asap", [60, 58, 66])];

impl App {
    fn put_figure(&mut self, id: u64, f: Figure, key: &str) {
        self.patch(id, ClipPatch { figure: Some(Box::new(f)), ..Default::default() }, key);
    }

    // ---------- Wajah ----------

    /// Wajah yang ditemukan di media klip ini. `None` = belum dicari.
    fn people(&self, cl: &Clip) -> Option<Vec<u32>> {
        let m = self.p.media(cl.media_id()?)?;
        let a = self.lib.asset(m);
        let g = a.faces.read().unwrap();
        g.as_ref().map(|f| f.people())
    }
    fn face_picker(&mut self, ui: &mut egui::Ui, cl: &Clip) {
        let Some(m) = cl.media_id().and_then(|m| self.p.media(m)) else { return };
        let a = self.lib.asset(m);
        match self.people(cl) {
            None if self.lib.is_running(&a, "faces") => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(self.t(S::FindingFaces));
                });
            }
            None => {
                if ui.button(self.tf1(S::FindFaces, ic::USER_FOCUS)).on_hover_text(self.t(S::FindFacesHover)).clicked() {
                    crate::wajah::start(&self.lib, &a);
                }
            }
            Some(v) if v.is_empty() => note(ui, self.t(S::NoClearFace)),
            Some(v) => {
                if self.rias.face != 0 && !v.contains(&self.rias.face) {
                    self.rias.face = 0;
                }
                let all_faces = self.t(S::AllFaces);
                let faces: Vec<String> = v.iter().take(8).map(|id| self.tf1(S::FaceNumber, id)).collect();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    ui.selectable_value(&mut self.rias.face, 0, all_faces);
                    for (id, l) in v.iter().take(8).zip(faces) {
                        ui.selectable_value(&mut self.rias.face, *id, l);
                    }
                });
            }
        }
    }
    /// Slider dari daftar pengatur wajah.
    fn dials(&mut self, ui: &mut egui::Ui, cl: &Clip, range: std::ops::Range<usize>) {
        for (id, label, lo, get, set) in &Beauty::DIALS[range] {
            let b = cl.figure.face(self.rias.face);
            let mut v = get(&b);
            let (ch, end) = row(ui, label, &mut v, *lo..=1.0, Unit::Percent);
            if ch {
                let mut b = b;
                set(&mut b, v);
                let mut f = cl.figure.clone();
                f.set_face(b);
                self.put_figure(cl.id, f, &format!("wajah-{id}"));
            }
            if end {
                self.seal();
            }
        }
    }
    fn tints(&mut self, ui: &mut egui::Ui, cl: &Clip, label: &str, list: &[(&str, [u8; 3])], pick: fn(&mut Beauty) -> &mut Option<Tint>) {
        let c = pal(ui.ctx());
        let mut b = cl.figure.face(self.rias.face);
        let old = *pick(&mut b);
        let mut new = old;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.allocate_ui_with_layout(vec2(78.0, 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(78.0);
                ui.label(label);
            });
            for (n, rgb) in list {
                let on = old.is_some_and(|t| t.color == *rgb);
                let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, format!("{label} {n}")));
                ui.painter().circle_filled(r.center(), 9.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                if on || resp.hovered() || resp.has_focus() {
                    ui.painter().circle_stroke(r.center(), 11.0, Stroke::new(2.0, if on { c.accent } else { c.dim }));
                }
                if resp.on_hover_text(*n).clicked() {
                    new = (!on).then(|| Tint { color: *rgb, amount: old.map_or(0.6, |t| t.amount) });
                }
            }
        });
        if let Some(t) = &mut new {
            let (ch, end) = row(ui, &format!("Tebal {}", label.to_lowercase()), &mut t.amount, 0.05..=1.0, Unit::Percent);
            if end && !ch {
                self.seal();
            }
        }
        if new != old {
            *pick(&mut b) = new;
            let mut f = cl.figure.clone();
            f.set_face(b);
            self.put_figure(cl.id, f, &format!("rias-{label}"));
            if new.map(|t| t.color) != old.map(|t| t.color) {
                self.seal();
            }
        }
    }

    pub(super) fn retouch(&mut self, ui: &mut egui::Ui, cl: &Clip) {
        let d = Default::default;
        ui.label(bold(self.t(S::Skin)));
        self.value(ui, cl.id, self.t(S::SmoothSkin), cl.skin, 0.0..=1.0, Unit::Percent, |v| ClipPatch { skin: Some(v), ..d() });
        self.value(ui, cl.id, self.t(S::BrightenSkin), cl.skin_bright, -1.0..=1.0, Unit::Percent, |v| ClipPatch { skin_bright: Some(v), ..d() });
        self.value(ui, cl.id, self.t(S::SkinTone), cl.skin_tone, -1.0..=1.0, Unit::Percent, |v| ClipPatch { skin_tone: Some(v), ..d() });
        note(ui, self.t(S::SkinNote));
        ui.separator();
        ui.label(bold(self.t(S::Face)));
        self.face_picker(ui, cl);
        let face_care = self.t(S::FaceCare);
        section(ui, face_care, true, |ui| self.dials(ui, cl, SHAPES..Beauty::DIALS.len() - 1));
        let face_shape = self.t(S::FaceShape);
        section(ui, face_shape, false, |ui| self.dials(ui, cl, 0..SHAPES));
        let makeup = self.t(S::Makeup);
        section(ui, makeup, false, |ui| {
            self.tints(ui, cl, self.t(S::Lipstick), &LIPS, |b| &mut b.lip);
            self.tints(ui, cl, self.t(S::Blush), &BLUSH, |b| &mut b.blush);
            self.tints(ui, cl, self.t(S::EyeShadow), &SHADOW, |b| &mut b.shadow);
        });
        let hide_face = self.t(S::HideFace);
        section(ui, hide_face, false, |ui| {
            self.dials(ui, cl, Beauty::DIALS.len() - 1..Beauty::DIALS.len());
            let b = cl.figure.face(self.rias.face);
            let mut m = b.mosaic;
            if ui.checkbox(&mut m, self.t(S::MosaicNotBlur)).changed() {
                let mut f = cl.figure.clone();
                f.set_face(Beauty { mosaic: m, hide: if b.hide == 0.0 { 0.7 } else { b.hide }, ..b });
                self.put_figure(cl.id, f, "sensor");
                self.seal();
            }
            note(ui, self.t(S::SensorNote));
        });
        let shape_brush = self.t(S::ShapeBrush);
        section(ui, shape_brush, false, |ui| {
            note(ui, self.t(S::ShapeBrushNote));
            let on = self.pick == Pick::Mold(cl.id);
            ui.horizontal_wrapped(|ui| {
                for (k, l) in [(Mold::Push, self.t(S::Push)), (Mold::Grow, self.t(S::Grow)), (Mold::Shrink, self.t(S::ShrinkMold))] {
                    if ui.selectable_label(on && self.rias.mold == k, l).clicked() {
                        self.rias.mold = k;
                        self.hold_brush(cl, Pick::Mold(cl.id));
                    }
                }
                if on && ui.button(self.t(S::Done)).clicked() {
                    self.pick = Pick::None;
                }
            });
            self.brush_sliders(ui, true);
            if !cl.figure.pushes.is_empty() && ui.button(self.t(S::ClearAllShapeStrokes)).clicked() {
                self.put_figure(cl.id, Figure { pushes: vec![], ..cl.figure.clone() }, "bentuk-ulang");
                self.seal();
            }
        });
        let used = !cl.figure.faces.is_empty() || cl.skin != 0.0 || cl.skin_bright != 0.0 || cl.skin_tone != 0.0;
        if used && ui.button(self.t(S::ResetRetouch)).clicked() {
            let f = Figure { faces: vec![], ..cl.figure.clone() };
            self.run(Command::SetClip { clip: cl.id, set: ClipPatch { figure: Some(Box::new(f)), skin: Some(0.0), skin_bright: Some(0.0), skin_tone: Some(0.0), ..d() } });
        }
    }

    pub(super) fn body(&mut self, ui: &mut egui::Ui, cl: &Clip) {
        ui.label(bold(self.t(S::BodyShape)));
        note(ui, self.t(S::BodyNote));
        for (id, label, lo, get, set) in Body::DIALS {
            let mut v = get(&cl.figure.body);
            let (ch, end) = row(ui, label, &mut v, *lo..=1.0, Unit::Percent);
            if ch {
                let mut f = cl.figure.clone();
                set(&mut f.body, v);
                self.put_figure(cl.id, f, &format!("tubuh-{id}"));
            }
            if end {
                self.seal();
            }
        }
        let wait = cl.media_id().and_then(|m| self.p.media(m)).filter(|_| cl.figure.needs_matte()).is_some_and(|m| self.lib.asset(m).matte.read().unwrap().is_none());
        if wait {
            note(ui, self.t(S::SearchingSilhouette));
        }
        if cl.figure.needs_matte() && ui.button(self.t(S::ResetBody)).clicked() {
            self.put_figure(cl.id, Figure { body: Body::default(), ..cl.figure.clone() }, "tubuh-ulang");
            self.seal();
        }
        note(ui, self.t(S::BodyFxNote));
    }

    // ---------- Kuas ----------

    fn brush_sliders(&mut self, ui: &mut egui::Ui, power: bool) {
        row(ui, self.t(S::BrushSize), &mut self.rias.size, 0.01..=0.3, Unit::Percent);
        if power {
            row(ui, self.t(S::BrushStrength), &mut self.rias.power, 0.05..=1.0, Unit::Percent);
        }
    }
    /// Pegang kuas. Sapuan lama berlaku pada satu waktu, jadi kembali ke sana dulu.
    fn hold_brush(&mut self, cl: &Clip, p: Pick) {
        self.player.pause();
        let f = &cl.figure;
        let at = match p {
            Pick::Mold(_) if !f.pushes.is_empty() => Some(f.push_at),
            Pick::Cut(_) => f.paint.as_ref().filter(|p| !p.track.is_empty()).map(|p| p.at),
            _ => None,
        };
        let t = at.map(|s| cl.timeline_time(s)).unwrap_or(self.playhead).clamp(cl.start, cl.end() - 1);
        if t != self.playhead {
            self.seek(t);
        }
        self.pick = p;
    }
    /// Bagian "Potong dengan kuas" di halaman potong latar.
    pub(super) fn cut_brush(&mut self, ui: &mut egui::Ui, cl: &Clip, video: bool) {
        ui.label(bold(self.t(S::CutWithBrush)));
        note(ui, self.t(S::CutBrushNote));
        let on = self.pick == Pick::Cut(cl.id);
        ui.horizontal_wrapped(|ui| {
            for (k, l) in Cut::ALL {
                if ui.selectable_label(on && self.rias.cut == k, l).clicked() {
                    self.rias.cut = k;
                    self.hold_brush(cl, Pick::Cut(cl.id));
                }
            }
            if on && ui.button(self.t(S::Done)).clicked() {
                self.pick = Pick::None;
            }
        });
        self.brush_sliders(ui, false);
        let Some(p) = &cl.figure.paint else { return };
        ui.horizontal_wrapped(|ui| {
            if video && p.keeps() && ui.button(self.tf1(S::FollowObjectMotion, ic::CROSSHAIR)).on_hover_text(self.t(S::FollowObjectHover)).clicked() {
                self.follow_paint(cl, p);
            }
            if ui.button(self.t(S::DeleteBrushCut)).clicked() {
                self.put_figure(cl.id, Figure { paint: None, ..cl.figure.clone() }, "potong-ulang");
                self.seal();
            }
        });
        if !p.track.is_empty() {
            note(ui, self.t(S::CutFollowsObject));
        }
    }
    fn follow_paint(&mut self, cl: &Clip, p: &Paint) {
        let (w, h) = (p.w as usize, p.h as usize);
        let (mut a, mut b) = ([w, h], [0, 0]);
        for (i, _) in p.cells().iter().enumerate().filter(|c| *c.1 > 0) {
            let q = [i % w, i / w];
            (a, b) = ([a[0].min(q[0]), a[1].min(q[1])], [b[0].max(q[0] + 1), b[1].max(q[1] + 1)]);
        }
        if b[0] <= a[0] {
            return;
        }
        let f = |v: usize, n: usize| v as f32 / n as f32;
        let (x0, y0, x1, y1) = (f(a[0], w), f(a[1], h), f(b[0], w), f(b[1], h));
        self.track_box(cl, p.at, [(x0 + x1) / 2.0, (y0 + y1) / 2.0, x1 - x0, y1 - y0], Goal::Paint);
    }

    /// Mode kuas dan cahaya di pratinjau. Benar bila kliknya sudah dipakai.
    pub(super) fn brush_canvas(&mut self, ui: &egui::Ui, r: &egui::Response, rect: Rect, paint: &Painter) -> bool {
        let id = match self.pick {
            Pick::Cut(c) | Pick::Mold(c) | Pick::Light(c) => c,
            _ => return false,
        };
        let c = pal(ui.ctx());
        let p = self.p.clone();
        let Some(cl) = p.clip(id).cloned().filter(|c| c.media_id().is_some()) else {
            self.pick = Pick::None;
            return false;
        };
        let at = self.playhead;
        let norm = |q: Pos2| ((q.x - rect.left()) / rect.width() - 0.5, (q.y - rect.top()) / rect.height() - 0.5);
        let show = |u: f32, v: f32| source_to_canvas(&p, &cl, at, u, v).map(|(x, y)| pos2(rect.left() + (x + 0.5) * rect.width(), rect.top() + (y + 0.5) * rect.height()));
        let hint = |s: &str| {
            paint.rect_filled(Rect::from_center_size(rect.center_top() + vec2(0.0, 20.0), vec2(330f32.min(rect.width()), 24.0)), 6, Color32::from_black_alpha(150));
            paint.text(rect.center_top() + vec2(0.0, 20.0), Align2::CENTER_CENTER, s, FontId::proportional(13.0), Color32::WHITE);
        };
        let here = r.interact_pointer_pos().or(r.hover_pos());
        if matches!(self.pick, Pick::Light(_)) {
            hint(self.t(S::DragToLight));
            let l = cl.relight.unwrap_or_default();
            if (r.dragged() || r.clicked())
                && let Some((x, y)) = here.map(norm).and_then(|q| to_clip(&p, &cl, at, q))
            {
                self.patch(id, ClipPatch { relight: Some(Some(Relight { x, y, ..l })), ..Default::default() }, "cahaya");
            }
            if r.drag_stopped() || r.clicked() {
                self.seal();
            }
            if let Some(q) = from_clip(&cl, l.x, l.y).and_then(|(u, v)| show(u, v)) {
                paint.circle(q, 11.0, Color32::from_rgb(l.color[0], l.color[1], l.color[2]), Stroke::new(2.0, Color32::WHITE));
                paint.text(q, Align2::CENTER_CENTER, ic::SUN, FontId::proportional(15.0), Color32::BLACK);
            }
            return true;
        }
        let cut = matches!(self.pick, Pick::Cut(_));
        hint(if cut { self.t(S::DragPartHint) } else { self.t(S::DragShapeHint) });
        r.clone().on_hover_cursor(CursorIcon::Crosshair);
        let now = here.and_then(|q| canvas_to_source(&p, &cl, at, norm(q).0, norm(q).1));
        // Ukuran kuas di layar mengikuti besarnya klip.
        let size = self.rias.size;
        let radius = |u: f32, v: f32| show(u, v).zip(show(u, v + 0.1)).map_or(10.0, |(a, b)| a.distance(b) * size * 10.0);
        if let (Some(q), Some((u, v))) = (here, now) {
            paint.circle_stroke(q, radius(u, v), Stroke::new(1.5, Color32::WHITE));
            paint.circle_stroke(q, radius(u, v) + 1.5, Stroke::new(1.0, Color32::from_black_alpha(140)));
        }
        let begin = r.drag_started() || r.clicked();
        if begin {
            self.rias.stroke.clear();
        }
        if (r.dragged() || begin)
            && let Some(q) = now
        {
            let a = p.media(cl.media_id().unwrap()).map_or(1.0, |m| m.width as f32 / m.height.max(1) as f32);
            let last = self.rias.stroke.last().copied();
            let step = self.rias.size * if cut { 0.3 } else { 0.2 };
            let far = last.is_none_or(|l| ((l.0 - q.0) * a).hypot(l.1 - q.1) >= step);
            if far {
                self.rias.stroke.push(q);
                if !cut {
                    self.mold(&cl, last, q);
                }
            }
        }
        if cut {
            let col = if matches!(self.rias.cut, Cut::QuickErase | Cut::Erase) { c.danger } else { c.accent };
            for (u, v) in &self.rias.stroke {
                if let Some(q) = show(*u, *v) {
                    paint.circle_filled(q, radius(*u, *v), col.gamma_multiply(0.35));
                }
            }
        }
        if r.drag_stopped() || r.clicked() {
            let s = std::mem::take(&mut self.rias.stroke);
            if cut {
                self.cut_stroke(&cl, &s);
            } else {
                self.seal();
            }
        }
        true
    }
    fn mold(&mut self, cl: &Clip, last: Option<(f32, f32)>, q: (f32, f32)) {
        let mut f = cl.figure.clone();
        if f.pushes.len() >= MAX_PUSH {
            self.fail(self.t(S::StrokesFull));
            self.pick = Pick::None;
            return;
        }
        let (k, d) = match self.rias.mold {
            Mold::Push => match last {
                Some(l) => (0.0, (q.0 - l.0, q.1 - l.1)),
                None => return,
            },
            Mold::Grow => (self.rias.power * 0.16, (0.0, 0.0)),
            Mold::Shrink => (self.rias.power * -0.16, (0.0, 0.0)),
        };
        if f.pushes.is_empty() {
            f.push_at = cl.source_time(self.playhead);
        }
        let s = 0.25 + self.rias.power;
        f.pushes.push(Push { x: q.0, y: q.1, dx: d.0 * s, dy: d.1 * s, r: self.rias.size, k });
        self.put_figure(cl.id, f, "kuas-bentuk");
    }
    /// Gambar sumber pada waktu garis putar, untuk kuas cepat.
    fn source_frame(&self, cl: &Clip) -> Option<Arc<Frame>> {
        let m = self.p.media(cl.media_id()?)?;
        let a = self.lib.asset(m);
        match &a.proxy {
            Some(r) => r.decode(r.index(cl.source_time(self.playhead)).min(r.len().saturating_sub(1))).ok().map(Arc::new),
            None => a.image.read().unwrap().clone(),
        }
    }
    fn cut_stroke(&mut self, cl: &Clip, s: &[(f32, f32)]) {
        let Some(m) = cl.media_id().and_then(|m| self.p.media(m)) else { return };
        let (w, h) = grid(m.width, m.height);
        let old = cl.figure.paint.clone().filter(|p| (p.w, p.h) == (w, h));
        let mut cells = old.as_ref().map_or(vec![0i8; (w * h) as usize], |p| p.cells());
        let r = (self.rias.size * h as f32).max(0.7);
        let mut hit = vec![];
        for (u, v) in s {
            let (x, y) = (u * w as f32, v * h as f32);
            for j in ((y - r).floor().max(0.0) as i32)..=((y + r).ceil().min(h as f32 - 1.0) as i32) {
                for i in ((x - r).floor().max(0.0) as i32)..=((x + r).ceil().min(w as f32 - 1.0) as i32) {
                    if (i as f32 + 0.5 - x).hypot(j as f32 + 0.5 - y) <= r {
                        hit.push((j as u32 * w + i as u32) as usize);
                    }
                }
            }
        }
        hit.sort();
        hit.dedup();
        if hit.is_empty() {
            return;
        }
        let quick = matches!(self.rias.cut, Cut::QuickKeep | Cut::QuickErase);
        let mark = if matches!(self.rias.cut, Cut::QuickKeep | Cut::Keep) { 1 } else { -1 };
        if quick && let Some(f) = self.source_frame(cl) {
            for (i, on) in crate::rupa::grow(&f, w as usize, h as usize, &hit).into_iter().enumerate() {
                if on {
                    cells[i] = mark;
                }
            }
        }
        hit.iter().for_each(|i| cells[*i] = mark);
        let mut p = old.unwrap_or_default();
        if p.track.is_empty() {
            p.at = cl.source_time(self.playhead);
        }
        p.set_cells(w, h, &cells);
        self.put_figure(cl.id, Figure { paint: Some(p), ..cl.figure.clone() }, "kuas-potong");
        self.seal();
    }

    // ---------- Cahaya ----------

    pub(super) fn light(&mut self, ui: &mut egui::Ui, cl: &Clip) {
        let mut on = cl.relight.is_some();
        if ui.checkbox(&mut on, self.t(S::AddLight)).on_hover_text(self.t(S::AddLightHover)).changed() {
            self.run(Command::SetClip { clip: cl.id, set: ClipPatch { relight: Some(on.then(Relight::default)), ..Default::default() } });
            self.pick = if on { Pick::Light(cl.id) } else { Pick::None };
        }
        let Some(l) = cl.relight else { return };
        let set = |l: Relight| ClipPatch { relight: Some(Some(l)), ..Default::default() };
        let mut col = l.color;
        ui.horizontal(|ui| {
            ui.label(self.t(S::Color));
            if ui.color_edit_button_srgb(&mut col).changed() {
                self.patch(cl.id, set(Relight { color: col, ..l }), "warna-cahaya");
            }
            let placing = self.pick == Pick::Light(cl.id);
            if ui.selectable_label(placing, self.tf1(S::PlaceInImage, ic::SUN)).clicked() {
                self.pick = if placing { Pick::None } else { Pick::Light(cl.id) };
            }
        });
        self.value(ui, cl.id, self.t(S::LightBrightness), l.amount, 0.0..=1.0, Unit::Percent, |v| set(Relight { amount: v, ..l }));
        self.value(ui, cl.id, self.t(S::LightWidth), l.radius, 0.05..=2.0, Unit::Percent, |v| set(Relight { radius: v, ..l }));
        self.value(ui, cl.id, self.t(S::DarkenAround), l.dim, 0.0..=1.0, Unit::Percent, |v| set(Relight { dim: v, ..l }));
    }

    // ---------- Kunci kamera ----------

    pub(super) fn camera(&mut self, ui: &mut egui::Ui, cl: &Clip) {
        ui.label(bold(self.t(S::CameraLock)));
        note(ui, self.t(S::CameraLockNote));
        ui.horizontal_wrapped(|ui| {
            if ui.button(self.tf1(S::FaceLock, ic::SMILEY)).clicked() {
                self.lock_face(cl, true);
            }
            if ui.button(self.tf1(S::BodyLock, ic::PERSON)).clicked() {
                self.lock_body(cl);
            }
            if ui.button(self.tf1(S::HandOrObject, ic::HAND)).on_hover_text(self.t(S::TrackObjectHover)).clicked() {
                self.into_clip(cl);
                self.player.pause();
                self.pick = Pick::Track(cl.id, Goal::Lock(self.playhead));
            }
        });
        let center = self.t(S::MoveToCenter);
        ui.checkbox(&mut self.rias.center, center);
        let keep = self.t(S::KeepSizeSame);
        ui.checkbox(&mut self.rias.keep_size, keep);
    }
    pub(super) fn into_clip(&mut self, cl: &Clip) {
        if self.playhead < cl.start || self.playhead >= cl.end() {
            self.seek(cl.start);
        }
    }
    /// Jejak wajah di klip ini, untuk kunci kamera atau untuk ditempeli teks.
    pub(super) fn lock_face(&mut self, cl: &Clip, lock: bool) {
        self.into_clip(cl);
        let Some(m) = cl.media_id().and_then(|m| self.p.media(m)).cloned() else { return };
        let (clip, at, who, range) = (cl.id, cl.source_time(self.playhead), self.rias.face, (cl.src_in, cl.src_out));
        let goal = if lock { Goal::Lock(self.playhead) } else { Goal::Follow };
        self.background(
            format!("Melacak wajah di {}", m.name),
            move |l, j| {
                let a = l.asset(&m);
                crate::wajah::start(l, &a);
                while a.faces.read().unwrap().is_none() {
                    if j.cancelled() || !l.is_running(&a, "faces") && a.faces.read().unwrap().is_none() {
                        anyhow::bail!("Wajah di klip ini tidak bisa dicari");
                    }
                    std::thread::sleep(std::time::Duration::from_millis(60));
                }
                let f = a.faces.read().unwrap().clone().unwrap();
                face_path(&f, at, who, range)
            },
            move |r| super::Msg::Tracked(clip, goal, r),
        );
    }
    fn lock_body(&mut self, cl: &Clip) {
        self.into_clip(cl);
        let Some(m) = cl.media_id().and_then(|m| self.p.media(m)).cloned() else { return };
        let (clip, range, goal) = (cl.id, (cl.src_in, cl.src_out), Goal::Lock(self.playhead));
        self.background(
            format!("Melacak tubuh di {}", m.name),
            move |l, j| {
                let a = l.asset(&m);
                let v = crate::matte::subject(l, &a, range, &j.cancel, &|p| j.set(p))?;
                Ok(v.into_iter().map(|(t, x, y)| TrackSample { t, x, y, scale: 1.0 }).collect())
            },
            move |r| super::Msg::Tracked(clip, goal, r),
        );
    }
    /// Hasil pelacakan dipakai sesuai tujuannya.
    pub(super) fn tracked(&mut self, clip: u64, goal: Goal, r: Result<Vec<TrackSample>, String>) {
        let samples = match r {
            Ok(v) => v,
            Err(e) => return self.fail(e),
        };
        let p = self.p.clone();
        let Some(cl) = p.clip(clip) else { return };
        match goal {
            Goal::Follow => {
                let n = cl.trackers.len() + 1;
                if self.run(Command::AddTracker { clip, name: format!("Objek {n}"), samples }).is_some() {
                    self.say("Pelacakan selesai. Pilih teks atau klip lain, lalu atur \"Ikuti objek\".");
                }
            }
            Goal::Paint => {
                let Some(mut paint) = cl.figure.paint.clone() else { return };
                paint.track = samples;
                self.put_figure(clip, Figure { paint: Some(paint), ..cl.figure.clone() }, "potong-ikut");
                self.seal();
                self.say(self.t(S::CutFollowsNow));
            }
            Goal::Lock(at) => {
                let tr = Tracker { id: 0, name: String::new(), samples };
                let Some([x, y, s]) = crate::scene::lock_on(&p, cl, &tr, at, self.rias.center, self.rias.keep_size) else {
                    return self.fail(self.t(S::ObjectNotVisibleLong));
                };
                let keys = |prop, keys| Command::SetKeys { clip, prop, keys, ease: Ease::Linear };
                let mut commands = vec![keys(Prop::X, x), keys(Prop::Y, y)];
                if self.rias.keep_size {
                    commands.push(keys(Prop::Scale, s));
                }
                if self.run(Command::Batch { label: self.t(S::CameraLock).into(), commands, atomic: true }).is_some() {
                    self.say(self.t(S::CameraLocked));
                }
            }
        }
    }

    /// Nomor wajah di pratinjau selama halaman Retouch terbuka. Mengembalikan kotaknya.
    pub(super) fn face_boxes(&self, cl: &Clip, rect: Rect, paint: &Painter, accent: Color32) -> Vec<(u32, Rect)> {
        let p = &self.p;
        let Some(m) = cl.media_id().and_then(|m| p.media(m)) else { return vec![] };
        let a = self.lib.asset(m);
        let Some(f) = a.faces.read().unwrap().clone() else { return vec![] };
        let at = self.playhead;
        let mut out = vec![];
        for w in f.at(cl.source_time(at)) {
            let [x0, y0, x1, y1] = w.bounds();
            let q: Vec<Pos2> = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].iter().filter_map(|(u, v)| source_to_canvas(p, cl, at, *u, *v)).map(|(x, y)| pos2(rect.left() + (x + 0.5) * rect.width(), rect.top() + (y + 0.5) * rect.height())).collect();
            let b = Rect::from_points(&q);
            let on = self.rias.face == 0 || self.rias.face == w.id;
            let col = if on { accent } else { Color32::from_white_alpha(150) };
            paint.rect_stroke(b, 6, Stroke::new(if on { 1.8 } else { 1.0 }, col), StrokeKind::Outside);
            let t = Rect::from_min_size(b.left_top() - vec2(0.0, 18.0), vec2(18.0, 16.0));
            paint.rect_filled(t, 4, col);
            paint.text(t.center(), Align2::CENTER_CENTER, w.id.to_string(), FontId::proportional(11.5), Color32::BLACK);
            out.push((w.id, b));
        }
        out
    }
}

/// Jejak satu wajah: nomor `who`, atau yang paling besar pada waktu `at`.
fn face_path(f: &crate::wajah::Faces, at: Ticks, who: u32, range: (Ticks, Ticks)) -> anyhow::Result<Vec<TrackSample>> {
    let tall = |w: &crate::wajah::Face| w.bounds()[3] - w.bounds()[1];
    let now = f.at(at);
    let first = now.iter().find(|w| w.id == who).or_else(|| now.iter().max_by(|a, b| tall(a).total_cmp(&tall(b)))).ok_or_else(|| anyhow::anyhow!("Tidak ada wajah di gambar ini. Geser garis putar ke bagian yang wajahnya terlihat."))?;
    let (id, size) = (first.id, tall(first).max(1e-3));
    let mut v = vec![];
    let step = TPS / 15;
    let mut t = range.0;
    while t <= range.1 {
        if let Some(w) = f.at(t).iter().find(|w| w.id == id) {
            let n = w.pts.len() as f32;
            let (x, y) = w.pts.iter().fold((0.0, 0.0), |s, p| (s.0 + p[0] / n, s.1 + p[1] / n));
            v.push(TrackSample { t, x, y, scale: tall(w) / size });
        }
        t += step;
    }
    // Rata-rata pendek supaya kameranya tidak bergetar.
    let s = |i: usize, g: fn(&TrackSample) -> f32| {
        let r = i.saturating_sub(2)..(i + 3).min(v.len());
        let n = r.len() as f32;
        v[r].iter().map(g).sum::<f32>() / n
    };
    let out: Vec<_> = (0..v.len()).map(|i| TrackSample { t: v[i].t, x: s(i, |q| q.x), y: s(i, |q| q.y), scale: s(i, |q| q.scale) }).collect();
    anyhow::ensure!(out.len() > 1, "Wajahnya hanya terlihat sekejap, jadi tidak bisa dilacak");
    Ok(out)
}

/// Dari kanvas ke dalam kotak klip (0..1), untuk letak cahaya.
fn to_clip(p: &Project, c: &Clip, t: Ticks, (x, y): (f32, f32)) -> Option<(f32, f32)> {
    let (u, v) = canvas_to_source(p, c, t, x, y)?;
    let k = c.crop;
    let (mut u, mut v) = ((u - k.left) / (1.0 - k.left - k.right).max(0.01), (v - k.top) / (1.0 - k.top - k.bottom).max(0.01));
    if c.transform.flip_h {
        u = 1.0 - u;
    }
    if c.transform.flip_v {
        v = 1.0 - v;
    }
    Some((u, v))
}
fn from_clip(c: &Clip, u: f32, v: f32) -> Option<(f32, f32)> {
    let k = c.crop;
    let u = if c.transform.flip_h { 1.0 - u } else { u };
    let v = if c.transform.flip_v { 1.0 - v } else { v };
    Some((k.left + u * (1.0 - k.left - k.right), k.top + v * (1.0 - k.top - k.bottom)))
}
