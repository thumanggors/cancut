//! Bagian tambahan tab Subtitle: impor dan simpan takarir, lirik, kata pengisi, dan pencarian ucapan.
use super::theme::{bold, pal, wide};
use super::{App, Msg, Tab, clock};
use crate::commands::{Command, SubtitleItem, TextPatch};
use crate::model::*;
use crate::takarir::{self, Cut, Jalur, score};
use eframe::egui::{self, Color32, RichText, Sense};
use egui_phosphor::regular as ic;
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(crate) struct State {
    query: String,
    /// Jeda terpanjang yang dibiarkan (detik).
    gap: f32,
    pauses: bool,
    /// Klip dan bagian yang tidak ikut dibuang.
    spare: (u64, BTreeSet<Ticks>),
    listening: Option<u64>,
    /// Video yang subtitle di dalamnya sedang dicari atau diambil.
    mengambil: bool,
    /// Pilihan bila sebuah video membawa beberapa subtitle.
    jalur: Option<(u64, Vec<Jalur>)>,
}
impl State {
    /// Proyeknya berganti: hasil yang masih dicari tidak akan dipakai.
    pub(super) fn lupakan_video(&mut self) {
        (self.mengambil, self.jalur) = (false, None);
    }
}
/// Hasil mencari subtitle di dalam video.
pub(crate) enum Dalam {
    Pilih(Vec<Jalur>),
    Isi(Vec<takarir::Line>),
}
impl Default for State {
    fn default() -> Self {
        State { query: String::new(), gap: 0.7, pauses: true, spare: Default::default(), listening: None, mengambil: false, jalur: None }
    }
}

impl App {
    // ---------- Impor dan simpan ----------

