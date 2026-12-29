//! Dialog ekspor dan pengaturan.
use super::shortcuts;
use super::App;
use super::theme::{bold, modal, pal};
use crate::export::{Codec, Engine, Progress, SIZES, Settings, canvas, engines, estimate_bytes, free_bytes, human, recommended_kbps, run, run_audio};
use crate::model::*;
use crate::ubah::Format;
use eframe::egui::{self, RichText, vec2};
use egui_phosphor::regular as ic;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Satu file yang sudah jadi.
#[derive(Clone)]
struct Out {
    path: String,
    about: String,
    notes: Vec<String>,
    video: bool,
}
/// File yang jadi, dan galat bila berhenti di tengah.
#[derive(Clone, Default)]
struct Outcome {
    done: Vec<Out>,
    error: Option<String>,
}
struct Running {
    progress: Arc<Progress>,
    started: Instant,
    result: Arc<Mutex<Option<Outcome>>>,
}
pub struct ExportUi {
    pub open: bool,
    pub short: u32,
    fps: u32,
    codec: Codec,
    engine: Option<Engine>,
    pub kbps: u32,
    custom: bool,
    /// Lokasi video; suara dan subtitle memakai nama yang sama dengan akhiran lain.
    pub path: PathBuf,
    mov: bool,
    video: bool,
    sound: Option<Format>,
    sound_kbps: u32,
    /// Akhiran file subtitle bila ikut diekspor.
    captions: Option<&'static str>,
    /// Encoder yang tersedia; diisi dari latar karena perlu dicoba dulu.
    found: Arc<Mutex<Option<[Vec<Engine>; 2]>>>,
    run: Option<Running>,
}
impl Default for ExportUi {
    fn default() -> Self {
        ExportUi { open: false, short: 1080, fps: 30, codec: Codec::H264, engine: None, kbps: 12000, custom: false, path: PathBuf::new(), mov: false, video: true, sound: None, sound_kbps: 256, captions: None, found: Default::default(), run: None }
    }
}
impl ExportUi {
    pub fn running(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.result.lock().unwrap().is_none())
    }
    fn settings(&self) -> Settings {
        Settings { path: self.path.clone(), short: self.short, fps: self.fps, codec: self.codec, video_kbps: self.kbps, audio_kbps: 256, engine: self.engine }
    }
    fn ext(&self) -> &'static str {
        if self.mov { "mov" } else { "mp4" }
    }
}

/// Tujuan berbagi: nama, halaman unggah, dan nama paket aplikasinya di Android.
const SHARE: [(&str, &str, &str); 6] = [
    ("TikTok", "https://www.tiktok.com/tiktokstudio/upload", "com.ss.android.ugc.trill,com.zhiliaoapp.musically"),
    ("TikTok Ads", "https://ads.tiktok.com/", ""),
    ("YouTube", "https://www.youtube.com/upload", "com.google.android.youtube"),
    ("Instagram Reels", "https://www.instagram.com/", "com.instagram.android"),
    ("Facebook", "https://www.facebook.com/reels/create", "com.facebook.katana"),
    ("WhatsApp", "https://web.whatsapp.com/", "com.whatsapp"),
];

