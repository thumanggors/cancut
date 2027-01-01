//! Tampilan Templat gaya CapCut: jelajahi, isi slot media, ubah teks, dan simpan proyek jadi templat.
use super::theme::{bold, modal, pal};
use super::{App, Msg, Want};
use crate::model::{Media, secs};
use crate::store;
use crate::templat::{Template, TemplateCategory, TemplateStore};
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, vec2};
use egui_phosphor::regular as ic;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) struct ActiveTemplate {
    pub tpl: Template,
    pub project_name: String,
    /// File pilihan pengguna per slot (`None` = belum dipilih).
    pub files: Vec<Option<PathBuf>>,
    /// Teks yang diubah pengguna berdasarkan `clip_id`.
    pub texts: HashMap<u64, String>,
    pub busy: bool,
}

pub(crate) struct SaveTemplate {
    pub name: String,
    pub category: TemplateCategory,
    pub description: String,
}

pub(crate) struct TemplateUi {
    pub store: TemplateStore,
    pub category: Option<TemplateCategory>,
    pub templates: Vec<Template>,
    pub active: Option<ActiveTemplate>,
    pub saving: Option<SaveTemplate>,
}

impl TemplateUi {
    pub fn new(data_dir: &Path) -> Self {
        let store = TemplateStore::new(data_dir);
        let templates = store.list_all();
        Self { store, category: None, templates, active: None, saving: None }
    }

    pub fn reload(&mut self) {
        self.templates = self.store.list_all();
    }
}

fn color_u32(v: u32) -> Color32 {
    Color32::from_rgb(((v >> 16) & 255) as u8, ((v >> 8) & 255) as u8, (v & 255) as u8)
}

impl App {
    pub(crate) fn open_template_picker(&mut self, tpl: Template) {
        let files = vec![None; tpl.slots.len()];
        let texts = tpl.texts.iter().map(|t| (t.clip_id, t.default_text.clone())).collect();
        let project_name = tpl.name.clone();
        self.templat.active = Some(ActiveTemplate { tpl, project_name, files, texts, busy: false });
    }

    pub(crate) fn open_save_template(&mut self) {
        self.templat.saving = Some(SaveTemplate {
            name: self.p.name.clone(),
            category: TemplateCategory::Kustom,
            description: String::new(),
        });
    }

    pub(crate) fn set_template_slot(&mut self, idx: usize, file: PathBuf) {
        if let Some(a) = &mut self.templat.active
            && idx < a.files.len()
        {
            a.files[idx] = Some(file);
        }
    }

    pub(crate) fn fill_template_slots(&mut self, files: Vec<PathBuf>) {
        if let Some(a) = &mut self.templat.active {
            for (i, slot) in a.files.iter_mut().enumerate() {
                if let Some(f) = files.get(i) {
                    *slot = Some(f.clone());
                } else if !files.is_empty() && slot.is_none() {
                    *slot = Some(files[i % files.len()].clone());
                }
            }
        }
    }

