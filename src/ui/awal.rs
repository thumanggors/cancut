//! Tampilan awal: spanduk, kotak Agent AI, kartu alat, dan proyek. Semua gambarnya dibuat dari kode.
//! Tiap kartu membuka fitur yang memang ada: pilih video, masuk timeline, lalu panelnya terbuka.
use super::cloud::Shelf;
use super::home::fill_cover;
use super::theme::{bold, icon_btn, pal};
use super::{App, Sheet, Side, Tab, Want};
use crate::commands::Command;
use crate::model::{MediaKind, Ratio};
use crate::store::cover_path;
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Mesh, Painter, Rect, RichText, Sense, TextureHandle, Vec2, pos2, vec2};
use egui_phosphor::regular as ic;
use std::path::PathBuf;

/// Cara sebuah proyek dimulai dari beranda.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Start {
    Photo,
    Agent,
    Tool(usize),
}
#[derive(Clone, Copy)]
enum Place {
    Tab(Tab, usize),
    Side(Side, usize),
    Scenes,
    Vertical,
    /// Jendela ubah format tanpa proyek; benar = perkecil.
    Convert(bool),
}
struct Tool {
    name: &'static str,
    about: &'static str,
    icon: &'static str,
    place: Place,
    /// Perlu video dulu; kalau tidak, langsung ke proyek kosong.
    media: bool,
    tint: [u32; 2],
}
const fn t(name: &'static str, about: &'static str, icon: &'static str, place: Place, media: bool, tint: [u32; 2]) -> Tool {
    Tool { name, about, icon, place, media, tint }
}
const TOOLS: &[Tool] = &[
    t("Subtitle otomatis", "Ucapan menjadi teks", ic::CLOSED_CAPTIONING, Place::Tab(Tab::Subtitle, 0), true, [0x2F7BE0, 0x43C6E8]),
    t("Hapus latar", "Tanpa layar hijau", ic::USER_FOCUS, Place::Side(Side::Picture, 1), true, [0x5B5FE0, 0xA9A6F5]),
    t("Video vertikal", "Bingkai mengikuti orang", ic::DEVICE_MOBILE, Place::Vertical, true, [0x0C9BE0, 0x39D0E8]),
    t("Potong per adegan", "Klip terbagi otomatis", ic::SCISSORS, Place::Scenes, true, [0x1D8F9E, 0x7FE0D0]),
    t("Teks jadi suara", "Tulis, lalu dibacakan", ic::SPEAKER_HIGH, Place::Tab(Tab::Audio, 4), false, [0x1C66C9, 0x4FB0F0]),
    t("Edit lewat teks", "Coret kalimat, klip terpotong", ic::TEXT_STRIKETHROUGH, Place::Tab(Tab::Subtitle, 5), true, [0x3C4FD0, 0x6FA5F5]),
    t("Gaya caption", "52 gaya siap pakai", ic::TEXT_AA, Place::Tab(Tab::Subtitle, 2), true, [0xE06A3C, 0xF5B95A]),
    t("Efek", "120 efek video", ic::STAR_FOUR, Place::Tab(Tab::Effect, 0), true, [0x8A3FD0, 0xE07AD8]),
    t("Filter", "118 warna suasana", ic::CIRCLE_HALF, Place::Tab(Tab::Filter, 0), true, [0x2C8F6A, 0x9ADf8E]),
    t("Transisi", "106 perpindahan klip", ic::ARROWS_LEFT_RIGHT, Place::Tab(Tab::Transition, 0), true, [0x246FE0, 0x7AD0F5]),
    t("Retouch", "Wajah, riasan, dan sensor", ic::SMILEY, Place::Side(Side::Picture, 3), true, [0xD0508A, 0xF5B0C0]),
    t("Rekam suara", "Narasi dari mikrofon", ic::MICROPHONE, Place::Tab(Tab::Audio, super::panels::AUDIO_RECORD), false, [0xC04848, 0xF09A70]),
    t("Kecepatan", "Lambat, cepat, atau kurva", ic::GAUGE, Place::Side(Side::Speed, 0), true, [0x3A6EA5, 0x8FD3F4]),
    t("Lacak objek", "Teks mengikuti gerakan", ic::CROSSHAIR, Place::Side(Side::Picture, 0), true, [0x4A5A80, 0x9FB8E8]),
    t("Terjemahan", "Subtitle dua bahasa", ic::TRANSLATE, Place::Tab(Tab::Subtitle, 4), true, [0x207F9F, 0x74D8C8]),
    t("Stiker", "Emoji dan bentuk", ic::STICKER, Place::Tab(Tab::Sticker, 0), true, [0xE0A030, 0xF8E080]),
    t("Contoh teks", "Lebih dari 200 judul", ic::TEXT_T, Place::Tab(Tab::Text, 1), true, [0x5548C8, 0xB79CF5]),
    t("Musik dan efek suara", "Bebas dipakai di mana pun", ic::MUSIC_NOTES, Place::Tab(Tab::Audio, 1), false, [0x127A6C, 0x6FE0B8]),
    t("Lirik otomatis", "Kata menyala ikut lagu", ic::MICROPHONE_STAGE, Place::Tab(Tab::Subtitle, 6), true, [0xB03A78, 0xF59AB8]),
    t("Bentuk tubuh", "Pinggang, bahu, dan kaki", ic::PERSON, Place::Side(Side::Picture, 4), true, [0x3E6E8E, 0xA6CCE0]),
    t("Ubah format", "Video atau suara, banyak file", ic::ARROWS_CLOCKWISE, Place::Convert(false), false, [0x2D6A9F, 0x86C5F0]),
    t("Perkecil video", "Pas untuk WhatsApp dan email", ic::ARROWS_IN, Place::Convert(true), false, [0x8F5A2A, 0xF0B878]),
];
fn tool(name: &str) -> usize {
    TOOLS.iter().position(|t| t.name == name).expect("alat tidak dikenal")
}