pub(super) fn safe_name(s: &str) -> String {
    let v: String = s.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '-' } else { c }).collect();
    let v = v.trim().trim_end_matches('.').to_string();
    if v.is_empty() { "Video".into() } else { v }
}
/// Nama yang belum dipakai, supaya hasil lama tidak tertimpa diam-diam.
fn unique(dir: &std::path::Path, name: &str, ext: &str) -> PathBuf {
    let mut p = dir.join(format!("{name}.{ext}"));
    let mut i = 2;
    while p.exists() {
        p = dir.join(format!("{name} ({i}).{ext}"));
        i += 1;
    }
    p
}
/// File pendamping dengan nama yang sama dan akhiran lain.
fn beside(p: &std::path::Path, ext: &str) -> PathBuf {
    unique(p.parent().unwrap_or(p), &p.file_stem().unwrap_or_default().to_string_lossy(), ext)
}
/// Kerjakan pilihan satu per satu; yang cepat lebih dulu supaya sudah aman bila videonya dibatalkan.
fn produce(p: &Project, lib: &Arc<crate::media::Library>, s: Option<&Settings>, sound: Option<(PathBuf, Format, u32)>, captions: Option<PathBuf>, pr: &Progress, done: &mut Vec<Out>) -> anyhow::Result<()> {
    let small = |b: u64| if b < 1_000_000 { format!("{} KB", b.div_ceil(1000)) } else { human(b) };
    if let Some(f) = captions {
        std::fs::create_dir_all(f.parent().unwrap_or(&f))?;
        crate::takarir::save(p, &f)?;
        let about = format!("{} subtitle · {}", crate::takarir::count(p), small(f.metadata()?.len()));
        done.push(Out { path: crate::sistem::publish(&f)?, about, notes: vec![], video: false });
    }
    if let Some((f, format, kbps)) = sound {
        let r = run_audio(p, lib, &f, format, kbps, pr)?;
        done.push(Out { path: crate::sistem::publish(&f)?, about: format!("{} · {}", format.label(), small(r.bytes)), notes: r.notes, video: false });
    }
    if let Some(s) = s {
        let r = run(p, lib, s, pr)?;
        let about = format!("{}x{} · {} frame · {} · {} · {:.0} detik", r.size.0, r.size.1, r.frames, human(r.bytes), r.engine.label(), r.seconds);
        done.push(Out { path: crate::sistem::publish(&r.path)?, about, notes: r.notes, video: true });
    }
    Ok(())
}

impl App {
    pub(crate) fn open_export(&mut self) {
        if self.p.duration() == 0 {
            self.fail("Timeline masih kosong. Tambahkan klip dulu.");
            return;
        }
        self.player.pause();
        self.export.open = true;
        if !self.export.running() {
            self.export.run = None;
            self.export.fps = self.p.fps;
            let dir = if self.settings.export_dir.is_empty() { crate::sistem::video_dir() } else { PathBuf::from(&self.settings.export_dir) };
            self.export.path = unique(&dir, &safe_name(&self.p.name), self.export.ext());
        }
        let found = self.export.found.clone();
        let lib = self.lib.clone();
        std::thread::spawn(move || {
            let v = [engines(Codec::H264), engines(Codec::Hevc)];
            *found.lock().unwrap() = Some(v);
            lib.ping();
        });
    }

