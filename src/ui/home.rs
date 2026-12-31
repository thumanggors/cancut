//! Beranda: proyek di perangkat ini, cloud, dan sampah. Di Windows menunya di samping, di HP di bawah.
use super::cloud::Shelf;
use super::lang::S;
use super::theme::{bold, fit, modal, pal};
use super::{App, Msg, Want, clock, ponsel};
use crate::model::{Project, TPS, ticks};
use crate::sistem::PERANGKAT;
use crate::store::{self, Entry, cover_path};
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, TextureHandle, pos2, vec2};
use egui_phosphor::regular as ic;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// Sampul proyek yang sudah dimuat, dan yang pembuatannya pernah dicoba.
#[derive(Default)]
pub(crate) struct Covers {
    /// Gambar latar beranda.
    pub art: HashMap<&'static str, TextureHandle>,
    loaded: HashMap<PathBuf, Option<TextureHandle>>,
    tried: HashSet<String>,
    busy: bool,
}
impl Covers {
    pub fn clear(&mut self) {
        self.loaded.clear();
    }
    pub fn has(&self, p: &Path) -> bool {
        self.loaded.get(p).is_some_and(|t| t.is_some())
    }
    fn get(&mut self, ctx: &egui::Context, p: PathBuf) -> Option<TextureHandle> {
        self.loaded
            .entry(p)
            .or_insert_with_key(|p| {
                let b = std::fs::read(p).ok().filter(|b| b.len() < 1 << 20)?;
                let i = image::load_from_memory_with_format(&b, image::ImageFormat::Jpeg).ok()?.into_rgba8();
                Some(ctx.load_texture("sampul", egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i), egui::TextureOptions::LINEAR))
            })
            .clone()
    }
}
/// Gambar satu waktu proyek menjadi JPEG kecil.
fn make_cover(p: &Project, lib: &Arc<crate::media::Library>, out: &Path) -> anyhow::Result<()> {
    let at = (TPS / 2).min(p.duration() - 1);
    let go = Default::default();
    for l in crate::scene::evaluate(p, at, None) {
        if let crate::scene::Source::Media { media, .. } = &l.source {
            anyhow::ensure!(Path::new(&media.path).exists(), "File media hilang");
            lib.wait_ready(&lib.asset(media), &go)?;
        }
    }
    let (w, h) = p.ratio.size(360);
    let b = crate::export::Renderer::new(p, lib, w, h)?.still(at)?;
    let i = image::DynamicImage::ImageRgba8(image::RgbaImage::from_raw(w, h, b).ok_or_else(|| anyhow::anyhow!("Gambar kosong"))?).thumbnail(400, 400).into_rgb8();
    let mut jpg = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 82).encode_image(&i)?;
    std::fs::create_dir_all(out.parent().unwrap())?;
    store::write_atomic(out, &jpg)
}

/// Sampul cepat untuk proyek yang belum pernah dibuka di sini: satu gambar dari video pertamanya,
/// tanpa menyiapkan pratinjau seluruh medianya.
fn quick_cover(p: &Project, out: &Path) -> anyhow::Result<()> {
    let at = (TPS / 2).min(p.duration() - 1);
    let (path, t) = crate::scene::evaluate(p, at, None)
        .into_iter()
        .find_map(|l| if let crate::scene::Source::Media { media, time } = l.source { Some((media.path.clone(), if media.kind == crate::model::MediaKind::Image { 0 } else { time })) } else { None })
        .ok_or_else(|| anyhow::anyhow!("Tidak ada gambar"))?;
    std::fs::create_dir_all(out.parent().unwrap())?;
    let tmp = out.with_extension("sementara.jpg");
    let s = crate::media::tool("ffmpeg")?.args(["-v", "error", "-y", "-ss", &format!("{:.3}", crate::model::secs(t)), "-i"]).arg(&path).args(["-frames:v", "1", "-vf", "scale=400:400:force_original_aspect_ratio=decrease", "-q:v", "4"]).arg(&tmp).output()?;
    let r = if s.status.success() { std::fs::rename(&tmp, out).map_err(Into::into) } else { Err(anyhow::anyhow!("Sampul gagal dibuat")) };
    let _ = std::fs::remove_file(&tmp);
    r
}

