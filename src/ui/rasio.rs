//! Pilihan rasio aspek: "Asli" mengikuti klip pertama, lalu ukuran-ukuran umum, dan ukuran sendiri.
use super::App;
use super::lang::S;
use super::theme::pal;
use crate::commands::Command;
use crate::model::*;
use eframe::egui::{self, Align2, FontId, Rect, Sense, Stroke, StrokeKind, vec2};

/// Kotak kecil sebentuk rasionya, dengan nama di samping atau di bawahnya.
fn tile(ui: &mut egui::Ui, aspect: f32, label: &str, name: &str, on: bool, wide: bool) -> bool {
    let c = pal(ui.ctx());
    let size = if wide { vec2(ui.available_width().max(168.0), 28.0) } else { vec2(62.0, 64.0) };
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
    let hot = on || resp.hovered() || resp.has_focus();
    if hot {
        ui.painter().rect_filled(r.shrink(1.0), 6, c.raised);
    }
    let col = if on { c.accent } else { c.text };
    let m = if wide { 17.0 } else { 27.0 };
    let b = if aspect >= 1.0 { vec2(m, (m / aspect).max(5.0)) } else { vec2((m * aspect).max(5.0), m) };
    let at = if wide { r.left_center() + vec2(18.0, 0.0) } else { r.center_top() + vec2(0.0, 22.0) };
    ui.painter().rect_stroke(Rect::from_center_size(at, b), 2, Stroke::new(1.6, col), StrokeKind::Inside);
    if wide {
        ui.painter().text(r.left_center() + vec2(38.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(13.0), col);
    } else {
        ui.painter().text(r.center_bottom() - vec2(0.0, 12.0), Align2::CENTER_CENTER, label, FontId::proportional(11.5), col);
    }
    resp.clicked()
}

impl App {
    /// `None` = ikuti ukuran klip pertama.
    pub(crate) fn set_ratio(&mut self, r: Option<Ratio>) {
        if r.is_none() != self.p.follow || r.is_some_and(|r| r != self.p.ratio) {
            self.run(Command::SetCanvas { ratio: r, follow: r.is_none().then_some(true), fps: None, background: None, background_blur: None });
        }
    }
    pub(crate) fn ratio_name(&self) -> String {
        if self.p.follow { "Asli".into() } else { self.p.ratio.label() }
    }
    fn own_aspect(&self) -> f32 {
        self.p.main_size().map_or(16.0 / 9.0, |(w, h)| w as f32 / h.max(1) as f32).clamp(0.25, 4.0)
    }
    /// Daftar rasio. `wide` = daftar ke bawah (komputer), selain itu berderet ke samping (HP).
    pub(crate) fn ratio_list(&mut self, ui: &mut egui::Ui, wide: bool) -> bool {
        let mut hit = false;
        if tile(ui, self.own_aspect(), self.t(S::Original), self.t(S::RatioOriginal), self.p.follow, wide) {
            self.set_ratio(None);
            hit = true;
        }
        for r in Ratio::ALL {
            let l = r.label();
            let name = self.tf1(S::RatioWithName, &l);
            if tile(ui, r.aspect() as f32, &l, &name, !self.p.follow && self.p.ratio == r, wide) {
                self.set_ratio(Some(r));
                hit = true;
            }
        }
        hit
    }
    /// Ukuran sendiri, misalnya 1080 x 1350.
    pub(crate) fn ratio_custom(&mut self, ui: &mut egui::Ui) {
        let id = egui::Id::unique("rasio-khusus");
        let (mut w, mut h) = ui.data(|d| d.get_temp::<(u32, u32)>(id)).unwrap_or_else(|| self.p.ratio.size(1080));
        ui.horizontal(|ui| {
            ui.label(self.t(S::Custom));
            let a = ui.add(egui::DragValue::new(&mut w).range(64..=8192).speed(4.0));
            a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, self.t(S::CanvasWidth)));
            ui.label("x");
            let b = ui.add(egui::DragValue::new(&mut h).range(64..=8192).speed(4.0));
            b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, self.t(S::CanvasHeight)));
            if ui.button(self.t(S::Use)).clicked() {
                self.set_ratio(Some(Ratio::of(w, h)));
            }
        });
        ui.data_mut(|d| d.insert_temp(id, (w, h)));
    }
}