    /// Rak Templat di beranda (Windows, Linux, dan Android).
    pub(crate) fn template_shelf(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let small = self.small;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let w = ui.available_width() - 6.0;
            ui.horizontal_wrapped(|ui| {
                ui.label(bold("Templat").size(18.0));
                ui.label(RichText::new("Pilih gaya, isi klip Anda, langsung jadi.").color(c.dim));
            });
            ui.add_space(6.0);

            // Bilah kategori
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(self.templat.category.is_none(), "Semua").clicked() {
                    self.templat.category = None;
                }
                for &cat in TemplateCategory::ALL {
                    if ui.selectable_label(self.templat.category == Some(cat), cat.label()).clicked() {
                        self.templat.category = Some(cat);
                    }
                }
            });
            ui.add_space(10.0);

            let filtered: Vec<Template> = self
                .templat
                .templates
                .iter()
                .filter(|t| self.templat.category.is_none_or(|cat| t.category == cat))
                .cloned()
                .collect();

            if filtered.is_empty() {
                ui.add_space(20.0);
                ui.label(RichText::new("Belum ada templat di kategori ini. Buka proyek lalu pilih Menu > Simpan sebagai templat.").color(c.dim));
                return;
            }

            let cols = if small { 2 } else { ((w + 14.0) / 250.0).floor().max(1.0) as usize };
            let gap = if small { 10.0 } else { 14.0 };
            let card_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
            let card_h = if small { 176.0 } else { 188.0 };

            let mut open_tpl = None;
            let mut delete_id = None;

            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for row in filtered.chunks(cols) {
                ui.horizontal(|ui| {
                    for tpl in row {
                        let (r, resp) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        let p = ui.painter();
                        p.rect_filled(r, 10, if resp.hovered() { c.raised } else { c.panel });

                        // Header gradien dua warna
                        let head = Rect::from_min_size(r.min, vec2(card_w, 84.0));
                        let mut mesh = egui::Mesh::default();
                        let ca = color_u32(tpl.accent[0]);
                        let cb = color_u32(tpl.accent[1]);
                        for (pos, col) in [(head.left_top(), ca), (head.right_top(), cb), (head.right_bottom(), cb), (head.left_bottom(), ca)] {
                            mesh.colored_vertex(pos, col);
                        }
                        mesh.add_triangle(0, 1, 2);
                        mesh.add_triangle(0, 2, 3);
                        p.add(mesh);

                        // Lencana rasio & durasi
                        let badge = format!("{} · {:.1}d · {} klip", tpl.ratio.label(), secs(tpl.total_duration()), tpl.slots.len());
                        let bg = Rect::from_min_size(head.min + vec2(8.0, 8.0), vec2((card_w - 16.0).min(170.0), 22.0));
                        p.rect_filled(bg, 6, Color32::from_black_alpha(130));
                        p.text(bg.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, badge, FontId::proportional(11.0), Color32::WHITE);

                        p.text(head.right_bottom() - vec2(12.0, 12.0), Align2::RIGHT_BOTTOM, ic::FILM_SLATE, FontId::proportional(24.0), Color32::from_white_alpha(200));

                        // Judul & deskripsi
                        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(head.left_bottom() + vec2(10.0, 8.0), r.max - vec2(10.0, 8.0))));
                        body.horizontal(|ui| {
                            ui.add(egui::Label::new(bold(&tpl.name).size(14.0)).truncate().selectable(false));
                            if !tpl.builtin {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button(ic::TRASH).on_hover_text("Hapus templat").clicked() {
                                        delete_id = Some(tpl.id.clone());
                                    }
                                });
                            }
                        });
                        body.add(egui::Label::new(RichText::new(&tpl.description).color(c.dim).small()).wrap().selectable(false));

                        if resp.clicked() {
                            open_tpl = Some(tpl.clone());
                        }
                    }
                });
            }

            if let Some(id) = delete_id {
                match self.templat.store.delete(&id) {
                    Ok(()) => {
                        self.templat.reload();
                        self.say("Templat dihapus");
                    }
                    Err(e) => self.fail(format!("{e:#}")),
                }
            }
            if let Some(tpl) = open_tpl {
                self.open_template_picker(tpl);
            }
        });
    }

    /// Dialog pakai templat & simpan sebagai templat.
    pub(crate) fn template_modals(&mut self, ctx: &egui::Context) {
        let mut launch_job: Option<(Template, String, Vec<PathBuf>, HashMap<u64, String>)> = None;
        let mut ask_want: Option<Want> = None;
        let mut close_active = false;

        if let Some(a) = &mut self.templat.active {
            let title = format!("Pakai templat: {}", a.tpl.name);
            let r = modal(ctx, "pakai-templat").show(ctx, |ui| {
                ui.set_width(520f32.min(ctx.content_rect().width() - 40.0));
                ui.label(bold(&title).size(16.0));
                ui.add_space(4.0);
                let c = pal(ui.ctx());
                ui.label(RichText::new(&a.tpl.description).color(c.dim));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Nama proyek:");
                    ui.text_edit_singleline(&mut a.project_name);
                });
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.label(bold(&format!("Slot media ({})", a.tpl.slots.len())));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(format!("{} Pilih sekaligus…", ic::IMAGES)).clicked() {
                            ask_want = Some(Want::TemplateBatch);
                        }
                    });
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical().max_height(210.0).show(ui, |ui| {
                    for (i, slot) in a.tpl.slots.iter().enumerate() {
                        ui.push_id(i, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(bold(&slot.label));
                                ui.label(RichText::new(format!("{:.1}d · {}", secs(slot.duration), slot.kind.label())).color(c.dim).small());
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button("Pilih…").clicked() {
                                        ask_want = Some(Want::TemplateSlot(i));
                                    }
                                    if let Some(p) = &a.files[i] {
                                        let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("dipilih");
                                        ui.add(egui::Label::new(RichText::new(fname).color(c.ok).small()).truncate());
                                    } else {
                                        ui.label(RichText::new("Belum dipilih").color(c.dim).small());
                                    }
                                });
                            });
                        });
                    }
                });

                if !a.tpl.texts.is_empty() {
                    ui.add_space(8.0);
                    ui.label(bold("Teks templat"));
                    for ts in &a.tpl.texts {
                        ui.horizontal(|ui| {
                            ui.label(&ts.label);
                            let val = a.texts.entry(ts.clip_id).or_insert_with(|| ts.default_text.clone());
                            ui.text_edit_singleline(val);
                        });
                    }
                }

                ui.add_space(10.0);
                let chosen: Vec<PathBuf> = a.files.iter().filter_map(|f| f.clone()).collect();
                let ready = !chosen.is_empty() && !a.busy;
                ui.horizontal(|ui| {
                    if ui.add_enabled(ready, egui::Button::new(bold("Buat Proyek").color(c.on_accent)).fill(c.accent)).clicked() {
                        a.busy = true;
                        launch_job = Some((a.tpl.clone(), a.project_name.clone(), chosen, a.texts.clone()));
                    }
                    if ui.button("Batal").clicked() {
                        close_active = true;
                    }
                    if a.busy {
                        ui.spinner();
                        ui.label("Menyiapkan media…");
                    }
                });
            });
            if r.should_close() || close_active {
                self.templat.active = None;
            }
        }

        if let Some(w) = ask_want {
            self.ask(w);
        }

        if let Some((tpl, name, paths, texts)) = launch_job {
            let tx = self.tx.clone();
            let lib = self.lib.clone();
            std::thread::spawn(move || {
                let res = (|| -> anyhow::Result<crate::model::Project> {
                    let mut probed: Vec<Media> = Vec::with_capacity(paths.len());
                    for p in &paths {
                        probed.push(crate::media::probe(p)?);
                    }
                    tpl.instantiate(&store::new_id(), &name, &probed, &texts)
                })()
                .map_err(|e| format!("{e:#}"));
                let _ = tx.send(Msg::TemplateReady(res));
                lib.ping();
            });
        }

        // Modal Simpan sebagai Templat (dari dalam editor)
        let mut save_action: Option<(String, TemplateCategory, String)> = None;
        let mut close_save = false;
        if let Some(s) = &mut self.templat.saving {
            let r = modal(ctx, "simpan-templat").show(ctx, |ui| {
                ui.set_width(420f32.min(ctx.content_rect().width() - 40.0));
                ui.label(bold("Simpan sebagai templat").size(16.0));
                ui.add_space(4.0);
                let c = pal(ui.ctx());
                ui.label(RichText::new("Simpan susunan klip, efek, transisi, dan teks proyek ini agar bisa dipakai ulang dengan video lain.").color(c.dim));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Nama:");
                    ui.text_edit_singleline(&mut s.name);
                });
                ui.horizontal(|ui| {
                    ui.label("Kategori:");
                    egui::ComboBox::from_id_salt("tpl-cat").selected_text(s.category.label()).show_ui(ui, |ui| {
                        for &cat in TemplateCategory::ALL {
                            ui.selectable_value(&mut s.category, cat, cat.label());
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Deskripsi:");
                    ui.text_edit_singleline(&mut s.description);
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(bold("Simpan").color(c.on_accent)).fill(c.accent)).clicked() {
                        save_action = Some((s.name.clone(), s.category, s.description.clone()));
                        close_save = true;
                    }
                    if ui.button("Batal").clicked() {
                        close_save = true;
                    }
                });
            });
            if r.should_close() || close_save {
                self.templat.saving = None;
            }
        }
        if let Some((name, cat, desc)) = save_action {
            match Template::from_project(&self.p, &name, cat, &desc).and_then(|t| self.templat.store.save(&t)) {
                Ok(()) => {
                    self.templat.reload();
                    self.say("Templat berhasil disimpan");
                }
                Err(e) => self.fail(format!("{e:#}")),
            }
        }
    }
}