/// Dialog kecil di beranda.
pub(crate) enum Prompt {
    Rename(Entry, String),
    /// Hapus permanen; tanpa isi berarti seluruh sampah.
    Purge(Option<Entry>),
}

pub(crate) fn ago(t: SystemTime) -> String {
    let s = t.elapsed().map_or(0, |d| d.as_secs());
    match s {
        0..60 => "baru saja".into(),
        60..3600 => format!("{} menit lalu", s / 60),
        3600..86400 => format!("{} jam lalu", s / 3600),
        _ => format!("{} hari lalu", s / 86400),
    }
}

/// Gambar yang memenuhi bingkai bersudut bulat; tepinya terpotong, bentuknya tidak berubah.
pub(crate) fn fill_cover(p: &egui::Painter, r: Rect, radius: f32, t: &TextureHandle) {
    let [w, h] = t.resolution().map(|v| v as f32);
    let k = (r.width() / w).max(r.height() / h);
    let uv = Rect::from_center_size(pos2(0.5, 0.5), vec2(r.width() / (w * k), r.height() / (h * k)));
    p.add(egui::epaint::RectShape::filled(r, radius, Color32::WHITE).with_texture(t.id(), uv));
}

/// Isi satu kartu proyek.
pub(crate) struct Card<'a> {
    pub name: &'a str,
    pub about: String,
    pub badge: String,
    pub cover: Option<TextureHandle>,
}
/// Kartu di komputer, baris di HP. `tools` menggambar tombolnya. Benar bila kartunya ditekan.
pub(crate) fn card(ui: &mut egui::Ui, small: bool, w: f32, k: Card, tools: impl FnOnce(&mut egui::Ui)) -> bool {
    let c = pal(ui.ctx());
    let art = if small { vec2(96.0, 60.0) } else { vec2(w, (w * 0.78).round()) };
    let size = if small { vec2(w, 76.0) } else { vec2(w, art.y + 44.0) };
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Proyek {}", k.name)));
    let hot = resp.hovered() || resp.has_focus();
    let p = ui.painter().clone();
    if small || hot {
        p.rect_filled(r, 10, if hot { c.raised } else { c.panel });
    }
    let a = if small { Rect::from_min_size(r.min + vec2(8.0, 8.0), art) } else { Rect::from_min_size(r.min, art) };
    p.rect_filled(a, 8, c.stage);
    match &k.cover {
        Some(t) => {
            fill_cover(&p, a, 8.0, t);
        }
        None => {
            p.text(a.center(), Align2::CENTER_CENTER, ic::FILM_STRIP, FontId::proportional(if small { 24.0 } else { 34.0 }), c.dim);
        }
    }
    if !k.badge.is_empty() {
        let g = p.layout_no_wrap(k.badge, FontId::proportional(11.0), Color32::WHITE);
        let b = Rect::from_min_size(a.right_bottom() - g.size() - vec2(12.0, 8.0), g.size() + vec2(8.0, 4.0));
        p.rect_filled(b, 4, Color32::from_black_alpha(170));
        p.galley(b.min + vec2(4.0, 2.0), g, Color32::WHITE);
    }
    if resp.has_focus() {
        p.rect_stroke(r, 10, egui::Stroke::new(1.5, c.accent), egui::StrokeKind::Inside);
    }
    let name = |ui: &mut egui::Ui| {
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add_space(if small { 6.0 } else { 0.0 });
            ui.add(egui::Label::new(bold(k.name).size(if small { 14.5 } else { 13.5 })).truncate().selectable(false));
            ui.add(egui::Label::new(RichText::new(&k.about).color(c.dim).small()).truncate().selectable(false));
        });
    };
    if small {
        let text = Rect::from_min_max(pos2(a.right() + 12.0, r.top() + 8.0), r.max - vec2(8.0, 8.0));
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(text).layout(egui::Layout::right_to_left(egui::Align::Center)));
        ui.spacing_mut().item_spacing.x = 8.0;
        tools(ui);
        name(ui);
    } else {
        // Di komputer tombolnya berada di atas sampul.
        let top = Rect::from_min_size(a.min + vec2(6.0, 6.0), vec2(a.width() - 12.0, 26.0));
        let bar = &mut ui.new_child(egui::UiBuilder::new().max_rect(top).layout(egui::Layout::right_to_left(egui::Align::Center)));
        bar.spacing_mut().item_spacing.x = 5.0;
        tools(bar);
        name(&mut ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left() + 4.0, a.bottom() + 5.0), r.max - vec2(4.0, 0.0)))));
    }
    resp.clicked()
}
/// Susun kartu dalam kisi di komputer atau daftar di HP.
pub(crate) fn grid<T>(ui: &mut egui::Ui, small: bool, items: &[T], mut each: impl FnMut(&mut egui::Ui, f32, &T)) {
    let gap = if small { 8.0 } else { 14.0 };
    ui.spacing_mut().item_spacing = vec2(gap, gap);
    let all = ui.available_width() - 6.0;
    let n = if small { 1 } else { ((all + gap) / (164.0 + gap)).floor().max(1.0) as usize };
    let w = (all - gap * (n as f32 - 1.0)) / n as f32;
    for row in items.chunks(n) {
        ui.horizontal(|ui| row.iter().for_each(|i| each(ui, w, i)));
    }
}

