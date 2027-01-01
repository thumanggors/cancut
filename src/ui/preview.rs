//! Pratinjau real-time dari proxy, dengan geser/ubah ukuran langsung di kanvas.
use super::theme::pal;
use super::{App, Goal, Msg, Pick, timecode};
use crate::commands::ClipPatch;
use crate::compositor::{Compositor, Group, Item, Tex, layer_size};
use crate::media::Library;
use crate::model::*;
use crate::scene::{Layer, Source, canvas_to_source, evaluate};
use crate::text::TextRenderer;
use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use eframe::{egui_wgpu, wgpu};
use egui_phosphor::regular as ic;
use std::collections::HashMap;
use std::sync::Arc;

pub struct Preview {
    rs: egui_wgpu::RenderState,
    comp: Compositor,
    text: TextRenderer,
    looks: crate::look::Looks,
    rupa: crate::rupa::Rupa,
    target: Option<(wgpu::Texture, wgpu::TextureView, egui::TextureId)>,
    /// Kotak tiap lapisan pada gambar terakhir (piksel kanvas): klip, pusat, ukuran, rotasi.
    boxes: Vec<(u64, Pos2, Vec2, f32)>,
    drag: Option<Drag>,
    cards: HashMap<String, Picture>,
    pub(crate) beat: Beat,
    /// Isi gambar pratinjau terakhir yang sudah lengkap, beserta generasi pustaka media.
    last: Option<(Arc<Project>, Ticks, u32, u32, u64)>,
    pub skop: super::skop::Skop,
}
/// Ketukan animasi kartu: semua kartu yang terlihat digambar ulang sekali tiap ketukan.
#[derive(Default)]
pub(crate) struct Beat {
    pub n: u64,
    /// Waktu animasi pada ketukan ini (detik).
    pub at: f64,
    /// Lama menggambar pada ketukan ini, dan pada gambar layar ini (detik).
    cost: f64,
    pub spent: f64,
    pass: u64,
    /// Masih ada kartu yang belum kebagian jatah.
    pub left: bool,
}
/// Gambar satu kartu di panel kiri.
struct Picture {
    tex: wgpu::Texture,
    _view: wgpu::TextureView,
    id: egui::TextureId,
    shown: Shown,
}
#[derive(Clone, Copy)]
pub(crate) struct Shown {
    pub beat: u64,
    /// Sedang menampilkan gambar diamnya, bukan potongan animasi.
    pub still: bool,
    /// Digambar tanpa efeknya karena pustaka efek belum siap.
    pub pending: bool,
}
#[derive(Clone, Copy)]
enum Drag {
    Move { clip: u64, x: f32, y: f32, from: Pos2 },
    Scale { clip: u64, scale: f32, dist: f32, center: Pos2 },
    Box { from: Pos2 },
}

