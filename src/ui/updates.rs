//! Pembaruan otomatis di layar: cek dan unduh di latar, lalu tawarkan pemasangan.
//! CanCut Windows dan HP memperbarui dirinya masing-masing dari alamat yang sama.
use super::theme::{bold, fit, modal, pal};
use super::{App, Msg};
use crate::sistem::{PASANG_SENDIRI, PONSEL};
use crate::update::{self, Device, Release, Updater, VERSION};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ic;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Release as Done;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(6 * 3600);

#[derive(Clone)]
pub(crate) enum Stage {
    Idle,
    Checking,
    Downloading(String),
    Ready(Release, PathBuf),
    Latest,
    Failed(String),
}
pub(crate) struct Updates {
    pub stage: Stage,
    pub open: bool,
    key: Vec<u8>,
    next: Instant,
}
impl Updates {
    pub fn new(key: Vec<u8>) -> Updates {
        Updates { stage: Stage::Idle, open: false, key, next: Instant::now() }
    }
}

impl App {
    fn update_address(&self) -> String {
        let a = self.settings.update_url.trim();
        if a.is_empty() { update::default_address().into() } else { a.into() }
    }
    /// Dipanggil tiap frame; bekerja hanya saat waktunya tiba dan ada tempat untuk bertanya.
    pub(crate) fn auto_update(&mut self) {
        if self.settings.auto_update && Instant::now() >= self.updates.next && !self.update_address().is_empty() {
            self.check_update();
        }
    }
    pub(crate) fn check_update(&mut self) {
        self.updates.next = Instant::now() + EVERY;
        if matches!(self.updates.stage, Stage::Checking | Stage::Downloading(_) | Stage::Ready(..)) {
            return;
        }
        self.updates.stage = Stage::Checking;
        let u = Updater { device: Device::HERE, address: self.update_address(), key: self.updates.key.clone(), current: VERSION.into(), dir: self.lib.dir.join("pembaruan") };
        let (tx, lib) = (self.tx.clone(), self.lib.clone());
        std::thread::spawn(move || {
            let r = (|| {
                let Some(r) = u.check()? else {
                    u.clear();
                    return Ok(None);
                };
                let _ = tx.send(Msg::Updating(r.version.clone()));
                let job = lib.track_job(format!("Mengunduh CanCut {}", r.version));
                lib.ping();
                let f = u.fetch(&r, &|| job.cancelled(), &|p| job.set(p));
                job.finished.store(true, Done);
                Ok(Some((r, f?)))
            })();
            let _ = tx.send(Msg::Updated(r.map_err(|e: anyhow::Error| format!("{e:#}"))));
            lib.ping();
        });
    }
    /// Versi yang sudah diunduh dipasang saat CanCut ditutup, kecuali pembaruan otomatis dimatikan
    /// atau pemasangannya baru saja dimulai dari tombol.
    pub(crate) fn update_on_exit(&mut self) {
        if let (Stage::Ready(r, p), true) = (&self.updates.stage, self.settings.auto_update) {
            // Gagal di sini tidak merugikan: versi lama tetap utuh dan dicoba lagi lain kali.
            let _ = update::install_on_exit(p, r);
        }
    }
    pub(crate) fn updated(&mut self, r: Result<Option<(Release, PathBuf)>, String>) {
        self.updates.stage = match r {
            Ok(Some((r, p))) => {
                // Di HP langsung ditawarkan, kecuali sedang mengedit.
                self.updates.open |= PONSEL && !self.in_project;
                Stage::Ready(r, p)
            }
            Ok(None) => Stage::Latest,
            Err(e) => Stage::Failed(e),
        };
    }
    /// Tombol kecil di bilah atas saat versi baru sudah siap dipasang.
    pub(crate) fn update_pill(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        if let Stage::Ready(r, _) = &self.updates.stage {
            let t = if self.small { format!("{} {}", ic::DOWNLOAD_SIMPLE, r.version) } else { format!("{} Versi {} siap", ic::DOWNLOAD_SIMPLE, r.version) };
            if ui.add(egui::Button::new(RichText::new(t).color(c.accent)).stroke(egui::Stroke::new(1.0, c.accent))).clicked() {
                self.updates.open = true;
            }
        }
    }
    pub(crate) fn update_settings(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label(bold("Pembaruan"));
        let busy = matches!(self.updates.stage, Stage::Checking | Stage::Downloading(_));
        ui.horizontal_wrapped(|ui| {
            ui.label("Alamat");
            let hint = if update::default_address().is_empty() { "https://github.com/NAMA/PROYEK" } else { update::default_address() };
            let r = ui.add(egui::TextEdit::singleline(&mut self.settings.update_url).desired_width(270f32.min(ui.available_width() - 12.0)).hint_text(hint));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Alamat pembaruan"));
            if r.changed() && matches!(self.updates.stage, Stage::Failed(_) | Stage::Latest) {
                self.updates.stage = Stage::Idle;
            }
            if r.lost_focus() {
                self.save_settings();
            }
            let can = !self.update_address().is_empty();
            if ui.add_enabled(!busy && can, egui::Button::new("Cek sekarang")).on_disabled_hover_text(if busy { "Sedang berjalan" } else { "Isi alamat pembaruan dulu" }).clicked() {
                self.save_settings();
                self.check_update();
            }
        });
        if ui.checkbox(&mut self.settings.auto_update, if !PASANG_SENDIRI { "Cek dan unduh versi baru otomatis" } else { "Perbarui otomatis (dipasang saat CanCut ditutup)" }).changed() {
            self.save_settings();
        }
        let (t, col) = match &self.updates.stage {
            _ if self.update_address().is_empty() => ("Belum aktif: isi alamat tempat versi baru CanCut disimpan.".into(), c.dim),
            Stage::Idle => ("Belum dicek.".into(), c.dim),
            Stage::Checking => ("Mengecek versi baru…".into(), c.dim),
            Stage::Downloading(v) => (format!("Mengunduh versi {v}…"), c.dim),
            Stage::Latest => (format!("CanCut {VERSION} adalah versi terbaru."), c.ok),
            Stage::Failed(e) => (e.clone(), c.danger),
            Stage::Ready(r, _) => (format!("Versi {} sudah diunduh.", r.version), c.ok),
        };
        ui.horizontal(|ui| {
            if matches!(self.updates.stage, Stage::Ready(..)) && ui.button("Lihat").clicked() {
                self.updates.open = true;
                self.show_settings = false;
            }
            ui.add(egui::Label::new(RichText::new(t).color(col)).wrap());
        });
    }
    pub(crate) fn update_dialog(&mut self, ctx: &egui::Context) {
        let Stage::Ready(r, path) = self.updates.stage.clone() else { return };
        if !self.updates.open {
            return;
        }
        let c = pal(ctx);
        let mut go = false;
        let m = modal(ctx, "pembaruan").show(ctx, |ui| {
            fit(ui, 440.0);
            ui.heading(format!("CanCut {} siap dipasang", r.version));
            ui.label(RichText::new(format!("Versi sekarang {VERSION}. Proyek dan pengaturan tetap tersimpan.")).color(c.dim));
            if !r.notes.is_empty() {
                ui.add_space(4.0);
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| ui.label(&r.notes));
            }
            if PASANG_SENDIRI && self.settings.auto_update {
                ui.label(RichText::new("Bila memilih Nanti, versi ini dipasang saat CanCut ditutup.").color(c.dim).small());
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                go = ui.add(egui::Button::new(bold(if PONSEL { "Pasang" } else if PASANG_SENDIRI { "Pasang dan buka ulang" } else { "Buka installer" }).color(c.on_accent)).fill(c.accent)).clicked();
                ui.button("Nanti").clicked()
            })
            .inner
        });
        if m.inner || m.should_close() {
            self.updates.open = false;
        }
        if go && self.export.running() {
            self.fail("Ekspor masih berjalan. Tunggu selesai, lalu pasang pembaruan.");
        } else if go {
            self.updates.open = false;
            // Android mengganti aplikasinya tanpa menunggu, jadi proyek disimpan lebih dulu.
            if self.in_project {
                self.store.save(self.p.clone());
                self.store.flush();
            }
            match update::install(&path, &r) {
                Ok(true) => {
                    self.updates.stage = Stage::Idle;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Ok(false) => self.say(if PONSEL { "CanCut menutup sebentar saat versi baru dipasang, lalu bisa dibuka lagi. Bila Android bertanya, setujui pemasangannya." } else { "Installer dibuka. Ikuti langkahnya untuk memasang versi baru." }),
                Err(e) => {
                    if !path.exists() {
                        self.updates.stage = Stage::Idle;
                    }
                    self.fail(format!("{e:#}"));
                }
            }
        }
    }
}