impl App {
    pub(crate) fn cover(&mut self, ctx: &egui::Context, p: PathBuf) -> Option<TextureHandle> {
        self.covers.get(ctx, p)
    }
    /// Sampul dibuat di latar, satu per satu, hanya untuk proyek yang belum punya.
    fn next_cover(&mut self) {
        if self.covers.busy || self.in_project || self.export.running() {
            return;
        }
        let e = self.entries.iter().find(|e| e.clips > 0 && !self.covers.tried.contains(&e.id) && !cover_path(&self.data, &e.id).exists());
        let Some(id) = e.map(|e| e.id.clone()) else { return };
        if let Ok(p) = self.store.load(&id) {
            self.draw_cover(Arc::new(p), false);
        } else {
            self.covers.tried.insert(id);
        }
    }
    /// `full`: gambar persis seperti hasil ekspor; medianya harus sudah terbuka.
    pub(crate) fn draw_cover(&mut self, p: Arc<Project>, full: bool) {
        if p.duration() == 0 || self.covers.busy {
            return;
        }
        self.covers.tried.insert(p.id.clone());
        self.covers.busy = true;
        let (lib, tx, out) = (self.lib.clone(), self.tx.clone(), cover_path(&self.data, &p.id));
        std::thread::spawn(move || {
            // Tanpa sampul, kartunya memakai ikon; itu bukan galat bagi pengguna.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| if full { make_cover(&p, &lib, &out) } else { quick_cover(&p, &out) }));
            let _ = tx.send(Msg::Cover(true));
            lib.ping();
        });
    }
    pub(crate) fn covered(&mut self, made: bool) {
        self.covers.busy &= !made;
        self.covers.clear();
    }