fn rgb(v: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| (v >> s & 255) as f32)
}
fn color(v: u32) -> Color32 {
    let [r, g, b] = rgb(v).map(|v| v as u8);
    Color32::from_rgb(r, g, b)
}
fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k.clamp(0.0, 1.0))
}
/// Warna lembut dari beberapa titik (x, y, warna).
fn blend(p: &[(f32, f32, u32)], u: f32, v: f32) -> [f32; 3] {
    let (mut out, mut sum) = ([0.0; 3], 0.0);
    for (x, y, c) in p {
        let w = 1.0 / ((x - u).powi(2) + (y - v).powi(2) + 0.02).powi(2);
        let c = rgb(*c);
        (0..3).for_each(|i| out[i] += c[i] * w);
        sum += w;
    }
    out.map(|v| v / sum)
}
/// Malam bersalju: langit berbintang, dua lapis bukit, dan pohon pinus.
fn night(u: f32, v: f32) -> [f32; 3] {
    let mut c = mix(rgb(0x040A20), mix(rgb(0x142E6C), rgb(0x5B82BD), (v - 0.45) * 2.4), v * 1.7);
    let glow = (-((u - 0.74).powi(2) * 9.0 + (v - 0.5).powi(2) * 14.0)).exp();
    c = mix(c, rgb(0xE8B98A), glow * 0.35);
    // Bintang di kisi acak.
    let (gx, gy) = ((u * 42.0).floor(), (v * 28.0).floor());
    let r = |k: f32| ((gx * 12.9898 + gy * 78.233 + k).sin() * 43758.547).rem_euclid(1.0);
    if r(0.0) > 0.72 && v < 0.6 {
        let d = ((u * 42.0 - gx - 0.2 - r(1.0) * 0.6).powi(2) + (v * 28.0 - gy - 0.2 - r(2.0) * 0.6).powi(2)).sqrt();
        c = mix(c, rgb(0xFFFFFF), (0.13 + 0.12 * r(3.0) - d).max(0.0) * 7.0 * (1.0 - v));
    }
    let back = 0.60 + 0.05 * (u * 7.0 + 1.0).sin() + 0.025 * (u * 17.0).sin();
    if v > back {
        c = mix(rgb(0x5F7DB4), rgb(0x24427E), (v - back) * 5.0);
    }
    for (x, y, h) in [(0.06, 0.80, 0.34), (0.15, 0.78, 0.24), (0.23, 0.80, 0.17), (0.80, 0.79, 0.19), (0.89, 0.81, 0.30), (0.97, 0.79, 0.23)] {
        let k = (y - v) / h;
        if (0.0..1.0).contains(&k) {
            // Tajuk bertingkat yang menyempit ke atas.
            let tier = (k * 5.0).fract();
            let half = h * 0.26 * (1.0 - k) * (1.0 - 0.45 * tier) + 0.002;
            let d = (u - x).abs();
            if d < half {
                c = mix(rgb(0x0A1A33), rgb(0xBFD2EE), if tier < 0.22 { 0.55 } else { 0.0 });
            }
        }
    }
    let front = 0.79 + 0.03 * (u * 5.0 + 2.2).sin();
    if v > front {
        c = mix(rgb(0xD5E2F4), rgb(0x5F86C2), (v - front) * 5.5);
    }
    c
}

/// Gambar latar yang dibuat sekali lalu disimpan.
fn paint(key: &str) -> egui::ColorImage {
    let make = |w: usize, h: usize, f: &dyn Fn(f32, f32) -> [f32; 3]| {
        let px = (0..w * h)
            .map(|i| {
                let [r, g, b] = f((i % w) as f32 / w as f32, (i / w) as f32 / h as f32).map(|v| v.round() as u8);
                Color32::from_rgb(r, g, b)
            })
            .collect();
        egui::ColorImage::new([w, h], px)
    };
    match key {
        "malam" => make(720, 420, &night),
        "spanduk" => make(256, 48, &|u, v| blend(&[(0.0, 0.2, 0x74DBE0), (0.22, 0.9, 0x43D2E4), (0.45, 1.1, 0x00B2DE), (0.56, -0.1, 0x9CCFD8), (0.75, 0.9, 0x22B8D2), (0.86, 0.6, 0x35C3BF), (1.0, 0.3, 0x18A6CC)], u, v)),
        "agent" => make(96, 48, &|u, v| blend(&[(0.0, 0.0, 0x0A6470), (0.5, 0.4, 0x0C7F8E), (1.0, 1.0, 0x0A4A57), (0.1, 1.0, 0x0F7482)], u, v)),
        "masuk" => make(128, 8, &|u, v| blend(&[(0.0, 0.5, 0xF7D6F7), (0.45, 0.5, 0xA9EFFB), (0.75, 0.5, 0x5CEBF5), (1.0, 0.5, 0x7DF5CE)], u, v)),
        "kaca" => make(4, 64, &|_, v| mix(rgb(0xBFD1E6), rgb(0xF0F3F8), v)),
        name => {
            let [a, b] = TOOLS[tool(name)].tint;
            make(64, 32, &|u, v| mix(rgb(a), rgb(b), u * 0.7 + v * 0.3 + 0.12 * (u * 5.0 + v * 3.0).sin()))
        }
    }
}