    pub(crate) fn export_dialog(&mut self, ctx: &egui::Context) {
        if !self.export.open {
            return;
        }
        let c = pal(ctx);
        let (mut close, mut still) = (false, false);
        let mut share = None;
        let count = crate::takarir::count(&self.p);
        modal(ctx, "ekspor").show(ctx, |ui| {
            super::theme::fit(ui, 480.0);
            ui.heading("Ekspor");
            let x = &mut self.export;
            if let Some(r) = &x.run {
                let res = r.result.lock().unwrap().clone();
                let Some(o) = res else {
                    let k = r.progress.fraction();
                    ui.label(r.progress.stage.lock().unwrap().clone());
                    ui.add(egui::ProgressBar::new(k).text(format!("{:.0}%", k * 100.0)));
                    let (d, t, e) = (r.progress.done.load(Relaxed), r.progress.total.load(Relaxed), r.started.elapsed().as_secs_f64());
                    if d > 10 && x.video {
                        let left = e / d as f64 * (t - d.min(t)) as f64;
                        ui.label(RichText::new(format!("{d} dari {t} frame · sisa sekitar {}", if left < 90.0 { format!("{left:.0} detik") } else { format!("{:.0} menit", left / 60.0) })).color(c.dim));
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Batalkan ekspor").clicked() {
                            r.progress.cancel.store(true, Relaxed);
                        }
                        if ui.button("Sembunyikan").on_hover_text("Ekspor tetap berjalan").clicked() {
                            close = true;
                        }
                    });
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
                    return;
                };
                for f in &o.done {
                    ui.label(bold(format!("{} {} siap", ic::CHECK_CIRCLE, if f.video { "Video" } else { "File" })).color(c.ok).size(16.0));
                    ui.label(&f.path);
                    ui.label(RichText::new(&f.about).color(c.dim));
                    for n in &f.notes {
                        ui.label(RichText::new(n).color(c.dim).small());
                    }
                }
                if let Some(e) = &o.error {
                    ui.label(RichText::new(format!("{} {e}", ic::WARNING)).color(c.danger));
                }
                let main = o.done.iter().find(|f| f.video).or(o.done.first()).cloned();
                if let Some(f) = main.as_ref().filter(|f| f.video) {
                    ui.separator();
                    ui.label(bold("Bagikan ke"));
                    ui.horizontal_wrapped(|ui| {
                        for (i, s) in SHARE.iter().enumerate() {
                            if ui.button(s.0).clicked() {
                                share = Some((i, f.path.clone()));
                            }
                        }
                    });
                    ui.label(RichText::new(if crate::sistem::PONSEL { "Aplikasinya terbuka dengan video ini." } else { "Halaman unggah terbuka di browser dan lokasi video disalin. Tempel di jendela pilih file." }).color(c.dim).small());
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if let Some(f) = &main {
                        if ui.add(egui::Button::new(bold(if crate::sistem::PONSEL { "Buka" } else { "Buka folder" }).color(c.on_accent)).fill(c.accent)).clicked() {
                            crate::sistem::reveal(&f.path);
                        }
                        #[cfg(target_os = "android")]
                        if ui.button("Aplikasi lain").clicked() {
                            crate::sistem::share(&f.path, "");
                        }
                    }
                    if o.error.is_some() && ui.button("Atur lagi").clicked() {
                        x.run = None;
                    }
                    if ui.button("Tutup").clicked() {
                        close = true;
                    }
                });
                return;
            }
            let before = (x.short, x.fps, x.codec);
            if count == 0 {
                x.captions = None;
            }
            // Tombolnya tetap terlihat; hanya pilihannya yang digulir di layar pendek.
            let tall = (ui.ctx().content_rect().height() - 230.0).max(120.0);
            egui::ScrollArea::vertical().max_height(tall).show(ui, |ui| {
                super::theme::reveal(ui);
                ui.checkbox(&mut x.video, bold("Ekspor video"));
                if x.video {
                    egui::Grid::new("atur-ekspor").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                        ui.label("Resolusi");
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for (s, l) in SIZES {
                                ui.selectable_value(&mut x.short, s, l);
                            }
                        });
                        ui.end_row();
                        ui.label("");
                        let (w, h) = canvas(&self.p, x.short);
                        ui.label(RichText::new(format!("{w} x {h} piksel{}", if x.short > 2160 { ". 8K perlu waktu lama dan perangkat kuat." } else { "" })).color(c.dim).small());
                        ui.end_row();
                        ui.label("FPS");
                        ui.horizontal(|ui| {
                            for f in FPS {
                                ui.selectable_value(&mut x.fps, f, f.to_string());
                            }
                        });
                        ui.end_row();
                        ui.label("Format");
                        ui.horizontal(|ui| {
                            let was = x.mov;
                            ui.selectable_value(&mut x.mov, false, "MP4").on_hover_text("Paling cocok untuk semua perangkat");
                            ui.selectable_value(&mut x.mov, true, "MOV").on_hover_text("Untuk aplikasi Apple");
                            if was != x.mov {
                                x.path = beside(&x.path, x.ext());
                            }
                        });
                        ui.end_row();
                        ui.label("Codec");
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut x.codec, Codec::H264, "H.264").on_hover_text("Paling cocok untuk semua perangkat");
                            ui.selectable_value(&mut x.codec, Codec::Hevc, "HEVC (H.265)").on_hover_text("File lebih kecil, butuh perangkat yang lebih baru");
                        });
                        ui.end_row();
                        ui.label("Pengolah");
                        let found = x.found.lock().unwrap().clone();
                        egui::ComboBox::from_id_salt("mesin").width(if self.small { 180.0 } else { 240.0 }).selected_text(x.engine.map_or("Otomatis (GPU dulu)", Engine::label)).show_ui(ui, |ui| {
                            ui.selectable_value(&mut x.engine, None, "Otomatis (GPU dulu)");
                            if let Some(f) = &found {
                                for e in &f[(x.codec == Codec::Hevc) as usize] {
                                    ui.selectable_value(&mut x.engine, Some(*e), e.label());
                                }
                            }
                        });
                        ui.end_row();
                        ui.label("Bitrate");
                        ui.horizontal(|ui| {
                            let mut m = x.kbps as f32 / 1000.0;
                            ui.spacing_mut().slider_width = if self.small { 100.0 } else { 170.0 };
                            if ui.add(egui::Slider::new(&mut m, 1.0..=240.0).logarithmic(true).suffix(" Mbps").max_decimals(1)).changed() {
                                x.kbps = (m * 1000.0) as u32;
                                x.custom = true;
                            }
                            if x.custom && ui.button("Sarankan").clicked() {
                                x.custom = false;
                            }
                        });
                        ui.end_row();
                    });
                }
                ui.separator();
                let mut on = x.sound.is_some();
                if ui.checkbox(&mut on, bold("Ekspor suara")).on_hover_text("File suara terpisah, tanpa gambar").changed() {
                    x.sound = on.then_some(Format::Mp3).filter(|f| crate::ubah::usable().contains(f)).or(on.then_some(Format::M4a));
                }
                if let Some(f) = &mut x.sound {
                    ui.horizontal_wrapped(|ui| {
                        for v in crate::ubah::usable().iter().filter(|v| !v.picture()) {
                            ui.selectable_value(f, *v, v.label());
                        }
                        if matches!(f, Format::Mp3 | Format::M4a) {
                            egui::ComboBox::from_id_salt("mutu-suara").width(90.0).selected_text(format!("{} kbps", x.sound_kbps)).show_ui(ui, |ui| {
                                for k in [128, 192, 256, 320] {
                                    ui.selectable_value(&mut x.sound_kbps, k, format!("{k} kbps"));
                                }
                            });
                        }
                    });
                }
                ui.separator();
                let mut on = x.captions.is_some();
                if ui.add_enabled(count > 0, egui::Checkbox::new(&mut on, bold("Ekspor subtitle"))).on_hover_text("File teks terpisah").on_disabled_hover_text("Belum ada subtitle di proyek ini").changed() {
                    x.captions = on.then_some("srt");
                }
                if let Some(f) = &mut x.captions {
                    ui.horizontal(|ui| {
                        ui.selectable_value(f, "srt", "SRT");
                        ui.selectable_value(f, "txt", "TXT");
                        ui.label(RichText::new(format!("{count} baris")).color(c.dim).small());
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Simpan ke");
                    if !crate::sistem::PONSEL
                        && ui.button("Pilih lokasi…").clicked()
                        && let Some(f) = crate::sistem::save_as(&x.path.file_name().unwrap_or_default().to_string_lossy(), "Video", x.ext(), x.path.parent())
                    {
                        x.path = f.with_extension(x.ext());
                        self.settings.export_dir = x.path.parent().map(|p| p.display().to_string()).unwrap_or_default();
                        let _ = self.store.save_settings(&self.settings);
                    }
                    ui.add(egui::Label::new(if crate::sistem::PONSEL { "Galeri dan folder Download/CanCut".into() } else { x.path.display().to_string() }).truncate());
                });
            });
            if !x.custom || before != (x.short, x.fps, x.codec) {
                x.kbps = recommended_kbps(x.short, x.fps, x.codec);
                x.custom = false;
            }
            let mut low = false;
            if x.video {
                let need = estimate_bytes(&x.settings(), secs(self.p.duration()));
                let free = free_bytes(&x.path);
                low = free.is_some_and(|f| f < need * if crate::sistem::PONSEL { 215 } else { 115 } / 100 + 50_000_000);
                ui.label(RichText::new(format!("Perkiraan ukuran {} · ruang kosong {} · tanpa watermark", human(need), free.map_or("tidak diketahui".into(), human))).color(if low { c.danger } else { c.dim }).small());
            }
            let any = x.video || x.sound.is_some() || x.captions.is_some();
            ui.horizontal(|ui| {
                if ui.add_enabled(any && !low, egui::Button::new(bold("Mulai ekspor").color(c.on_accent)).fill(c.accent).min_size(vec2(130.0, 32.0))).clicked() {
                    let (p, lib, s) = (self.p.clone(), self.lib.clone(), x.video.then(|| x.settings()));
                    let sound = x.sound.map(|f| (beside(&x.path, f.ext()), f, x.sound_kbps));
                    let captions = x.captions.map(|e| beside(&x.path, e));
                    let r = Running { progress: Default::default(), started: Instant::now(), result: Default::default() };
                    let (pr, res) = (r.progress.clone(), r.result.clone());
                    x.run = Some(r);
                    std::thread::spawn(move || {
                        crate::sistem::busy(true);
                        let mut done = vec![];
                        let v = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| produce(&p, &lib, s.as_ref(), sound, captions, &pr, &mut done))).unwrap_or_else(|_| Err(anyhow::anyhow!("Terjadi galat di dalam program")));
                        crate::sistem::busy(false);
                        *res.lock().unwrap() = Some(Outcome { done, error: v.err().map(|e| format!("{e:#}")) });
                        lib.ping();
                    });
                }
                if ui.add(egui::Button::new("Batal").min_size(vec2(70.0, 32.0))).clicked() {
                    close = true;
                }
                still = ui.button(format!("{} Gambar", ic::IMAGE)).on_hover_text("Simpan gambar di garis putar, format PNG").clicked();
            });
        });
        if let Some((i, path)) = share {
            self.share_to(ctx, i, &path);
        }
        if still {
            self.save_still();
        }
        if close || still {
            self.export.open = false;
        }
    }
    /// Android: langsung ke aplikasinya. Windows: halaman unggah, dengan lokasi video siap ditempel.
    fn share_to(&mut self, ctx: &egui::Context, i: usize, path: &str) {
        let (name, url, app) = SHARE[i];
        #[cfg(target_os = "android")]
        if !app.is_empty() {
            crate::sistem::share(path, app);
            return;
        }
        let _ = app;
        ctx.copy_text(path.into());
        match crate::sistem::browse(url) {
            Ok(()) => self.say(format!("{name} dibuka. Lokasi video sudah disalin.")),
            Err(e) => self.fail(format!("{e:#}")),
        }
    }

    pub(crate) fn settings_dialog(&mut self, ctx: &egui::Context) {
        let c = pal(ctx);
        if self.show_licenses {
            let r = modal(ctx, "lisensi").show(ctx, |ui| {
                super::theme::fit(ui, 640.0);
                ui.heading("Lisensi komponen");
                egui::ScrollArea::vertical().max_height(420.0).auto_shrink(false).show(ui, |ui| {
                    ui.label(include_str!("../../LISENSI.md"));
                });
                ui.button("Tutup").clicked()
            });
            if r.inner || r.should_close() {
                self.show_licenses = false;
            }
            return;
        }
        if !self.show_settings {
            return;
        }
        if let Some(id) = self.shortcut_capture {
            let pressed = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
            });
            if let Some((key, modifiers)) = pressed {
                ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { pressed: true, .. })));
                if key == egui::Key::Escape {
                    self.shortcut_capture = None;
                    self.shortcut_message = Some("Penggantian shortcut dibatalkan.".into());
                } else {
                    let chord = shortcuts::Chord::from_event(modifiers, key);
                    if let Some(other) = shortcuts::conflict(&self.settings.shortcuts, id, chord) {
                        self.shortcut_message = Some(format!("{} sudah dipakai untuk {other}. Pilih tombol lain, atau tekan Esc untuk batal.", chord.label()));
                    } else {
                        self.settings.shortcuts.insert(id.into(), chord.encode());
                        self.save_settings();
                        self.shortcut_capture = None;
                        self.shortcut_message = Some(format!("Shortcut tersimpan: {}", chord.label()));
                    }
                }
            }
        }
        let r = modal(ctx, "pengaturan").show(ctx, |ui| {
            super::theme::fit(ui, 480.0);
            ui.heading("Pengaturan");
            // Digulir bila jendelanya pendek.
            let tall = (ctx.content_rect().height() - 150.0).max(200.0);
            egui::ScrollArea::vertical().max_height(tall).show(ui, |ui| {
            super::theme::reveal(ui);
            ui.horizontal(|ui| {
                ui.label("Tema");
                for (id, l) in [("dark", "Gelap"), ("light", "Terang"), ("system", if crate::sistem::PONSEL { "Ikuti HP" } else if cfg!(target_os = "linux") { "Ikuti sistem" } else { "Ikuti Windows" })] {
                    if ui.selectable_label(self.settings.theme == id, l).clicked() {
                        self.set_theme(ctx, id);
                    }
                }
            });
            ui.label("Warna aksen");
            ui.horizontal_wrapped(|ui| {
                for (id, label, ..) in super::theme::ACCENTS {
                    let selected = self.settings.accent == *id;
                    let (rect, response) = ui.allocate_exact_size(egui::vec2(58.0, 48.0), egui::Sense::click());
                    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, *label));
                    let center = rect.center_top() + egui::vec2(0.0, 16.0);
                    ui.painter().circle_filled(center, 13.0, super::theme::accent_color(ctx, id));
                    if selected || response.hovered() {
                        ui.painter().circle_stroke(center, 16.0, egui::Stroke::new(if selected { 2.5 } else { 1.0 }, if selected { c.text } else { c.dim }));
                    }
                    ui.painter().text(rect.center_bottom() + egui::vec2(0.0, -7.0), egui::Align2::CENTER_CENTER, *label, egui::FontId::proportional(11.5), if selected { c.text } else { c.dim });
                    if response.on_hover_text(format!("Warna aksen {label}")).clicked() {
                        self.set_accent(ctx, id);
                    }
                }
            });
            if ui.checkbox(&mut self.settings.moving_cards, "Contoh efek dan filter bergerak").on_hover_text("Matikan untuk menghemat baterai").changed() {
                self.save_settings();
            }
            let mut proxy = self.settings.proxy;
            let idle = self.lib.jobs.lock().unwrap().iter().all(|j| j.finished.load(Relaxed)) && !self.export.running();
            if ui.add_enabled(idle, egui::Checkbox::new(&mut proxy, "Mode proxy")).on_disabled_hover_text("Tunggu pekerjaan di latar selesai").on_hover_text("Salinan ringan dipakai saat mengedit supaya video 4K tetap lancar. Ekspor selalu memakai file asli.").changed() {
                self.set_proxy(proxy);
            }
            ui.separator();
            ui.label(bold("Subtitle otomatis"));
            self.model_picker(ui);
            ui.separator();
            ui.label(bold("Penyimpanan"));
            let id = egui::Id::unique("ukuran-cache");
            let (at, size) = ctx.data(|d| d.get_temp::<(f64, u64)>(id)).unwrap_or((-10.0, 0));
            let now = ctx.input(|i| i.time);
            let size = if now - at > 3.0 {
                let s = self.lib.cache_size();
                ctx.data_mut(|d| d.insert_temp(id, (now, s)));
                s
            } else {
                size
            };
            ui.horizontal(|ui| {
                ui.label(format!("File pratinjau sementara: {}", human(size)));
                let idle = !self.in_project;
                if ui.add_enabled(idle, egui::Button::new("Kosongkan")).on_disabled_hover_text("Tutup proyek dulu").on_hover_text("Dibuat ulang otomatis saat proyek dibuka").clicked() {
                    let mut n = 0;
                    for e in std::fs::read_dir(&self.lib.dir).into_iter().flatten().flatten() {
                        n += std::fs::remove_file(e.path()).is_ok() as u32;
                    }
                    self.say(format!("{n} file sementara dihapus. Mulai ulang CanCut sebelum membuka proyek."));
                }
            });
            if self.in_project
                && ui.button("Simpan salinan proyek…").clicked()
            {
                match serde_json::to_vec_pretty(&*self.p) {
                    Ok(b) => self.save_small(&format!("{}.cancut", self.p.name), "Proyek CanCut", "cancut", &b),
                    Err(e) => self.fail(format!("{e:#}")),
                }
            }
            ui.separator();
            self.account_settings(ui);
            ui.separator();
            self.update_settings(ui);
            ui.separator();
            if !self.small {
            ui.label(bold("Pengaturan shortcut"));
            ui.label(RichText::new("Klik tombol shortcut, lalu tekan tombol baru. Esc untuk batal.").color(c.dim).small());
            if let Some(message) = &self.shortcut_message {
                ui.label(RichText::new(message).color(c.accent).small());
            }
            egui::Grid::new("shortcut").num_columns(3).spacing([14.0, 6.0]).show(ui, |ui| {
                for action in shortcuts::ACTIONS {
                    ui.label(action.label);
                    let chord = shortcuts::chord_for(&self.settings.shortcuts, action.id);
                    let capturing = self.shortcut_capture == Some(action.id);
                    let text = if capturing { "Tekan tombol…".into() } else { chord.label() };
                    if ui.add_sized([150.0, 30.0], egui::Button::new(RichText::new(text).monospace()).selected(capturing)).clicked() {
                        self.shortcut_capture = Some(action.id);
                        self.shortcut_message = Some(format!("Tekan shortcut baru untuk {}. Esc untuk batal.", action.label));
                    }
                    let aliases: Vec<String> = action.aliases.iter()
                        .filter(|alias| shortcuts::alias_free(&self.settings.shortcuts, action.id, **alias))
                        .map(|alias| alias.label())
                        .collect();
                    ui.label(RichText::new(if aliases.is_empty() { String::new() } else { format!("alias {}", aliases.join(", ")) }).color(c.dim).small());
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Reset shortcut ke default").clicked() {
                    self.settings.shortcuts.clear();
                    self.shortcut_capture = None;
                    self.save_settings();
                    self.shortcut_message = Some("Shortcut dikembalikan ke default: C cut, D hapus, B mode pisau, A mode pilih, I/O awal/akhir blok.".into());
                }
                ui.label(RichText::new("CapCut: Ctrl+B potong, Ctrl+Shift+B semua track, Ctrl+Shift+D hapus rapatkan, Ctrl+S simpan, Ctrl+=/- zoom timeline").color(c.dim).small());
            });
            ui.separator();
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("CanCut {}", env!("CARGO_PKG_VERSION"))).color(c.dim));
                if ui.button("Lisensi komponen").clicked() {
                    self.show_licenses = true;
                }
            });
            });
            ui.add_space(4.0);
            ui.button("Tutup").clicked()
        });
        if r.inner || r.should_close() {
            self.show_settings = false;
            self.shortcut_capture = None;
        }
    }
}