    pub(crate) fn home(&mut self, ui: &mut egui::Ui) {
        self.next_cover();
        let c = pal(ui.ctx());
        let small = self.small;
        let shelf = self.awan.shelf;
        if small {
            ponsel::touch(ui);
            egui::Panel::bottom("beranda-menu").exact_size(60.0).show_separator_line(false).frame(egui::Frame::new().fill(c.panel)).show(ui, |ui| self.home_tabs(ui));
            #[cfg(target_os = "android")]
            self.bars(shelf == Shelf::Here || self.settings.theme != "light");
            if shelf == Shelf::Here {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.front_phone(ui));
                return;
            }
        } else {
            self.backdrop(ui);
            egui::Panel::left("beranda-samping").exact_size(204.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().inner_margin(12)).show(ui, |ui| self.home_side(ui));
        }
        self.home_top(ui);
        let frame = egui::Frame::new().inner_margin(egui::Margin { left: if small { 14 } else { 22 }, right: if small { 14 } else { 16 }, top: if small { 12 } else { 2 }, bottom: 8 });
        egui::CentralPanel::default().frame(if small { frame.fill(c.bg) } else { frame }).show(ui, |ui| match shelf {
            Shelf::Here => self.front(ui),
            Shelf::All => {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.project_list(ui));
            }
            Shelf::Lab => self.lab_shelf(ui),
            Shelf::Cloud => self.cloud_shelf(ui),
            Shelf::Trash => self.trash_shelf(ui),
            Shelf::Me => self.me_shelf(ui),
        });
    }
    /// Ikon bilah status HP: terang di atas gambar malam dan tema gelap.
    #[cfg(target_os = "android")]
    pub(crate) fn bars(&mut self, light_icons: bool) {
        if self.light_icons != Some(light_icons) {
            self.light_icons = Some(light_icons);
            crate::sistem::light_bars(!light_icons);
        }
    }

    fn home_top(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let small = self.small;
        let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(if small { 14 } else { 22 }, 6));
        egui::Panel::top("beranda-atas").exact_size(if small { 52.0 } else { 42.0 }).show_separator_line(false).frame(if small { frame.fill(c.panel) } else { frame }).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if small {
                    ui.add(egui::Image::new((self.logo.id(), vec2(28.0, 28.0))));
                    ui.label(bold("CanCut").size(17.0));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if small {
                        self.gear(ui);
                        self.update_pill(ui);
                        self.job_status(ui);
                    } else {
                        self.home_icons(ui);
                    }
                });
            });
        });
    }

    pub(crate) fn go(&mut self, s: Shelf) {
        self.awan.shelf = s;
        self.search.clear();
        if s == Shelf::Trash {
            self.trash = self.store.trash();
        }
        if s == Shelf::Cloud {
            self.cloud_list();
        }
    }
    pub(crate) fn open_entry(&mut self, id: &str) {
        match self.store.load(id) {
            Ok(p) => self.open(p),
            Err(x) => self.fail(format!("{x:#}")),
        }
    }

    /// Judul "Proyek", tombolnya, dan semua kartu proyek.
    pub(crate) fn project_list(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let small = self.small;
        ui.horizontal(|ui| {
            ui.label(bold(self.t(S::Projects)).size(if small { 17.0 } else { 15.0 }));
            ui.label(RichText::new(self.entries.len().to_string()).color(c.dim));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !small {
                    if ui.button(format!("{} {}", ic::CLOUD, self.t(S::Cloud))).on_hover_text(self.t(S::CloudProjects)).clicked() {
                        self.go(Shelf::Cloud);
                    }
                    if ui.button(format!("{} {}", ic::TRASH, self.t(S::Trash))).clicked() {
                        self.go(Shelf::Trash);
                    }
                }
                if ui.button(format!("{} {}", ic::FOLDER_OPEN, if small { self.t(S::OpenProjectFileShort) } else { self.t(S::OpenProjectFile) })).clicked() {
                    self.ask(Want::Project);
                }
                if !small {
                    let list = self.settings.list_view;
                    let r = ui.button(if list { ic::SQUARES_FOUR } else { ic::LIST });
                    let l = if list { self.t(S::ShowGrid) } else { self.t(S::ShowList) };
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, l));
                    if r.on_hover_text(l).clicked() {
                        self.settings.list_view = !list;
                        self.save_settings();
                    }
                }
                if self.entries.len() > 6 || !self.search.is_empty() {
                    let w = ui.available_width().min(190.0) - 8.0;
                    let hint = self.t(S::SearchProjects);
                    let r = ui.add(egui::TextEdit::singleline(&mut self.search).desired_width(w).background_color(c.panel).hint_text(hint));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, self.t(S::SearchedName)));
                }
            });
        });
        if self.entries.is_empty() {
            ui.add_space(if small { 120.0 } else { 24.0 });
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(ic::FILM_SLATE).size(44.0).color(c.dim));
                ui.label(bold(self.t(S::NoProjectsYet)).size(15.0));
                ui.label(RichText::new(if small { self.t(S::NoProjectsSmall) } else { self.t(S::NoProjectsDesktop) }).color(c.dim));
            });
            return;
        }
        ui.add_space(2.0);
        let find = self.search.trim().to_lowercase();
        let entries: Vec<Entry> = self.entries.iter().filter(|e| find.is_empty() || e.name.to_lowercase().contains(&find)).cloned().collect();
        if entries.is_empty() {
            ui.label(RichText::new(self.t(S::NoProjectWithName)).color(c.dim));
        }
        let rows = small || self.settings.list_view;
        grid(ui, rows, &entries, |ui, w, e| {
            let k = Card { name: &e.name, about: self.tf2(S::ClipsCount, e.clips, ago(e.modified)), badge: clock(ticks(e.seconds)), cover: self.cover(ui.ctx(), cover_path(&self.data, &e.id)) };
            if card(ui, rows, w, k, |ui| self.project_tools(ui, e)) {
                self.open_entry(&e.id);
            }
        });
    }
    fn project_tools(&mut self, ui: &mut egui::Ui, e: &Entry) {
        let r = ui.menu_button(ic::DOTS_THREE, |ui| {
            if self.small {
                ponsel::touch(ui);
            }
            let item = |ui: &mut egui::Ui, icon: &str, l: &str| ui.button(format!("{icon}  {l}")).clicked();
            if item(ui, ic::PENCIL_SIMPLE, self.t(S::Rename)) {
                self.prompt = Some(Prompt::Rename(e.clone(), e.name.clone()));
            }
            if item(ui, ic::COPY, self.t(S::Duplicate)) {
                match self.store.duplicate(&e.id) {
                    Ok(id) => {
                        let _ = std::fs::copy(cover_path(&self.data, &e.id), cover_path(&self.data, &id));
                        self.entries = self.store.list();
                        self.covers.clear();
                        self.say(self.t(S::ProjectDuplicated));
                    }
                    Err(x) => self.fail(format!("{x:#}")),
                }
            }
            if item(ui, ic::TRASH, self.t(S::Delete)) {
                self.confirm_delete = Some(e.clone());
            }
        });
        r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, self.tf1(S::MenuWithName, e.name.clone())));
        self.upload_button(ui, &e.id);
    }

    fn trash_shelf(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let small = self.small;
        ui.horizontal(|ui| {
            ui.label(bold(self.t(S::Trash)).size(17.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.trash.is_empty() && ui.button(RichText::new(self.t(S::EmptyTrash)).color(c.danger)).clicked() {
                    self.prompt = Some(Prompt::Purge(None));
                }
            });
        });
        ui.label(RichText::new(self.t(S::TrashNote)).color(c.dim));
        ui.add_space(4.0);
        if self.trash.is_empty() {
            ui.add_space(ui.available_height() * 0.25);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(ic::TRASH).size(56.0).color(c.dim));
                ui.label(bold(self.t(S::TrashEmpty)).size(16.0));
            });
            return;
        }
        let trash = self.trash.clone();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            grid(ui, small, &trash, |ui, w, e| {
                let k = Card { name: &e.name, about: self.tf1(S::DeletedAgo, ago(e.modified)), badge: clock(ticks(e.seconds)), cover: self.cover(ui.ctx(), cover_path(&self.data, &e.id)) };
                card(ui, small, w, k, |ui| {
                    let r = ui.button(ic::X);
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, self.tf1(S::DeletePermanentlyWithName, e.name.clone())));
                    if r.on_hover_text(self.t(S::DeletePermanently)).clicked() {
                        self.prompt = Some(Prompt::Purge(Some(e.clone())));
                    }
                    if ui.button(self.t(S::Restore)).clicked() {
                        match self.store.restore(&e.id) {
                            Ok(()) => self.say(self.tf1(S::Restored, e.name.clone())),
                            Err(x) => self.fail(format!("{x:#}")),
                        }
                        self.entries = self.store.list();
                        self.trash = self.store.trash();
                    }
                });
            });
        });
    }

    /// Halaman "Saya" di HP.
    fn me_shelf(&mut self, ui: &mut egui::Ui) {
        self.account_card(ui);
        ui.add_space(10.0);
        let c = pal(ui.ctx());
        for (icon, l, what) in [(ic::CLOUD, self.t(S::Cloud), Shelf::Cloud), (ic::TRASH, self.t(S::Trash), Shelf::Trash), (ic::GEAR, self.t(S::AppSettings), Shelf::Me)] {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, l));
            ui.painter().rect_filled(r, 10, if resp.hovered() { c.raised } else { c.panel });
            ui.painter().text(r.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, icon, FontId::proportional(20.0), c.text);
            ui.painter().text(r.left_center() + vec2(48.0, 0.0), Align2::LEFT_CENTER, l, FontId::proportional(15.0), c.text);
            ui.painter().text(r.right_center() - vec2(16.0, 0.0), Align2::RIGHT_CENTER, ic::CARET_RIGHT, FontId::proportional(16.0), c.dim);
            if resp.clicked() {
                if what == Shelf::Me { self.show_settings = true } else { self.go(what) }
            }
        }
    }

    pub(crate) fn home_prompts(&mut self, ctx: &egui::Context) {
        if let Some(e) = self.confirm_delete.clone() {
            modal(ctx, "hapus").show(ctx, |ui| {
                fit(ui, 380.0);
                ui.heading(self.t(S::DeleteProject));
                ui.label(self.tf1(S::MovedToTrash, e.name.clone()));
                ui.horizontal(|ui| {
                    if ui.button(RichText::new(self.t(S::Delete)).color(pal(ui.ctx()).danger)).clicked() {
                        if let Err(x) = self.store.delete(&e.id) {
                            self.fail(format!("{x:#}"));
                        }
                        self.entries = self.store.list();
                        self.confirm_delete = None;
                    }
                    if ui.button(self.t(S::Cancel)).clicked() {
                        self.confirm_delete = None;
                    }
                });
            });
        }
        let Some(mut p) = self.prompt.take() else { return };
        let r = modal(ctx, "beranda-tanya").show(ctx, |ui| {
            fit(ui, 380.0);
            let c = pal(ui.ctx());
            let mut yes = false;
            match &mut p {
                Prompt::Rename(_, name) => {
                    ui.heading(self.t(S::RenameProject));
                    let r = ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY).char_limit(120));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, self.t(S::NewName)));
                    yes = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                }
                Prompt::Purge(e) => {
                    ui.heading(if e.is_some() { self.t(S::DeletePermanentlyConfirm) } else { self.t(S::EmptyTrashConfirm) });
                    let what = e.as_ref().map_or(self.tf1(S::ProjectsCountPurge, self.trash.len()), |e| format!("\"{}\"", e.name));
                    ui.label(self.tf2(S::PurgeWarning, what, PERANGKAT));
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let (l, on, col) = match &p {
                    Prompt::Rename(_, n) => (self.t(S::Save), !n.trim().is_empty(), c.text),
                    Prompt::Purge(_) => (self.t(S::DeletePermanentlyButton), true, c.danger),
                };
                yes = (yes && on) || ui.add_enabled(on, egui::Button::new(RichText::new(l).color(col))).clicked();
                (yes, ui.button(self.t(S::Cancel)).clicked())
            })
            .inner
        });
        if !r.inner.0 {
            if !r.inner.1 && !r.should_close() {
                self.prompt = Some(p);
            }
            return;
        }
        let done = match p {
            Prompt::Rename(e, name) => self.store.rename(&e.id, name.trim()),
            Prompt::Purge(e) => e.map_or_else(|| self.trash.clone(), |e| vec![e]).iter().try_for_each(|e| {
                let _ = std::fs::remove_file(cover_path(&self.data, &e.id));
                self.store.purge(&e.id)
            }),
        };
        self.sweep();
        if let Err(e) = done {
            self.fail(format!("{e:#}"));
        }
        self.entries = self.store.list();
        self.trash = self.store.trash();
    }
    /// Tombol kembali HP di beranda; benar bila ada yang ditutup.
    pub(crate) fn home_back(&mut self) -> bool {
        if self.prompt.take().is_some() {
            return true;
        }
        let to = match self.awan.shelf {
            Shelf::Here => return false,
            Shelf::Trash if self.small => Shelf::Me,
            _ => Shelf::Here,
        };
        self.go(to);
        true
    }
}