    pub fn use_captions(&mut self, f: PathBuf) {
        let raw = match std::fs::read(&f).map(|b| takarir::decode(&b)) {
            Ok(s) => s,
            Err(e) => return self.fail(format!("{e:#}")),
        };
        let is_ass = f.extension().is_some_and(|e| e.eq_ignore_ascii_case("ass") || e.eq_ignore_ascii_case("ssa")) || takarir::is_ass(&raw);
        if is_ass {
            let imported = match takarir::read_ass(&raw, self.p.ratio.size(1080)) {
                Ok(v) => v,
                Err(e) => return self.fail(format!("{e:#}")),
            };
            let n = imported.cues.len();
            let items = imported.to_styled_subtitles();
            if self.run(Command::AddStyledSubtitles { items }).is_some() {
                let mut notes = vec![];
                if !imported.fonts.is_empty() {
                    let avail = if !self.families.is_empty() {
                        self.families.clone()
                    } else {
                        self.preview.as_mut().map(|p| p.families()).unwrap_or_else(|| crate::text::TextRenderer::new().families())
                    };
                    let missing: Vec<&str> = imported
                        .fonts
                        .iter()
                        .filter(|name| !avail.iter().any(|a| a.eq_ignore_ascii_case(name)))
                        .map(String::as_str)
                        .collect();
                    if !missing.is_empty() {
                        notes.push(format!("huruf tidak ditemukan: {}", missing.join(", ")));
                    }
                }
                if !imported.unsupported.is_empty() {
                    notes.push(format!("gaya belum didukung: {}", imported.unsupported.join(", ")));
                }
                if notes.is_empty() {
                    self.say(format!("{n} baris subtitle diimpor"));
                } else {
                    self.say(format!("{n} baris subtitle diimpor ({})", notes.join("; ")));
                }
                (self.tab, self.sheet) = (Tab::Subtitle, self.sheet);
                self.sub.insert(Tab::Subtitle, 1);
            }
            return;
        }
        let v = match takarir::read(&raw) {
            Ok(v) => v,
            Err(e) => return self.fail(format!("{e:#}")),
        };
        let lyric = f.extension().is_some_and(|e| e.eq_ignore_ascii_case("lrc"));
        let items: Vec<SubtitleItem> = v.into_iter().map(|(a, b, text)| SubtitleItem { start: secs(a), end: secs(b), text }).collect();
        let n = items.len();
        if self.run(Command::AddSubtitles { items, style: if lyric { lyric_style() } else { Default::default() } }).is_some() {
            self.say(format!("{n} baris subtitle diimpor"));
            (self.tab, self.sheet) = (Tab::Subtitle, self.sheet);
            self.sub.insert(Tab::Subtitle, 1);
        }
    }
    pub(super) fn caption_files(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(format!("{} Impor SRT, VTT, ASS/SSA, LRC, atau TXT…", ic::DOWNLOAD_SIMPLE)).on_hover_text("Mendukung SRT, VTT, ASS/SSA, LRC, dan TXT (tiap baris diawali waktu, mis. 00:05 Halo semuanya)").clicked() {
                self.ask(super::Want::Captions);
            }
            let any = takarir::count(&self.p) > 0;
            for (l, ext, name, f) in [("Simpan .srt…", "srt", "SubRip", takarir::srt as fn(&Project) -> String), ("Simpan .txt…", "txt", "Teks berwaktu", takarir::txt)] {
                if any && ui.button(l).clicked() {
                    self.save_small(&format!("{}.{ext}", self.p.name), name, ext, f(&self.p).as_bytes());
                }
            }
        });
        self.dari_video(ui);
    }

    // ---------- Subtitle di dalam video ----------

    /// Klip dari video yang subtitle-nya diambil: yang dipilih, atau semua klip video pertama di timeline.
    fn klip_video(&self) -> Option<(Media, Vec<u64>)> {
        let p = &self.p;
        let video = |c: &Clip| c.media_id().and_then(|m| p.media(m)).filter(|m| m.kind == MediaKind::Video);
        let pilih = self.selection.iter().filter_map(|id| p.clip(*id)).find(|c| video(c).is_some());
        let semua = || p.tracks.iter().filter(|t| t.kind == TrackKind::Video).flat_map(|t| &t.clips);
        let m = video(pilih.or_else(|| semua().find(|c| video(c).is_some()))?)?.clone();
        let v = semua().filter(|c| c.media_id() == Some(m.id) && (pilih.is_none() || self.selection.contains(&c.id))).map(|c| c.id).collect();
        Some((m, v))
    }
    fn dari_video(&mut self, ui: &mut egui::Ui) {
        let Some((m, _)) = self.klip_video() else { return };
        if self.naskah.mengambil {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Membaca subtitle di dalam video…");
            });
            return;
        }
        if ui.button(format!("{} Ambil subtitle dari dalam video", ic::FILE_VIDEO)).on_hover_text(format!("Untuk video yang membawa subtitle sendiri, misalnya MKV: {}", m.name)).clicked() {
            self.ambil_dari_video(&m, None);
        }
        let Some((id, v)) = self.naskah.jalur.clone().filter(|j| j.0 == m.id) else { return };
        ui.label("Pilih subtitle:");
        for j in v {
            let b = ui.add_enabled(j.teks, egui::Button::new(j.label())).on_disabled_hover_text("Berupa gambar, tidak bisa menjadi teks");
            if b.clicked() && id == m.id {
                self.ambil_dari_video(&m, Some(j.ke));
            }
        }
    }
    /// `ke` None = cari dulu; bila hanya ada satu subtitle teks, langsung diambil.
    fn ambil_dari_video(&mut self, m: &Media, ke: Option<usize>) {
        (self.naskah.mengambil, self.naskah.jalur) = (true, None);
        let (f, at, id) = (PathBuf::from(&m.path), self.opened, m.id);
        self.background(
            format!("Subtitle {}", m.name),
            move |_, j| {
                let ke = match ke {
                    Some(k) => k,
                    None => {
                        let v = takarir::dalam(&f)?;
                        match v.iter().filter(|j| j.teks).collect::<Vec<_>>()[..] {
                            [satu] => satu.ke,
                            _ => return Ok(Dalam::Pilih(v)),
                        }
                    }
                };
                Ok(Dalam::Isi(takarir::ambil(&f, ke, &j.cancel)?))
            },
            move |r| Msg::Dalam(at, id, r),
        );
    }
    pub(crate) fn subtitle_video(&mut self, media: u64, r: Result<Dalam, String>) {
        self.naskah.mengambil = false;
        let v = match r {
            Ok(Dalam::Isi(v)) => v,
            Ok(Dalam::Pilih(v)) if v.is_empty() => return self.fail("Video ini tidak membawa subtitle di dalamnya"),
            Ok(Dalam::Pilih(v)) if v.iter().all(|j| !j.teks) => return self.fail("Subtitle di video ini berupa gambar (PGS atau DVD), jadi tidak bisa menjadi teks. Impor file SRT, atau pakai subtitle otomatis."),
            Ok(Dalam::Pilih(v)) => {
                self.naskah.jalur = Some((media, v));
                return;
            }
            Err(e) => return self.fail(e),
        };
        let p = self.p.clone();
        let Some((m, ids)) = self.klip_video().filter(|k| k.0.id == media) else { return self.fail("Pilih lagi klip videonya, lalu ulangi") };
        let clips: Vec<&Clip> = ids.iter().filter_map(|id| p.clip(*id)).collect();
        let items: Vec<SubtitleItem> = takarir::ke_timeline(&v, &clips).into_iter().map(|(a, b, text)| SubtitleItem { start: secs(a), end: secs(b), text }).collect();
        let n = items.len();
        if n == 0 {
            return self.fail(format!("Subtitle {} tidak ada yang jatuh di bagian yang dipakai", m.name));
        }
        if self.run(Command::AddSubtitles { items, style: Default::default() }).is_some() {
            self.say(format!("{n} baris subtitle diambil dari video"));
            self.sub.insert(Tab::Subtitle, 1);
        }
    }
    /// Beri tahu bila MKV yang baru diimpor membawa subtitle. Dibaca di latar, dan diam bila tidak ada.
    pub(crate) fn kabari_subtitle(&self, m: &Media) {
        if m.kind != MediaKind::Video || !m.name.to_lowercase().ends_with(".mkv") {
            return;
        }
        let (f, tx, lib, at) = (PathBuf::from(&m.path), self.tx.clone(), self.lib.clone(), self.opened);
        std::thread::spawn(move || {
            let n = takarir::dalam(&f).map_or(0, |v| v.iter().filter(|j| j.teks).count());
            if n > 0 {
                let _ = tx.send(Msg::AdaSubtitle(at, n));
                lib.ping();
            }
        });
    }

    // ---------- Lirik ----------

    fn voiced(&self) -> Option<(Clip, Media)> {
        let p = &self.p;
        let get = |id: u64| p.clip(id).and_then(|c| Some((c.clone(), p.media(c.media_id()?).filter(|m| m.has_audio)?.clone())));
        self.selection.iter().find_map(|id| get(*id))
    }
    pub(super) fn lyrics_tab(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label(RichText::new("Kata yang dinyanyikan ditulis sendiri dan menyala mengikuti lagunya. Semuanya dikerjakan di perangkat ini.").color(c.dim));
        self.model_picker(ui);
        let now = self.voiced().or_else(|| self.p.tracks.iter().filter(|t| t.kind == TrackKind::Audio).flat_map(|t| &t.clips).find_map(|c| Some((c.clone(), self.p.media(c.media_id()?).filter(|m| m.has_audio)?.clone()))));
        match &now {
            Some((_, m)) => ui.label(format!("Lagu: {}", m.name)),
            None => ui.label("Pilih klip lagu di timeline dulu."),
        };
        let busy = self.naskah.listening.is_some();
        if wide(ui, now.is_some() && !busy, "Buat lirik otomatis")
            && let Some((cl, m)) = now
        {
            let (id, lang, clip, range) = (self.settings.whisper_model.clone(), self.settings.language.clone(), cl.id, (cl.src_in, cl.src_out));
            self.naskah.listening = Some(clip);
            self.background(format!("Mendengarkan lirik {}", m.name), move |l, j| crate::speech::lyrics(l, &m, range, &id, &lang, j), move |r| Msg::Lyrics(clip, r));
        }
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Mendengarkan lagunya…");
            });
        }
        ui.label(RichText::new("Hasil terbaik dari lagu yang vokalnya jelas, dengan model suara yang lebih besar. Periksa lagi kata-katanya di bagian Daftar.").color(c.dim).small());
    }
    pub(crate) fn sung(&mut self, clip: u64, r: Result<Vec<(Ticks, Ticks, String)>, String>) {
        self.naskah.listening = None;
        let v = match r {
            Ok(v) => v,
            Err(e) => return self.fail(e),
        };
        let Some(cl) = self.p.clip(clip).cloned() else { return };
        let items: Vec<SubtitleItem> = v.into_iter().map(|(a, b, text)| SubtitleItem { start: secs(cl.timeline_time(cl.src_in + a)), end: secs(cl.timeline_time(cl.src_in + b).min(cl.end())), text }).filter(|i| i.end > i.start).collect();
        let n = items.len();
        if self.run(Command::AddSubtitles { items, style: lyric_style() }).is_some() {
            self.say(format!("{n} baris lirik ditambahkan"));
        }
    }

    // ---------- Kata pengisi ----------

    pub(super) fn clutter_tab(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label(RichText::new("Buang \"eee\", \"em\", \"um\", \"uh\", dan jeda kosong dari klip bicara. Videonya ikut terpotong dan dirapatkan.").color(c.dim));
        let Some((cl, m)) = self.voiced() else {
            ui.label(bold("Pilih klip yang ada ucapannya dulu."));
            return;
        };
        let a = self.lib.asset(&m);
        let Some(w) = a.words.read().unwrap().clone() else {
            if self.lib.is_running(&a, "words") {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Mendengarkan kata demi kata…");
                });
            } else {
                self.model_picker(ui);
                if wide(ui, true, "Cari kata pengisi dan jeda") {
                    crate::speech::words(&self.lib, &a, &self.settings.whisper_model, &self.settings.language);
                }
            }
            return;
        };
        ui.checkbox(&mut self.naskah.pauses, "Sertakan jeda kosong");
        if self.naskah.pauses {
            ui.horizontal(|ui| {
                ui.label("Jeda lebih dari");
                ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(50.0);
                ui.add(egui::Slider::new(&mut self.naskah.gap, 0.3..=3.0).fixed_decimals(1).suffix(" dtk"));
            });
        }
        if self.naskah.spare.0 != cl.id {
            self.naskah.spare = (cl.id, Default::default());
        }
        let pcm = a.pcm.read().unwrap().clone();
        let v: Vec<Cut> = takarir::clutter(&w, pcm.as_deref(), (cl.src_in, cl.src_out), self.naskah.gap as f64).into_iter().filter(|x| self.naskah.pauses || !x.pause).collect();
        if v.is_empty() {
            ui.label("Tidak ada kata pengisi atau jeda panjang di klip ini.");
            return;
        }
        let out: Vec<&Cut> = v.iter().filter(|x| !self.naskah.spare.1.contains(&x.from)).collect();
        let len: Ticks = out.iter().map(|x| x.to - x.from).sum();
        if wide(ui, !out.is_empty(), &format!("Buang {} bagian ({:.1} dtk)", out.len(), secs(len))) {
            let (n, ranges) = (out.len(), out.iter().map(|x| (secs(x.from), secs(x.to))).collect());
            if self.run(Command::CutRanges { clip: cl.id, ranges }).is_some() {
                self.say(format!("{n} bagian dibuang"));
            }
            return;
        }
        egui::ScrollArea::vertical().id_salt("pengisi").auto_shrink(false).show(ui, |ui| {
            for x in &v {
                ui.horizontal(|ui| {
                    let mut on = !self.naskah.spare.1.contains(&x.from);
                    if ui.checkbox(&mut on, &x.label).changed() {
                        if on {
                            self.naskah.spare.1.remove(&x.from);
                        } else {
                            self.naskah.spare.1.insert(x.from);
                        }
                    }
                    let t = cl.timeline_time(x.from);
                    if ui.add(egui::Button::new(RichText::new(format!("{} {}", ic::PLAY, clock(t))).small().color(c.dim)).fill(Color32::TRANSPARENT)).on_hover_text("Lompat ke bagian ini").clicked() {
                        self.seek(t - TPS / 2);
                    }
                });
            }
        });
    }

    // ---------- Cari ----------

    pub(super) fn find_tab(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let r = ui.add(egui::TextEdit::singleline(&mut self.naskah.query).hint_text(format!("{} Kata atau kalimat yang diucapkan", ic::MAGNIFYING_GLASS)).desired_width(ui.available_width() - 8.0));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Cari ucapan"));
        ui.label(RichText::new("Mencari di subtitle, teks, dan ucapan semua klip. Salah ketik sedikit tetap ketemu.").color(c.dim).small());
        let p = self.p.clone();
        let mut deaf = 0;
        let mut v: Vec<(f32, Ticks, u64, &str, String)> = vec![];
        let q = self.naskah.query.trim().to_string();
        for cl in p.clips() {
            if let Some(t) = cl.text().filter(|t| !super::cards::is_sticker(t)) {
                v.push((score(&t.text, &q), cl.start, cl.id, if t.subtitle { "Subtitle" } else { "Teks" }, t.text.replace('\n', " ")));
            }
            let Some(m) = cl.media_id().and_then(|m| p.media(m)).filter(|m| m.has_audio && !cl.muted) else { continue };
            match &*self.lib.asset(m).transcript.read().unwrap() {
                Some(t) => v.extend(t.iter().filter(|l| l.1 > cl.src_in && l.0 < cl.src_out).map(|l| (score(&l.2, &q), cl.timeline_time(l.0.max(cl.src_in)), cl.id, "Ucapan", l.2.clone()))),
                None => deaf += 1,
            }
        }
        if deaf > 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{deaf} klip belum didengarkan.")).color(c.dim).small());
                if ui.button("Dengarkan semua").clicked() {
                    for m in p.clips().filter(|c| !c.muted).filter_map(|c| p.media(c.media_id()?)).filter(|m| m.has_audio) {
                        let a = self.lib.asset(m);
                        if a.transcript.read().unwrap().is_none() {
                            crate::speech::transcribe(&self.lib, &a, &self.settings.whisper_model, &self.settings.language);
                        }
                    }
                }
            });
        }
        if q.is_empty() {
            return;
        }
        v.retain(|x| x.0 >= 0.45);
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        ui.label(bold(if v.is_empty() { "Tidak ketemu".to_string() } else { format!("{} hasil", v.len()) }));
        egui::ScrollArea::vertical().id_salt("hasil-cari").auto_shrink(false).show(ui, |ui| {
            for (_, t, id, what, s) in v.iter().take(200) {
                let r = egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 3)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new(format!("{} · {what}", clock(*t))).color(c.accent).small());
                    ui.add(egui::Label::new(s).wrap());
                });
                let r = r.response.interact(Sense::click());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Buka {s}")));
                if r.hovered() || r.has_focus() {
                    ui.painter().rect_stroke(r.rect, 6, egui::Stroke::new(1.0, c.accent), egui::StrokeKind::Inside);
                }
                if r.clicked() {
                    self.selection = vec![*id];
                    self.seek(*t);
                }
            }
        });
    }
}

fn lyric_style() -> TextPatch {
    TextPatch { lyric: Some(true), size: Some(0.066), outline: Some(0.08), shadow: Some(true), highlight: Some(Some([64, 224, 208])), word: Some(WordFx::Karaoke), ..Default::default() }
}