impl Preview {
    pub fn new(rs: &egui_wgpu::RenderState) -> Preview {
        // Shader wgpu dan egui sudah jadi; berikutnya shader CanCut sendiri.
        crate::susun::selesai_awal();
        let comp = Compositor::new(rs.device.clone(), rs.queue.clone());
        super::pohon::trees();
        Preview { comp, rs: rs.clone(), text: TextRenderer::new(), looks: Default::default(), rupa: Default::default(), target: None, boxes: vec![], drag: None, cards: HashMap::new(), beat: Default::default(), last: None, skop: Default::default() }
    }
    pub(crate) fn ready(&self) -> bool {
        self.comp.ready() && super::pohon::trees().is_some()
    }
    /// Gambar terakhir belum memuat efeknya karena pustaka efek masih disiapkan.
    pub(crate) fn preparing(&self) -> bool {
        self.comp.pending
    }
    /// Fitur di gambar terakhir yang dilewati karena sedang dimatikan.
    pub(crate) fn dimatikan(&self) -> Option<String> {
        (!self.comp.off.kosong()).then(|| self.comp.off.fitur())
    }
    /// Contoh di panel kiri hanya memakai shader yang sudah ada, supaya melihat-lihat efek tidak memicu crash driver.
    pub(crate) fn hemat(&self) -> bool {
        self.comp.rawan()
    }
    pub fn families(&mut self) -> Vec<String> {
        self.text.families()
    }
    pub(crate) fn picture(&self, key: &str) -> Option<(egui::TextureId, Shown)> {
        self.cards.get(key).map(|c| (c.id, c.shown))
    }
    /// Majukan ketukan bila waktunya tiba dan semua kartu sudah kebagian. Mengembalikan sisa waktunya (detik).
    pub(crate) fn turn(&mut self, now: f64, pass: u64, tick: f64) -> f64 {
        let b = &mut self.beat;
        // Paling banyak sepertiga waktu dipakai untuk kartu.
        let step = tick.max(b.cost * 3.0).min(1.0);
        if b.pass != pass || b.n == 0 {
            (b.pass, b.spent) = (pass, 0.0);
            if !std::mem::take(&mut b.left) && (b.n == 0 || now - b.at >= step) {
                (b.n, b.at, b.cost) = (b.n + 1, now, 0.0);
                self.comp.tick();
                return tick;
            }
        }
        (b.at + step - now).max(0.004)
    }
    /// Sediakan tekstur seukuran `s` untuk gambar kecil `key`.
    fn siapkan(&mut self, key: &str, s: (u32, u32)) {
        if self.cards.get(key).is_some_and(|c| (c.tex.width(), c.tex.height()) == s) {
            return;
        }
        let tex = self.comp.target(s.0, s.1);
        let view = tex.create_view(&Default::default());
        let mut r = self.rs.renderer.write();
        let id = match self.cards.get(key) {
            Some(c) => {
                r.update_egui_texture_from_wgpu_texture(&self.rs.device, &view, wgpu::FilterMode::Linear, c.id);
                c.id
            }
            None => r.register_native_texture(&self.rs.device, &view, wgpu::FilterMode::Linear),
        };
        self.cards.insert(key.into(), Picture { tex, _view: view, id, shown: Shown { beat: 0, still: true, pending: true } });
    }
    /// Gambar kecil sebuah proyek mini memakai media sungguhan, lewat mesin yang sama dengan pratinjau dan ekspor.
    /// Benar = gambarnya belum lengkap.
    pub(crate) fn mini(&mut self, key: &str, p: &Project, at: Ticks, lib: &Arc<Library>, s: (u32, u32)) -> (egui::TextureId, bool) {
        self.siapkan(key, s);
        let mut waiting = false;
        let items: Vec<Item> = evaluate(p, at, Some(lib)).into_iter().filter_map(|l| self.item(l, lib, s.0, s.1, false, &mut waiting)).collect();
        let c = &self.cards[key];
        self.comp.render_small(&items, p.background, &c.tex);
        (c.id, waiting || self.comp.pending)
    }
    /// Gambar proyek mini sebuah kartu.
    pub(crate) fn card(&mut self, key: &str, p: &Project, at: Ticks, [day, cut, dusk]: [&Arc<crate::media::Frame>; 3], still: bool) -> egui::TextureId {
        let started = std::time::Instant::now();
        const S: (u32, u32) = (240, 136);
        self.siapkan(key, S);
        let mut items = vec![];
        for l in evaluate(p, at, None) {
            let tex = match &l.source {
                Source::Text(s) => Tex::Rgba(self.text.render(s, S.0, S.1, l.scale, l.reveal, l.progress)),
                Source::Adjust => Tex::Backdrop,
                Source::Group(_) => continue,
                Source::Media { media, .. } => Tex::Rgba(if media.id == super::cards::B { dusk } else { day }.clone()),
            };
            let lut = self.looks.get(&l).ok().flatten();
            let matte = l.needs_matte().then(|| cut.clone());
            items.push(Item { layer: l, tex, matte, lut, maps: None });
        }
        let c = self.cards.get_mut(key).unwrap();
        (self.comp.hemat, self.comp.kartu) = (self.comp.rawan(), true);
        self.comp.render_small(&items, p.background, &c.tex);
        (self.comp.hemat, self.comp.kartu) = (false, false);
        c.shown = Shown { beat: self.beat.n, still, pending: self.comp.pending };
        let t = started.elapsed().as_secs_f64();
        self.beat.cost += t;
        self.beat.spent += t;
        c.id
    }
    /// Gambar satu waktu ke tekstur layar. Mengembalikan (tekstur, apakah masih menunggu frame).
    fn draw(&mut self, p: &Project, at: Ticks, lib: &Arc<Library>, w: u32, h: u32, playing: bool) -> (egui::TextureId, bool) {
        if self.target.as_ref().is_none_or(|t| (t.0.width(), t.0.height()) != (w, h)) {
            let t = self.comp.target(w, h);
            let v = t.create_view(&Default::default());
            let mut r = self.rs.renderer.write();
            let id = match self.target.take() {
                Some((_, _, id)) => {
                    r.update_egui_texture_from_wgpu_texture(&self.rs.device, &v, wgpu::FilterMode::Linear, id);
                    id
                }
                None => r.register_native_texture(&self.rs.device, &v, wgpu::FilterMode::Linear),
            };
            self.target = Some((t, v, id));
        }
        let mut waiting = false;
        let mut items = vec![];
        self.boxes.clear();
        for l in evaluate(p, at, Some(lib)) {
            let Some(it) = self.item(l, lib, w, h, playing, &mut waiting) else { continue };
            // Kotak klip yang diburamkan geraknya mengikuti gambar di tengah-tengahnya.
            let one = match &it.tex {
                Tex::Group(g) if g.passes.len() > 1 => g.passes[g.passes.len() / 2].first(),
                _ => Some(&it),
            };
            if let Some(b) = one
                && it.layer.ghost == 0.0
                && !matches!(it.layer.source, Source::Adjust)
            {
                let l = &b.layer;
                let s = layer_size(l, b.tex.size(), w, h);
                self.boxes.push((l.clip, pos2((0.5 + l.x) * w as f32, (0.5 + l.y) * h as f32), vec2(s.0, s.1), l.rotation.to_radians()));
            }
            items.push(it);
        }
        let t = self.target.as_ref().unwrap();
        self.comp.off = crate::susun::Perlu::DASAR;
        self.comp.render(&items, p.background, &t.0);
        (t.2, waiting || self.comp.pending)
    }
    fn item(&mut self, l: Layer, lib: &Arc<Library>, w: u32, h: u32, playing: bool, waiting: &mut bool) -> Option<Item> {
        let (mut matte, mut maps) = (None, None);
        let tex = match &l.source {
            Source::Text(s) => Tex::Rgba(self.text.render(s, w, h, l.scale, l.reveal, l.progress)),
            Source::Adjust => Tex::Backdrop,
            Source::Group(v) => {
                let passes = v.iter().map(|v| v.iter().filter_map(|l| self.item(l.clone(), lib, w, h, playing, waiting)).collect()).collect();
                Tex::Group(Arc::new(Group { passes, w, h }))
            }
            Source::Media { media, time } => {
                let a = lib.asset(media);
                let tex = if let Some(r) = &a.proxy {
                    let i = r.index(*time);
                    let (f, exact) = lib.frame(r, i);
                    if playing {
                        lib.prefetch(r, i + 1..i + 14);
                    }
                    *waiting |= !exact;
                    matte = l.needs_matte().then(|| a.matte.read().unwrap().clone()).flatten().and_then(|m| {
                        if playing {
                            lib.prefetch(&m, i + 1..i + 8);
                        }
                        let (mf, exact) = lib.frame(&m, m.index(*time));
                        *waiting |= !exact;
                        mf
                    });
                    f
                } else {
                    matte = l.needs_matte().then(|| a.matte.read().unwrap().clone()).flatten().and_then(|m| {
                        let (mf, exact) = lib.frame(&m, 0);
                        *waiting |= !exact;
                        mf
                    });
                    a.image.read().unwrap().clone()
                };
                let Some(tex) = tex else {
                    *waiting = true;
                    return None;
                };
                let faces = a.faces.read().unwrap().clone();
                maps = self.rupa.get(l.clip, &l.figure, media, *time, faces.as_ref(), matte.as_deref());
                Tex::Rgba(tex)
            }
        };
        let lut = self.looks.get(&l).ok().flatten();
        Some(Item { layer: l, tex, matte, lut, maps })
    }
}