fn heavy(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
/// Peralihan warna dari atas ke bawah.
fn fade(p: &Painter, r: Rect, a: Color32, b: Color32) {
    let mut m = Mesh::default();
    for (at, c) in [(r.left_top(), a), (r.right_top(), a), (r.right_bottom(), b), (r.left_bottom(), b)] {
        m.colored_vertex(at, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}
/// Teks satu baris, dipotong dengan titik-titik bila tidak muat. Mengembalikan lebarnya.
fn line(p: &Painter, at: egui::Pos2, w: f32, text: &str, f: FontId, c: Color32) -> f32 {
    let mut j = egui::text::LayoutJob::simple_singleline(text.into(), f, c);
    j.wrap = egui::text::TextWrapping::truncate_at_width(w);
    let g = p.layout_job(j);
    let w = g.size().x;
    p.galley(at, g, c);
    w
}
fn centered(p: &Painter, r: Rect, text: &str, f: FontId, c: Color32) {
    let mut j = egui::text::LayoutJob::simple(text.into(), f, c, r.width());
    j.halign = egui::Align::Center;
    let g = p.layout_job(j);
    p.galley(pos2(r.center().x, r.top()), g, c);
}
fn press(ui: &mut egui::Ui, r: Rect, name: &str) -> egui::Response {
    let resp = ui.interact(r, ui.scope_id().with(("tombol-awal", name)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    resp
}
fn ring(ui: &egui::Ui, resp: &egui::Response, r: Rect, radius: f32) {
    if resp.has_focus() {
        ui.painter().rect_stroke(r, radius, egui::Stroke::new(2.0, pal(ui.ctx()).text), egui::StrokeKind::Inside);
    }
}

impl App {
    fn art(&mut self, ctx: &egui::Context, key: &'static str) -> TextureHandle {
        self.covers.art.entry(key).or_insert_with(|| ctx.load_texture(key, paint(key), egui::TextureOptions::LINEAR)).clone()
    }

    // ---------- Memulai proyek dari sebuah kartu ----------

    pub(crate) fn start(&mut self, s: Start) {
        match s {
            Start::Tool(i) if matches!(TOOLS[i].place, Place::Convert(_)) => self.open_place(TOOLS[i].place),
            Start::Tool(i) if !TOOLS[i].media => {
                self.new_project();
                self.open_place(TOOLS[i].place);
            }
            s => self.ask(Want::Start(s)),
        }
    }
    /// Lanjutan sesudah file dipilih: proyek baru, lalu medianya diimpor.
    pub fn begin_with(&mut self, s: Start, files: Vec<PathBuf>) {
        if files.is_empty() {
            return;
        }
        self.new_project();
        self.starting = Some((s, files.clone()));
        self.import(files);
    }
    /// Semua media sudah dibaca: susun di timeline dan buka alatnya.
    pub(crate) fn begun(&mut self) {
        if self.importing > 0 {
            return;
        }
        let Some((s, files)) = self.starting.take() else { return };
        let order = |p: &str| files.iter().position(|f| f.to_string_lossy() == p).unwrap_or(usize::MAX);
        let mut m: Vec<_> = self.p.media.iter().map(|m| (order(&m.path), m.id, m.kind)).collect();
        m.sort_by_key(|m| m.0);
        if m.is_empty() {
            return;
        }
        let commands = m.iter().map(|m| Command::AddClip { media: m.1, track: None, start: None, src_in: None, src_out: None }).collect();
        self.run(Command::Batch { label: "Susun media".into(), commands, atomic: true });
        let first = self.p.clips().find(|c| c.media_id().and_then(|m| self.p.media(m)).is_some_and(|m| m.kind != MediaKind::Audio)).map(|c| c.id);
        self.selection = first.into_iter().collect();
        self.tl.fit = true;
        match s {
            Start::Agent => self.open_place(Place::Tab(Tab::Agent, 0)),
            Start::Photo => {
                // Kanvas mengikuti bentuk fotonya.
                self.set_ratio(None);
                self.open_place(Place::Tab(Tab::Filter, 0));
                self.say("Hasilnya disimpan sebagai gambar lewat Ekspor > Simpan sebagai gambar.");
            }
            Start::Tool(i) => self.open_place(TOOLS[i].place),
        }
    }
    fn open_place(&mut self, p: Place) {
        let first = self.selection.first().copied();
        match p {
            Place::Tab(t, sub) => {
                self.tab = t;
                self.sub.insert(t, sub);
                self.sheet = Some(Sheet::Tools);
            }
            Place::Side(s, page) => {
                self.side = s;
                self.page.insert(s, page);
                self.sheet = Some(Sheet::Clip);
            }
            Place::Scenes => {
                self.sheet = None;
                if let Some(c) = first {
                    self.split_scenes(c);
                }
            }
            Place::Convert(small) => self.open_convert(small),
            Place::Vertical => {
                self.sheet = None;
                self.set_ratio(Some(Ratio::Tall));
                if let Some(c) = first {
                    self.reframe(c);
                }
            }
        }
    }

    // ---------- Bagian bersama ----------

    /// Kotak ide: ketik, pilih videonya, lalu Agent AI terbuka dengan ide itu.
    fn agent_box(&mut self, ui: &mut egui::Ui, size: Vec2) {
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        let tex = self.art(ui.ctx(), "agent");
        fill_cover(ui.painter(), r, 10.0, &tex);
        let p = ui.painter().clone();
        p.text(r.min + vec2(16.0, 21.0), Align2::LEFT_CENTER, ic::SPARKLE, FontId::proportional(18.0), color(0x5CEBF5));
        p.text(r.min + vec2(42.0, 21.0), Align2::LEFT_CENTER, "Agent AI", FontId::proportional(14.5), Color32::WHITE);
        let mut head = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(r.min + vec2(14.0, 40.0), vec2(r.width() - 24.0, 26.0))));
        head.add(egui::Label::new(bold("Tulis ide, AI menyusun").italics().size(18.0).color(Color32::WHITE)).truncate().selectable(false));
        let field = Rect::from_min_max(pos2(r.left() + 12.0, r.bottom() - 50.0), r.max - vec2(12.0, 12.0));
        p.rect_filled(field, 8, Color32::from_white_alpha(38));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(field.shrink2(vec2(10.0, 4.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let can = !self.agent_ui.idea.trim().is_empty();
        let go = ui.add_enabled(can, egui::Button::new(RichText::new(ic::ARROW_UP).size(15.0).color(Color32::WHITE)).fill(Color32::from_white_alpha(60)).corner_radius(14).min_size(vec2(28.0, 28.0)));
        go.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can, "Mulai dengan Agent AI"));
        let w = ui.available_width();
        let e = ui.add(
            egui::TextEdit::singleline(&mut self.agent_ui.idea)
                .desired_width(w)
                .frame(egui::Frame::NONE)
                .background_color(Color32::TRANSPARENT)
                .text_color(Color32::WHITE)
                .hint_text(RichText::new("Tulis ide atau tugas").color(Color32::from_white_alpha(150))),
        );
        e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Ide untuk Agent AI"));
        let enter = e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if can && (go.on_hover_text("Pilih videonya, lalu periksa ide dan izinnya").clicked() || enter) {
            self.start(Start::Agent);
        }
    }
    /// Kartu alat berikon.
    fn tool_card(&mut self, ui: &mut egui::Ui, i: usize, size: Vec2) {
        let c = pal(ui.ctx());
        let (r, resp) = ui.allocate_exact_size(size, Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, TOOLS[i].name));
        let p = ui.painter();
        p.rect_filled(r, 10, if resp.hovered() { c.raised } else { c.panel });
        let b = Rect::from_min_size(r.min + vec2(12.0, 12.0), vec2(44.0, 44.0));
        p.rect_filled(b, 8, c.raised);
        p.text(b.center(), Align2::CENTER_CENTER, TOOLS[i].icon, FontId::proportional(24.0), c.text);
        line(p, r.min + vec2(12.0, 70.0), r.width() - 16.0, TOOLS[i].name, heavy(if r.width() < 150.0 { 12.5 } else { 14.5 }), c.text);
        line(p, r.min + vec2(12.0, 92.0), r.width() - 16.0, TOOLS[i].about, FontId::proportional(if r.width() < 150.0 { 11.0 } else { 12.0 }), c.dim);
        ring(ui, &resp, r, 10.0);
        if resp.on_hover_text(TOOLS[i].about).clicked() {
            self.start(Start::Tool(i));
        }
    }
    /// Kartu bergambar: latar berwarna dan susunan bingkai kecil dengan ikon alatnya.
    fn suite_card(&mut self, ui: &mut egui::Ui, i: usize, size: Vec2) {
        let c = pal(ui.ctx());
        let tex = self.art(ui.ctx(), TOOLS[i].name);
        let (r, resp) = ui.allocate_exact_size(size, Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, TOOLS[i].name));
        let p = ui.painter();
        p.rect_filled(r, 10, if resp.hovered() { c.raised } else { c.panel });
        let a = Rect::from_min_size(r.min, vec2(r.width(), r.height() - 50.0));
        fill_cover(p, a, 10.0, &tex);
        let h = a.height();
        for (dx, k, alpha) in [(-0.62, 0.52, 60), (0.62, 0.52, 60), (0.0, 0.72, 120)] {
            let b = Rect::from_center_size(a.center() + vec2(dx * h, 0.0), vec2(h * k * 0.92, h * k));
            p.rect_filled(b, 8, Color32::from_white_alpha(alpha));
        }
        p.text(a.center(), Align2::CENTER_CENTER, TOOLS[i].icon, FontId::proportional(h * 0.36), Color32::from_rgb(10, 22, 40));
        line(p, a.left_bottom() + vec2(10.0, 8.0), r.width() - 18.0, TOOLS[i].name, heavy(13.5), c.text);
        line(p, a.left_bottom() + vec2(10.0, 27.0), r.width() - 18.0, TOOLS[i].about, FontId::proportional(11.5), c.dim);
        ring(ui, &resp, r, 10.0);
        if resp.clicked() {
            self.start(Start::Tool(i));
        }
    }

    // ---------- Windows ----------

    /// Warna di belakang seluruh beranda komputer.
    pub(crate) fn backdrop(&mut self, ui: &egui::Ui) {
        let c = pal(ui.ctx());
        let r = ui.max_rect();
        let top = color(if ui.ctx().theme() == egui::Theme::Dark { 0x01252C } else { 0xBFE6EA });
        ui.painter().rect_filled(r, 0, c.bg);
        fade(ui.painter(), Rect::from_min_size(r.min, vec2(r.width(), r.height() * 0.6)), top, c.bg);
    }
    pub(crate) fn front(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let w = ui.available_width() - 8.0;
            ui.set_max_width(w);
            let tex = self.art(ui.ctx(), "spanduk");
            let (r, resp) = ui.allocate_exact_size(vec2(w, 120.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Buat proyek"));
            fill_cover(ui.painter(), r, 10.0, &tex);
            if resp.hovered() {
                ui.painter().rect_filled(r, 10, Color32::from_white_alpha(22));
            }
            let ink = Color32::from_rgb(4, 18, 24);
            let g = ui.painter().layout_no_wrap("Buat proyek".into(), heavy(23.0), ink);
            let left = r.center().x - (g.size().x + 42.0) / 2.0;
            let b = Rect::from_center_size(pos2(left + 14.0, r.center().y), vec2(28.0, 28.0));
            ui.painter().rect_filled(b, 5, ink);
            ui.painter().text(b.center(), Align2::CENTER_CENTER, ic::PLUS, FontId::proportional(17.0), color(0x5CEBF5));
            ui.painter().galley(pos2(left + 42.0, r.center().y - g.size().y / 2.0), g, ink);
            ring(ui, &resp, r, 10.0);
            if resp.clicked() {
                self.new_project();
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let agent = (w * 0.27).max(218.0);
                let one = (w - agent - 4.0 * 14.0) / 4.0;
                self.agent_box(ui, vec2(agent, 122.0));
                for i in 0..4 {
                    self.tool_card(ui, i, vec2(one, 122.0));
                }
            });
            ui.add_space(14.0);
            ui.label(bold("Alat kreatif").size(15.0));
            let id = egui::Id::unique("geser-alat");
            let (one, n) = (196.0, TOOLS.len() - 4);
            let most = (n as f32 * (one + 14.0) - 14.0 - w).max(0.0);
            let row = ui.horizontal(|ui| {
                let want = ui.data_mut(|d| d.remove_temp::<f32>(id));
                let mut a = egui::ScrollArea::horizontal().id_salt("alat-kreatif").max_width(w).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
                if let Some(x) = want {
                    a = a.horizontal_scroll_offset(x);
                }
                a.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        for i in 4..TOOLS.len() {
                            self.suite_card(ui, i, vec2(one, 150.0));
                        }
                    });
                })
            });
            let (x, area) = (row.inner.state.clamped_offset().x, row.response.rect);
            for (show, icon, name, at, to) in [(x > 1.0, ic::CARET_LEFT, "Alat sebelumnya", area.left() + 20.0, x - 2.0 * (one + 14.0)), (x < most - 1.0, ic::CARET_RIGHT, "Alat berikutnya", area.right() - 20.0, x + 2.0 * (one + 14.0))] {
                if !show {
                    continue;
                }
                let b = Rect::from_center_size(pos2(at, area.top() + 50.0), vec2(34.0, 34.0));
                let resp = press(ui, b, name);
                ui.painter().circle_filled(b.center(), 17.0, Color32::from_black_alpha(if resp.hovered() { 230 } else { 170 }));
                ui.painter().text(b.center(), Align2::CENTER_CENTER, icon, FontId::proportional(18.0), Color32::WHITE);
                if resp.clicked() {
                    ui.data_mut(|d| d.insert_temp(id, to.clamp(0.0, most)));
                    ui.ctx().request_repaint();
                }
            }
            ui.add_space(16.0);
            self.project_list(ui);
            ui.add_space(20.0);
        });
    }
    /// Menu samping Windows.
    pub(crate) fn home_side(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.horizontal(|ui| {
            ui.add(egui::Image::new((self.logo.id(), vec2(26.0, 26.0))));
            ui.label(bold("CanCut").size(16.0));
        });
        ui.add_space(4.0);
        egui::Frame::new().fill(c.panel).corner_radius(10).inner_margin(6).show(ui, |ui| {
            self.account_card(ui);
            let who = self.awan.signed_in();
            let tex = self.art(ui.ctx(), "masuk");
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
            let name = if who { "Buka cloud" } else { "Masuk dengan Google" };
            let resp = press(ui, r, name);
            fill_cover(ui.painter(), r, 6.0, &tex);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, name, heavy(12.5), Color32::from_rgb(8, 18, 26));
            ring(ui, &resp, r, 6.0);
            if resp.clicked() {
                if who { self.go(Shelf::Cloud) } else { self.awan.show() }
            }
        });
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.y = 4.0;
        let rule = |ui: &mut egui::Ui, l: &str| {
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(2.0);
            ui.label(RichText::new(l).color(c.dim).small());
        };
        let item = |ui: &mut egui::Ui, on: bool, icon: &str, l: &str, name: String| {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name.clone()));
            if on || resp.hovered() || resp.has_focus() {
                ui.painter().rect_filled(r, 6, if on { c.raised } else { c.raised.gamma_multiply(0.6) });
            }
            ui.painter().text(r.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, icon, FontId::proportional(17.0), c.text);
            ui.painter().text(r.left_center() + vec2(38.0, 0.0), Align2::LEFT_CENTER, l, FontId::proportional(13.5), c.text);
            resp.clicked()
        };
        let at = self.awan.shelf;
        if item(ui, at == Shelf::Here, ic::HOUSE, "Beranda", "Rak Beranda".into()) {
            self.go(Shelf::Here);
        }
        if item(ui, at == Shelf::Templates, ic::FILM_SLATE, "Templat", "Rak Templat".into()) {
            self.go(Shelf::Templates);
        }
        rule(ui, "Buat dengan AI");
        if item(ui, at == Shelf::Lab, ic::SPARKLE, "Lab AI", "Rak Lab AI".into()) {
            self.go(Shelf::Lab);
        }
        for i in ["Subtitle otomatis", "Teks jadi suara", "Edit lewat teks"].map(tool) {
            if item(ui, false, TOOLS[i].icon, TOOLS[i].name, format!("Mulai {}", TOOLS[i].name)) {
                self.start(Start::Tool(i));
            }
        }
        rule(ui, "Kelola");
        for (s, icon, l) in [(Shelf::Cloud, ic::CLOUD, "Cloud"), (Shelf::Trash, ic::TRASH, "Sampah")] {
            if item(ui, at == s, icon, l, format!("Rak {l}")) {
                self.go(s);
            }
        }
    }

    /// Semua alat yang memakai AI, dengan kotak ide di atasnya.
    pub(crate) fn lab_shelf(&mut self, ui: &mut egui::Ui) {
        let small = self.small;
        let c = pal(ui.ctx());
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            super::theme::reveal(ui);
            let w = ui.available_width() - 6.0;
            ui.label(bold("Lab AI").size(17.0));
            self.agent_box(ui, vec2(if small { w } else { w.min(560.0) }, 130.0));
            ui.label(RichText::new("Subtitle, hapus latar, dan bingkai otomatis bekerja di perangkat ini. Agent AI dan terjemahan memakai layanan AI yang Anda hubungkan, setelah Anda izinkan.").color(c.dim).small());
            ui.add_space(4.0);
            let v = ["Subtitle otomatis", "Hapus latar", "Video vertikal", "Potong per adegan", "Edit lewat teks", "Terjemahan", "Lacak objek", "Teks jadi suara"].map(tool);
            let n = if small { 2 } else { ((w + 14.0) / 214.0).floor().max(1.0) as usize };
            let gap = if small { 10.0 } else { 14.0 };
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            let one = (w - gap * (n as f32 - 1.0)) / n as f32;
            for row in v.chunks(n) {
                ui.horizontal(|ui| row.iter().for_each(|i| self.tool_card(ui, *i, vec2(one, 122.0))));
            }
        });
    }

    // ---------- HP ----------

    pub(crate) fn front_phone(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let sky = self.art(ui.ctx(), "malam");
        let glass = self.art(ui.ctx(), "kaca");
        let screen = ui.ctx().viewport_rect();
        // Pemandangannya sampai ke balik bilah status.
        let over = ui.max_rect().top() - screen.top();
        ui.painter().rect_filled(ui.max_rect(), 0, c.panel);
        let bottom = ui.max_rect().bottom();
        egui::ScrollArea::vertical().id_salt("awal-hp").auto_shrink(false).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            let o = ui.max_rect().min;
            let w = ui.available_width();
            let mut p = ui.painter().clone();
            p.set_clip_rect(Rect::from_min_max(screen.min, pos2(screen.right(), bottom)));
            let scene = Rect::from_min_size(pos2(o.x, o.y - over), vec2(w, 214.0 + over));
            let blue = color(0x2B5CA3);
            fill_cover(&p, scene, 0.0, &sky);
            fade(&p, Rect::from_min_max(pos2(o.x, scene.bottom() - 70.0), scene.max), Color32::TRANSPARENT, blue);
            fade(&p, Rect::from_min_size(scene.left_bottom(), vec2(w, 70.0)), blue, blue);
            fade(&p, Rect::from_min_size(scene.left_bottom() + vec2(0.0, 69.0), vec2(w, 170.0)), blue, c.panel);
            egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 0)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let w = ui.available_width();
                ui.add_space(10.0);
                let (r, _) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
                self.phone_head(ui, r);
                ui.add_space(88.0);
                self.phone_slide(ui, w);
                ui.add_space(14.0);

                let (r, _) = ui.allocate_exact_size(vec2(w, 112.0), Sense::hover());
                let a = Rect::from_min_size(r.min, vec2((w - 10.0) * 0.615, 112.0));
                let b = Rect::from_min_max(pos2(a.right() + 10.0, r.top()), r.max);
                for (r, icon, name) in [(a, ic::PLUS, "Video baru"), (b, ic::IMAGE, "Edit foto")] {
                    let resp = press(ui, r, name);
                    let p = ui.painter();
                    fill_cover(p, r, 16.0, &glass);
                    let k = Rect::from_center_size(r.center() - vec2(0.0, 16.0), vec2(28.0, 28.0));
                    p.rect_filled(k, 7, Color32::from_rgb(8, 12, 20));
                    p.text(k.center(), Align2::CENTER_CENTER, icon, FontId::proportional(18.0), Color32::WHITE);
                    p.text(r.center() + vec2(0.0, 18.0), Align2::CENTER_CENTER, name, heavy(17.0), Color32::from_rgb(8, 12, 20));
                    ring(ui, &resp, r, 16.0);
                    if resp.clicked() {
                        if name == "Video baru" { self.new_project() } else { self.start(Start::Photo) }
                    }
                }
                ui.add_space(14.0);
                self.phone_recent(ui, w);
                ui.add_space(12.0);

                let grid = ["Templat", "Potong per adegan", "Retouch", "Agent AI", "Filter", "Rekam suara", "Video vertikal", "Efek", "Subtitle otomatis", "Edit lewat teks", "Hapus latar", "Teks jadi suara", "Cloud", "Transisi", "Gaya caption", "Stiker", "Kecepatan", "Lacak objek", "Terjemahan", "Contoh teks", "Musik dan efek suara", "Lirik otomatis", "Bentuk tubuh", "Ubah format", "Perkecil video"];
                let one = w / 3.0;
                for row in grid.chunks(3) {
                    let (r, _) = ui.allocate_exact_size(vec2(w, 86.0), Sense::hover());
                    for (i, name) in row.iter().enumerate() {
                        let r = Rect::from_min_size(r.min + vec2(one * i as f32, 0.0), vec2(one, 86.0));
                        let resp = press(ui, r, name);
                        if resp.is_pointer_button_down_on() || resp.has_focus() {
                            ui.painter().rect_filled(r.shrink(3.0), 12, c.raised);
                        }
                        let icon = match *name {
                            "Templat" => ic::FILM_SLATE,
                            "Agent AI" => ic::SPARKLE,
                            "Cloud" => ic::CLOUD,
                            n => TOOLS[tool(n)].icon,
                        };
                        ui.painter().text(pos2(r.center().x, r.top() + 27.0), Align2::CENTER_CENTER, icon, FontId::proportional(27.0), c.text);
                        centered(ui.painter(), Rect::from_min_max(pos2(r.left() + 4.0, r.top() + 49.0), r.max - vec2(4.0, 0.0)), name, heavy(12.5), c.text);
                        if resp.clicked() {
                            match *name {
                                "Templat" => self.go(Shelf::Templates),
                                "Agent AI" => self.go(Shelf::Lab),
                                "Cloud" => self.go(Shelf::Cloud),
                                n => self.start(Start::Tool(tool(n))),
                            }
                        }
                    }
                }
                ui.add_space(16.0);
            });
        });
    }
    /// Baris teratas HP: akun di kiri, pencarian dan kabar pembaruan di kanan.
    fn phone_head(&mut self, ui: &mut egui::Ui, r: Rect) {
        let who = self.awan.signed_in();
        let text = if who { "Lanjutkan proyek dari cloud" } else { "Masuk untuk simpan ke cloud" };
        let find = Rect::from_min_size(pos2(r.right() - 36.0, r.top()), vec2(36.0, 36.0));
        let resp = press(ui, find, "Cari proyek");
        ui.painter().circle_filled(find.center(), 18.0, Color32::from_black_alpha(110));
        ui.painter().text(find.center(), Align2::CENTER_CENTER, ic::MAGNIFYING_GLASS, FontId::proportional(19.0), Color32::WHITE);
        if resp.clicked() {
            self.go(Shelf::All);
        }
        let g = ui.painter().layout_no_wrap(text.into(), heavy(13.0), Color32::WHITE);
        let pill = Rect::from_min_size(r.min, vec2(g.size().x + 48.0, 36.0));
        let resp = press(ui, pill, text);
        ui.painter().rect_filled(pill, 18, Color32::from_black_alpha(110));
        ui.painter().text(pill.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, ic::CLOUD, FontId::proportional(18.0), color(0x9CB4FF));
        ui.painter().galley(pos2(pill.left() + 38.0, pill.center().y - g.size().y / 2.0), g, Color32::WHITE);
        if resp.clicked() {
            if who { self.go(Shelf::Cloud) } else { self.awan.show() }
        }
        let rest = Rect::from_min_max(pos2(pill.right() + 6.0, r.top()), pos2(find.left() - 6.0, r.bottom()));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rest).layout(egui::Layout::right_to_left(egui::Align::Center)));
        self.update_pill(&mut ui);
        self.job_status(&mut ui);
    }
    /// Ajakan yang berganti tiap beberapa detik.
    fn phone_slide(&mut self, ui: &mut egui::Ui, w: f32) {
        const S: [(&str, &str, &str); 3] = [("Ucapan di video menjadi teks", "Coba subtitle otomatis", "Subtitle otomatis"), ("Tanpa layar hijau", "Hapus latar video", "Hapus latar"), ("120 efek siap pakai", "Beri suasana baru", "Efek")];
        let now = ui.input(|i| i.time);
        let n = (now / 6.0) as usize % S.len();
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(6.0 - now % 6.0 + 0.05));
        let (small, big, to) = S[n];
        let (r, _) = ui.allocate_exact_size(vec2(w, 54.0), Sense::hover());
        let resp = press(ui, r, "Ajakan");
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Ajakan: {big}")));
        let p = ui.painter();
        line(p, r.min, w - 60.0, small, heavy(13.5), Color32::from_white_alpha(215));
        let x = line(p, r.min + vec2(0.0, 21.0), w - 90.0, big, heavy(22.0), Color32::WHITE);
        let b = Rect::from_min_size(r.min + vec2(x + 10.0, 24.0), vec2(16.0, 24.0));
        p.rect_filled(b, 4, Color32::from_white_alpha(50));
        p.text(b.center(), Align2::CENTER_CENTER, ic::CARET_RIGHT, FontId::proportional(13.0), Color32::WHITE);
        for i in 0..S.len() {
            let d = Rect::from_min_size(pos2(r.right() - 42.0 + 14.0 * i as f32, r.top() + 35.0), vec2(12.0, 3.0));
            p.rect_filled(d, 2, Color32::from_white_alpha(if i == n { 255 } else { 70 }));
        }
        if resp.clicked() {
            self.start(Start::Tool(tool(to)));
        }
    }
    /// Proyek terakhir, lalu tombol ke semua proyek.
    fn phone_recent(&mut self, ui: &mut egui::Ui, w: f32) {
        if self.entries.is_empty() {
            return;
        }
        let c = pal(ui.ctx());
        let one = ((w - 4.0 * 8.0) / 5.0).min(86.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, one), Sense::hover());
        let v: Vec<_> = self.entries.iter().take(4).cloned().collect();
        for (i, e) in v.iter().enumerate() {
            let r = Rect::from_min_size(r.min + vec2((one + 8.0) * i as f32, 0.0), vec2(one, one));
            let resp = press(ui, r, &format!("Buka {}", e.name));
            let cover = self.cover(ui.ctx(), cover_path(&self.data, &e.id));
            let p = ui.painter();
            p.rect_filled(r, 12, c.raised);
            match cover {
                Some(t) => {
                    fill_cover(p, r, 12.0, &t);
                    p.rect_filled(r, 12, Color32::from_black_alpha(50));
                }
                None => {
                    p.text(r.center() - vec2(0.0, 6.0), Align2::CENTER_CENTER, ic::FILM_STRIP, FontId::proportional(22.0), c.dim);
                }
            }
            let ink = if self.covers.has(&cover_path(&self.data, &e.id)) { Color32::WHITE } else { c.text };
            p.text(r.left_bottom() + vec2(7.0, -12.0), Align2::LEFT_CENTER, ic::SCISSORS, FontId::proportional(11.0), ink);
            line(p, r.left_bottom() + vec2(21.0, -19.0), one - 26.0, &e.name, heavy(10.5), ink);
            if resp.clicked() {
                self.open_entry(&e.id);
            }
        }
        let r = Rect::from_min_size(r.min + vec2((one + 8.0) * v.len() as f32, 0.0), vec2(one, one));
        let resp = press(ui, r, "Semua proyek");
        ui.painter().rect_filled(r, 12, color(0xA9C2CE));
        ui.painter().text(r.center(), Align2::CENTER_CENTER, ic::CARET_RIGHT, FontId::proportional(20.0), Color32::WHITE);
        if resp.clicked() {
            self.go(Shelf::All);
        }
    }
    /// Menu bawah HP.
    pub(crate) fn home_tabs(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let all = ui.max_rect();
        ui.painter().hline(all.x_range(), all.top(), egui::Stroke::new(1.0, c.line));
        let v = [(Shelf::Here, ic::SCISSORS, "Edit"), (Shelf::All, ic::FOLDERS, "Proyek"), (Shelf::Lab, ic::SPARKLE, "Lab AI"), (Shelf::Cloud, ic::CLOUD, "Cloud"), (Shelf::Me, ic::USER, "Saya")];
        let one = all.width() / v.len() as f32;
        for (i, (s, icon, l)) in v.into_iter().enumerate() {
            let r = Rect::from_min_size(all.min + vec2(one * i as f32, 0.0), vec2(one, all.height()));
            let resp = ui.interact(r, egui::Id::unique(("beranda-menu", i)), Sense::click());
            // Sampah dibuka dari halaman Saya.
            let on = self.awan.shelf == s || (s == Shelf::Me && self.awan.shelf == Shelf::Trash);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, format!("Rak {l}")));
            ui.painter().text(r.center() - vec2(0.0, 9.0), Align2::CENTER_CENTER, icon, FontId::proportional(23.0), if on { c.accent } else { c.dim });
            ui.painter().text(r.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, l, heavy(11.5), if on { c.text } else { c.dim });
            if resp.clicked() {
                self.go(s);
            }
        }
    }
    /// Tombol beranda di kanan atas komputer.
    pub(crate) fn home_icons(&mut self, ui: &mut egui::Ui) {
        if ui.button(format!("{} Pengaturan", ic::GEAR)).clicked() {
            self.show_settings = true;
        }
        let dark = ui.ctx().theme() == egui::Theme::Dark;
        let l = if dark { "Tema terang" } else { "Tema gelap" };
        let r = ui.button(if dark { ic::SUN } else { ic::MOON });
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, l));
        if r.on_hover_text(l).clicked() {
            self.set_theme(ui.ctx(), if dark { "light" } else { "dark" });
        }
        self.update_pill(ui);
        self.job_status(ui);
    }
    pub(crate) fn gear(&mut self, ui: &mut egui::Ui) {
        if icon_btn(ui, true, ic::GEAR, "Pengaturan", "") {
            self.show_settings = true;
        }
    }
}