impl App {
    pub(crate) fn preview_panel(&mut self, ui: &mut egui::Ui) {
        super::kursor::catat(ui.ctx(), "pemutar", ui.max_rect());
        let c = pal(ui.ctx());
        let fill = if self.full { c.stage } else if self.small { c.bg } else { c.panel };
        let warna = self.layar_warna();
        if !self.full && !self.small && !warna {
            egui::Panel::top("judul-pemutar").exact_size(34.0).show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 4))).show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(super::theme::bold("Pemutar").size(13.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let menu = ui.menu_button(ic::LIST, |ui| {
                            if ui.button("Simpan gambar ini…").clicked() {
                                self.save_still();
                                ui.close();
                            }
                            if ui.button("Layar penuh").clicked() {
                                self.set_full(ui.ctx(), true);
                                ui.close();
                            }
                        });
                        menu.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Menu pemutar"));
                        // Di jendela sempit meternya mengecil, supaya tombol di sebelahnya tidak menimpa judul.
                        let lebar = (ui.available_width() - 54.0 - 4.0 * ui.spacing().item_spacing.x).clamp(16.0, 56.0);
                        let (r, meter) = ui.allocate_exact_size(vec2(lebar, 11.0), Sense::hover());
                        meter.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Meter suara"));
                        for (i, v) in self.player.level().into_iter().enumerate() {
                            let y = r.top() + i as f32 * 6.0;
                            let k = ((20.0 * v.max(1e-4).log10() + 48.0) / 48.0).clamp(0.0, 1.0);
                            ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), y), vec2(lebar, 4.0)), 2, c.raised);
                            ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), y), vec2(lebar * k, 4.0)), 2, if k > 0.97 { c.danger } else { c.ok });
                        }
                        if !self.player.has_device() {
                            ui.label(RichText::new(ic::SPEAKER_SLASH).color(c.danger)).on_hover_text(format!("Suara tidak bisa diputar: {}", self.player.galat().unwrap_or("dimatikan")));
                        }
                        self.tombol_lanjutan(ui, ui.available_width() < 170.0);
                    });
                });
            });
        }
        if !warna || self.full {
        egui::Panel::bottom("kontrol").exact_size(44.0).show_separator_line(false).frame(egui::Frame::new().fill(fill).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 6))).show(ui, |ui| {
            if self.small && !self.full {
                return self.phone_controls(ui);
            }
            let bar = ui.max_rect();
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if self.small {
                    ui.label(RichText::new(super::clock(self.playhead)).monospace().size(12.5).color(c.accent));
                    ui.label(RichText::new(format!("/ {}", super::clock(self.tayang.duration()))).monospace().size(12.5).color(c.dim));
                } else {
                    ui.label(RichText::new(timecode(self.playhead, self.p.fps)).monospace().size(11.5).color(c.accent));
                    ui.label(RichText::new(format!("| {}", timecode(self.tayang.duration(), self.p.fps))).monospace().size(11.5).color(c.dim));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if super::theme::icon_btn(ui, true, if self.full { ic::CORNERS_IN } else { ic::CORNERS_OUT }, if self.full { "Keluar dari layar penuh" } else { "Layar penuh" }, "") {
                        self.set_full(ui.ctx(), !self.full);
                    }
                    let m = ui.menu_button(RichText::new(self.ratio_name()).size(12.0), |ui| {
                        if self.ratio_list(ui, true) {
                            ui.close();
                        }
                        ui.separator();
                        self.ratio_custom(ui);
                    });
                    m.response.on_hover_text("Rasio aspek");
                });
            });
            let play = self.player.playing();
            let b = egui::Button::new(RichText::new(if play { egui_phosphor::regular::PAUSE } else { ic::PLAY }).size(20.0)).fill(Color32::TRANSPARENT);
            if ui.place(Rect::from_center_size(bar.center(), vec2(48.0, 34.0)), b).on_hover_text(if play { "Jeda (Spasi)" } else { "Putar (Spasi)" }).clicked() {
                self.toggle_play();
            }
        });
        }
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0, if self.small && !self.full { c.bg } else { c.stage });
        let area = ui.available_rect_before_wrap().shrink(if self.full { 0.0 } else if self.small { 4.0 } else if warna { 0.0 } else { 10.0 });
        let a = self.p.ratio.aspect() as f32;
        let size = if area.width() / area.height() > a { vec2(area.height() * a, area.height()) } else { vec2(area.width(), area.width() / a) };
        if size.x < 20.0 || size.y < 20.0 {
            return;
        }
        let (geser, size) = if warna && !self.full { self.perbesaran(ui, area, size) } else { (Vec2::ZERO, size) };
        let rect = Rect::from_center_size(area.center() + geser, size);
        let r = ui.interact(rect, ui.scope_id().with("kanvas"), Sense::click_and_drag());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Pratinjau"));
        // Resolusi pratinjau mengikuti layar, dibatasi agar tetap ringan.
        let k = (ui.ctx().pixels_per_point() * size.y.min(size.x)).clamp(120.0, 720.0) / size.y.min(size.x);
        let e = |v: f32| ((v * k / 2.0).round() as u32 * 2).max(2);
        let (w, h) = (e(size.x), e(size.y));
        let (p, at, playing) = (self.tayang_warna(), self.playhead, self.player.playing());
        // Di ujung timeline tampilkan frame terakhir, bukan layar kosong.
        let at = if at >= p.duration() && at > 0 { p.duration() - 1 } else { at };
        let Some(pv) = &mut self.preview else {
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Pratinjau butuh GPU", egui::FontId::proportional(14.0), c.dim);
            return;
        };
        // Selama proyek, posisi, ukuran, dan generasi media tidak berubah, pakai hasil GPU terakhir tanpa menggambar ulang.
        let lib_gen = self.lib.generation.load(std::sync::atomic::Ordering::Acquire);
        let same = pv.last.as_ref().is_some_and(|l| !playing && Arc::ptr_eq(&l.0, &p) && (l.1, l.2, l.3, l.4) == (at, w, h, lib_gen));
        let (tex, waiting) = match (same, &pv.target) {
            (true, Some(target)) => (target.2, false),
            _ => {
                let r = pv.draw(&p, at, &self.lib, w, h, playing);
                pv.last = (!r.1).then(|| (p.clone(), at, w, h, lib_gen));
                r
            }
        };
        if let Some(t) = &pv.target {
            pv.skop.langkah(ui.ctx(), &pv.rs.device, &pv.rs.queue, &t.0, &p, at, !waiting);
        }
        let paint = ui.painter().with_clip_rect(ui.max_rect());
        paint.image(tex, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        paint.rect_stroke(rect, 0, Stroke::new(1.0, c.line), StrokeKind::Outside);
        if p.clips().next().is_none() {
            let (icon, t1, t2) = if p.media.is_empty() { (ic::FILM_STRIP, "Impor video, foto, atau musik", if self.small { "Tekan + di timeline" } else { "Tarik file ke jendela ini atau tekan Ctrl+I" }) } else { if self.small { (ic::PLUS, "Tambahkan media", "Tekan tombol + di timeline") } else { (ic::ARROW_DOWN, "Tarik media ke timeline", "atau tekan tombol + pada media") } };
            let white = Color32::from_gray(225);
            paint.text(rect.center() - vec2(0.0, 34.0), egui::Align2::CENTER_CENTER, icon, egui::FontId::proportional(32.0), white);
            paint.text(rect.center() + vec2(0.0, 6.0), egui::Align2::CENTER_CENTER, t1, egui::FontId::proportional(16.0), white);
            paint.text(rect.center() + vec2(0.0, 28.0), egui::Align2::CENTER_CENTER, t2, egui::FontId::proportional(13.0), Color32::from_gray(160));
        }
        self.prompter_view(ui, rect, &paint);
        let preparing = self.preview.as_ref().is_some_and(|p| p.preparing());
        if waiting && preparing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        if waiting && (preparing || !playing) {
            paint.text(rect.right_top() + vec2(-8.0, 8.0), egui::Align2::RIGHT_TOP, if preparing { "Menyiapkan efek…" } else { "Menyiapkan gambar…" }, egui::FontId::proportional(12.0), Color32::from_gray(210));
        }
        if let Some(f) = self.preview.as_ref().and_then(|p| p.dimatikan()) {
            let t = paint.layout(format!("Dimatikan di perangkat ini: {f}"), egui::FontId::proportional(12.0), Color32::from_rgb(255, 200, 90), (rect.width() - 16.0).max(80.0));
            paint.galley(rect.left_bottom() + vec2(8.0, -8.0 - t.size().y), t, Color32::WHITE);
        }
        if warna {
            self.geser_warna(&r);
            return;
        }
        // Klip outro bukan bagian proyek, jadi tidak bisa dipilih atau digeser.
        let boxes: Vec<_> = self.preview.as_ref().unwrap().boxes.iter().filter(|b| self.p.clip(b.0).is_some()).copied().collect();
        let scale = rect.width() / w as f32;
        let to_screen = |q: Pos2| rect.min + q.to_vec2() * scale;
        let rot = |v: Vec2, a: f32| vec2(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos());
        let hit = |q: Pos2| {
            boxes.iter().rev().find(|(_, ctr, s, a)| {
                let d = rot(q - to_screen(*ctr), -a) / scale;
                d.x.abs() <= s.x / 2.0 && d.y.abs() <= s.y / 2.0
            })
        };
        let norm = |q: Pos2| ((q.x - rect.left()) / rect.width() - 0.5, (q.y - rect.top()) / rect.height() - 0.5);

        // Mode pelacakan: tarik kotak di sekitar objek.
        if let Pick::Track(clip, goal) = self.pick {
            r.clone().on_hover_cursor(CursorIcon::Crosshair);
            paint.text(rect.center_top() + vec2(0.0, 10.0), egui::Align2::CENTER_TOP, if self.small { "Tarik kotak di sekitar objek" } else { "Tarik kotak di sekitar objek (Esc untuk batal)" }, egui::FontId::proportional(14.0), Color32::WHITE);
            let pv = self.preview.as_mut().unwrap();
            if r.drag_started() {
                pv.drag = ui.input(|i| i.pointer.press_origin()).map(|from| Drag::Box { from });
            }
            if let (Some(Drag::Box { from }), Some(to)) = (pv.drag, r.interact_pointer_pos()) {
                let b = Rect::from_two_pos(from, to).intersect(rect);
                paint.rect_stroke(b, 2, Stroke::new(2.0, c.accent), StrokeKind::Middle);
                if r.drag_stopped() {
                    pv.drag = None;
                    self.pick = Pick::None;
                    self.start_tracking(clip, norm(b.min), norm(b.max), goal);
                }
            }
            return;
        }
        if let Pick::Color(clip) = self.pick {
            r.clone().on_hover_cursor(CursorIcon::Crosshair);
            paint.text(rect.center_top() + vec2(0.0, 10.0), egui::Align2::CENTER_TOP, if self.small { "Ketuk warna latar yang ingin dihapus" } else { "Klik warna latar yang ingin dihapus (Esc untuk batal)" }, egui::FontId::proportional(14.0), Color32::WHITE);
            if r.clicked()
                && let Some(q) = r.interact_pointer_pos()
            {
                self.pick = Pick::None;
                let (x, y) = norm(q);
                self.pick_color(clip, x, y);
            }
            return;
        }

        if self.brush_canvas(ui, &r, rect, &paint) {
            return;
        }

        let sel = self.selection.first().copied();
        // Wajah yang ditemukan bisa diklik untuk diatur sendiri-sendiri.
        if !playing
            && self.side == super::Side::Picture
            && self.page.get(&self.side) == Some(&3)
            && (!self.small || self.sheet == Some(super::Sheet::Clip))
            && let Some(cl) = sel.and_then(|id| p.clip(id)).filter(|c| c.media_id().is_some())
        {
            let v = self.face_boxes(cl, rect, &paint, c.accent);
            if v.len() > 1
                && r.clicked()
                && let Some(w) = r.interact_pointer_pos().and_then(|q| v.iter().find(|w| w.1.contains(q)))
            {
                self.rias.face = if self.rias.face == w.0 { 0 } else { w.0 };
                return;
            }
        }
        let mut corner_hit = None;
        if let Some((id, ctr, s, a)) = boxes.iter().rev().find(|b| Some(b.0) == sel)
            && !playing
        {
            let q: Vec<Pos2> = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].iter().map(|(x, y)| to_screen(*ctr + rot(vec2(s.x * x, s.y * y), *a))).collect();
            for i in 0..4 {
                paint.line_segment([q[i], q[(i + 1) % 4]], Stroke::new(1.5, c.accent));
            }
            for q in &q {
                paint.circle(*q, if self.small { 7.0 } else { 5.0 }, Color32::WHITE, Stroke::new(1.5, c.accent));
                if ui.input(|i| i.pointer.interact_pos()).is_some_and(|m| m.distance(*q) < if self.small { 26.0 } else { 11.0 }) {
                    corner_hit = Some((*id, to_screen(*ctr)));
                }
            }
        }
        if corner_hit.is_some() {
            r.clone().on_hover_cursor(CursorIcon::ResizeNwSe);
        }
        if r.clicked()
            && corner_hit.is_none()
            && let Some(q) = r.interact_pointer_pos()
        {
            self.selection = hit(q).map(|b| b.0).into_iter().collect();
        }
        if r.drag_started()
            && let Some(q) = ui.input(|i| i.pointer.press_origin())
        {
            let start = if let Some((id, ctr)) = corner_hit {
                Some(Drag::Scale { clip: id, scale: p.clip(id).map_or(1.0, |c| c.value(Prop::Scale, at)), dist: q.distance(ctr).max(4.0), center: ctr })
            } else {
                // Klip terpilih diutamakan walau tertutup klip lain.
                let id = boxes.iter().find(|b| Some(b.0) == sel).filter(|b| (q - to_screen(b.1)).length() < b.2.length() * scale / 2.0).or_else(|| hit(q)).map(|b| b.0);
                id.and_then(|id| p.clip(id)).map(|cl| Drag::Move { clip: cl.id, x: cl.value(Prop::X, at), y: cl.value(Prop::Y, at), from: q })
            };
            if let Some(Drag::Move { clip, .. }) = start {
                self.selection = vec![clip];
            }
            self.preview.as_mut().unwrap().drag = start;
        }
        let drag = self.preview.as_ref().unwrap().drag;
        if let (Some(d), Some(q)) = (drag, r.interact_pointer_pos())
            && r.dragged()
        {
            match d {
                Drag::Move { clip, x, y, from } => {
                    let (mut nx, mut ny) = (x + (q.x - from.x) / rect.width(), y + (q.y - from.y) / rect.height());
                    // Menempel ke garis tengah.
                    if nx.abs() < 0.012 {
                        nx = 0.0;
                        paint.vline(rect.center().x, rect.y_range(), Stroke::new(1.0, c.accent));
                    }
                    if ny.abs() < 0.015 {
                        ny = 0.0;
                        paint.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, c.accent));
                    }
                    self.set_prop(clip, Prop::X, nx, "geser-kanvas");
                    self.set_prop(clip, Prop::Y, ny, "geser-kanvas");
                }
                Drag::Scale { clip, scale, dist, center } => self.set_prop(clip, Prop::Scale, (scale * q.distance(center) / dist).clamp(0.05, 8.0), "skala-kanvas"),
                Drag::Box { .. } => {}
            }
        }
        if r.drag_stopped() {
            self.preview.as_mut().unwrap().drag = None;
            self.seal();
        }
    }

    fn start_tracking(&mut self, clip: u64, a: (f32, f32), b: (f32, f32), goal: Goal) {
        let p = self.p.clone();
        let Some(c) = p.clip(clip) else { return };
        let (Some(q0), Some(q1)) = (canvas_to_source(&p, c, self.playhead, a.0, a.1), canvas_to_source(&p, c, self.playhead, b.0, b.1)) else { return };
        let bx = [(q0.0 + q1.0) / 2.0, (q0.1 + q1.1) / 2.0, (q1.0 - q0.0).abs(), (q1.1 - q0.1).abs()];
        if bx[2] < 0.015 || bx[3] < 0.015 {
            self.fail("Kotaknya terlalu kecil. Tarik kotak di sekitar objek.");
            return;
        }
        self.track_box(c, c.source_time(self.playhead), bx, goal);
    }
    /// Lacak isi kotak ini (pusat dan ukuran di gambar sumber) ke dua arah.
    pub(super) fn track_box(&mut self, c: &Clip, at: Ticks, bx: [f32; 4], goal: Goal) {
        let p = self.p.clone();
        let clip = c.id;
        let Some(m) = c.media_id().and_then(|m| p.media(m)) else { return };
        let (asset, lib, tx) = (self.lib.asset(m), self.lib.clone(), self.tx.clone());
        let range = (c.src_in, c.src_out);
        let job = self.lib.track_job(format!("Melacak objek di {}", m.name));
        std::thread::spawn(move || {
            let n = ((range.1 - range.0) as f64 / TPS as f64 * asset.media.fps.min(60.0)).max(1.0);
            let k = std::cell::Cell::new(0.0);
            let r = lib.wait_proxy(&asset, &job.cancel).and_then(|r| {
                crate::analysis::track(&r, at, range, bx, &|| {
                    k.set(k.get() + 1.0);
                    job.set((k.get() / n) as f32);
                    !job.cancelled()
                })
            });
            job.finished.store(true, std::sync::atomic::Ordering::Release);
            let _ = tx.send(Msg::Tracked(clip, goal, r.map_err(|e| format!("{e:#}"))));
            lib.ping();
        });
    }

    fn pick_color(&mut self, clip: u64, x: f32, y: f32) {
        let p = self.p.clone();
        let Some(c) = p.clip(clip) else { return };
        let Some((u, v)) = canvas_to_source(&p, c, self.playhead, x, y) else { return };
        let Some(m) = c.media_id().and_then(|m| p.media(m)) else { return };
        let a = self.lib.asset(m);
        let f = match &a.proxy {
            Some(r) => r.decode(r.index(c.source_time(self.playhead)).min(r.len().saturating_sub(1))).ok().map(Arc::new),
            None => a.image.read().unwrap().clone(),
        };
        let Some(f) = f.filter(|_| (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v)) else {
            self.fail("Klik di dalam gambar klip");
            return;
        };
        let (px, py) = ((u * f.w as f32) as i32, (v * f.h as f32) as i32);
        // Rata-rata 5x5 supaya tidak terpengaruh bintik.
        let (mut s, mut n) = ([0u32; 3], 0);
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (x, y) = (px + dx, py + dy);
                if x >= 0 && y >= 0 && x < f.w as i32 && y < f.h as i32 {
                    let i = ((y as u32 * f.w + x as u32) * 4) as usize;
                    for k in 0..3 {
                        s[k] += f.data[i + k] as u32;
                    }
                    n += 1;
                }
            }
        }
        let color = s.map(|v| (v / n.max(1)) as u8);
        let old = c.chroma.unwrap_or_default();
        self.patch(clip, ClipPatch { chroma: Some(Some(Chroma { color, ..old })), ..Default::default() }, "chroma");
        self.seal();
    }
}
