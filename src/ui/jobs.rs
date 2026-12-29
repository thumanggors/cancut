//! Pekerjaan latar yang hasilnya menjadi perubahan di timeline: olah klip, bingkai otomatis,
//! suara buatan, terjemahan, adegan, rekaman, dan simpan gambar.
use super::lang::S;
use super::theme::{bold, modal, pal};
use super::{App, Msg};
use crate::commands::{ClipPatch, Command, TextPatch};
use crate::derive::{self, Kind};
use crate::media::{Job, Library};
use crate::model::*;
use anyhow::Result;
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Release;

/// Potongan sumber sebuah klip saat pekerjaan dimulai.
pub(crate) type Origin = (u64, Ticks, Ticks);

pub(crate) struct Speech {
    pub text: String,
    pub voice: String,
    pub rate: f32,
    pub voices: Option<Vec<crate::tts::VoiceInfo>>,
}
impl Default for Speech {
    fn default() -> Self {
        Speech { text: String::new(), voice: String::new(), rate: 1.0, voices: None }
    }
}

impl App {
    /// Folder untuk file yang dibuat CanCut dan dipakai proyek.
    pub(super) fn made_dir(&self) -> PathBuf {
        self.data.join("turunan")
    }
    pub(super) fn background<T: 'static>(&self, label: String, f: impl FnOnce(&Arc<Library>, &Job) -> Result<T> + Send + 'static, done: impl FnOnce(Result<T, String>) -> Msg + Send + 'static) {
        let job = self.lib.track_job(label);
        let (lib, tx) = (self.lib.clone(), self.tx.clone());
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&lib, &job))).unwrap_or_else(|_| Err(anyhow::anyhow!("Terjadi galat di dalam program")));
            job.finished.store(true, Release);
            let _ = tx.send(done(r.map_err(|e| format!("{e:#}"))));
            lib.ping();
        });
    }
    fn origin(&self, clip: u64) -> Option<(Origin, Media)> {
        let c = self.p.clip(clip)?;
        let m = self.p.media(c.media_id()?)?;
        Some(((m.id, c.src_in, c.src_out), m.clone()))
    }

    pub(crate) fn derive(&mut self, clip: u64, kind: Kind) {
        let Some((origin, m)) = self.origin(clip) else { return };
        let dir = self.made_dir();
        let what = match kind {
            Kind::Reverse => "Membalik",
            Kind::Smooth(_) => "Menghaluskan gerak",
            Kind::Deflicker => "Menghilangkan kedip",
            Kind::Song(_) => "Membuat lagu dari",
        };
        self.background(format!("{what} {}", m.name), move |l, j| derive::make(l, &dir, &m, kind, (origin.1, origin.2), &j.cancel, &|p| j.set(p)), move |r| Msg::Derived { clip, kind, origin, r });
    }
    pub(crate) fn derived(&mut self, clip: u64, kind: Kind, origin: Origin, r: Result<Media, String>) {
        let media = match r {
            Ok(m) => m,
            Err(e) => return self.fail(e),
        };
        if self.origin(clip).map(|o| o.0) != Some(origin) {
            return self.fail("Klip sudah berubah selama diolah, jadi hasilnya tidak dipasang. Coba lagi.");
        }
        if matches!(kind, Kind::Song(_)) {
            return self.place_song(clip, media);
        }
        self.lib.asset(&media);
        if self.run(Command::ReplaceSource { clip, media, reversed: kind == Kind::Reverse }).is_some() {
            self.say(format!("Klip selesai diolah: {}", kind.label()));
        }
    }
    /// Lagunya menjadi klip suara baru; ucapan aslinya dibisukan, tidak dihapus.
    fn place_song(&mut self, clip: u64, media: Media) {
        self.lib.asset(&media);
        let at = self.p.clip(clip).map_or(0, |c| c.start);
        let key = Some(format!("lagu-{}", self.editor.lock().unwrap().revision));
        let Some(id) = self.run_merged(Command::AddMedia { media }, key.clone()).and_then(|v| v["media"].as_u64()) else { return };
        self.run_merged(Command::AddClip { media: id, track: None, start: Some(secs(at)), src_in: None, src_out: None }, key.clone());
        self.run_merged(Command::SetClip { clip, set: ClipPatch { muted: Some(true), ..Default::default() } }, key);
        self.editor.lock().unwrap().relabel("Ucapan jadi lagu");
        self.seal();
        self.say("Lagunya ada di track audio. Ucapan aslinya dibisukan.");
    }
    /// Laju frame yang dibutuhkan supaya klip ini mulus pada kecepatannya sekarang.
    pub(crate) fn smooth_need(&self, c: &Clip) -> Option<u32> {
        let m = self.p.media(c.media_id()?).filter(|m| m.kind == MediaKind::Video)?;
        let slow = match &c.speed {
            Speed::Constant(v) => *v,
            Speed::Ramp(v) => v.iter().map(|p| p.v).fold(f64::MAX, f64::min),
        };
        let need = (self.p.fps as f64 / slow).clamp(24.0, 240.0);
        (need > m.fps * 1.1).then_some(need.round() as u32)
    }

    pub(crate) fn freeze(&mut self, clip: u64) {
        let Some((_, m)) = self.origin(clip) else { return };
        let c = self.p.clip(clip).unwrap();
        let at = self.playhead.clamp(c.start, c.end() - 1);
        let (src, dir) = (c.source_time(at).clamp(0, (m.duration - 1).max(0)), self.made_dir());
        self.background(format!("Mengambil gambar dari {}", m.name), move |_, _| derive::freeze(&dir, &m, src), move |r| Msg::Frozen { clip, at, r });
    }

    /// Kamera virtual yang mengikuti orang atau objek di kanvas dengan rasio lain.
    pub(crate) fn reframe(&mut self, clip: u64) {
        let Some((origin, m)) = self.origin(clip) else { return };
        self.background(
            format!("Bingkai otomatis {}", m.name),
            move |l, j| {
                let a = l.asset(&m);
                crate::matte::subject(l, &a, (origin.1, origin.2), &j.cancel, &|p| j.set(p))
            },
            move |r| Msg::Reframed { clip, origin, r },
        );
    }
    pub(crate) fn reframed(&mut self, clip: u64, origin: Origin, r: Result<Vec<(Ticks, f32, f32)>, String>) {
        let path = match r {
            Ok(v) => v,
            Err(e) => return self.fail(e),
        };
        if self.origin(clip).map(|o| o.0) != Some(origin) {
            return self.fail("Klip sudah berubah selama dianalisis. Coba lagi.");
        }
        let p = self.p.clone();
        let Some((scale, x, y)) = crate::scene::reframe(&p, p.clip(clip).unwrap(), &path) else { return };
        let keys = |prop, keys| Command::SetKeys { clip, prop, keys, ease: Ease::Linear };
        let commands = vec![Command::RemoveKeyframe { clip, prop: Prop::Scale, at: None }, Command::SetClip { clip, set: ClipPatch { scale: Some(scale), rotation: Some(0.0), ..Default::default() } }, keys(Prop::X, x), keys(Prop::Y, y)];
        if self.run(Command::Batch { label: "Bingkai otomatis".into(), commands, atomic: true }).is_some() {
            self.say("Bingkai mengikuti objek utama. Posisinya bisa diubah lewat keyframe.");
        }
    }

    // ---------- Suara buatan ----------

    /// Pemilih suara dan tempo; mengembalikan benar bila ada suara yang bisa dipakai.
    pub(crate) fn voice_picker(&mut self, ui: &mut egui::Ui) -> bool {
        let c = pal(ui.ctx());
        let v = self.speech.voices.get_or_insert_with(crate::tts::voices).clone();
        if v.is_empty() {
            ui.label(egui::RichText::new(self.tf2(S::NoReaderVoice, crate::sistem::NAMA, crate::sistem::PERANGKAT)).color(c.danger));
            return false;
        }
        if !v.iter().any(|x| x.id == self.speech.voice) {
            self.speech.voice = v[0].id.clone();
        }
        let name = |x: &crate::tts::VoiceInfo| format!("{} ({})", x.name.trim_start_matches("Microsoft "), x.language);
        let cur = v.iter().find(|x| x.id == self.speech.voice).map(name).unwrap_or_default();
        egui::ComboBox::from_id_salt("suara-pembaca").width(ui.available_width() - 10.0).selected_text(cur).show_ui(ui, |ui| {
            for x in &v {
                ui.selectable_value(&mut self.speech.voice, x.id.clone(), name(x));
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.t(S::SpeechPace));
            ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(50.0);
            ui.add(egui::Slider::new(&mut self.speech.rate, 0.5..=2.0).fixed_decimals(2).suffix("x"));
        });
        if !v.iter().any(|x| x.language.starts_with("id")) {
            ui.label(egui::RichText::new(if crate::sistem::PONSEL { self.t(S::IndonesianVoiceMissingPhone) } else { self.t(S::IndonesianVoiceMissingWindows) }).color(c.dim).small());
        }
        true
    }
    /// Bacakan beberapa kalimat, masing-masing mulai pada waktunya: (mulai, ruang yang tersedia, teks).
    pub(crate) fn speak(&mut self, items: Vec<(Ticks, Option<Ticks>, String)>) {
        let (dir, voice, rate) = (self.made_dir(), self.speech.voice.clone(), self.speech.rate);
        self.background(
            self.t(S::MakeVoiceFromText).into(),
            move |_, j| {
                let n = items.len();
                let mut out = vec![];
                for (i, (at, room, text)) in items.into_iter().enumerate() {
                    if j.cancelled() {
                        anyhow::bail!("Dibatalkan");
                    }
                    let mut m = crate::tts::speak(&dir, &text, &voice, rate)?;
                    // Kalau lebih panjang dari baris subtitle-nya, dipercepat secukupnya.
                    if let Some(r) = room.filter(|r| m.duration > *r) {
                        let k = (m.duration as f32 / r as f32).min(1.6);
                        m = crate::tts::speak(&dir, &text, &voice, rate * k)?;
                    }
                    out.push((at, m));
                    j.set((i + 1) as f32 / n as f32);
                }
                Ok(out)
            },
            Msg::Spoken,
        );
    }
    /// Taruh media audio baru di timeline sebagai satu langkah undo.
    pub(crate) fn place_audio(&mut self, v: Vec<(Ticks, Media)>) {
        let key = Some(format!("audio-baru-{}", self.editor.lock().unwrap().revision));
        let mut ids = vec![];
        for (at, m) in v {
            self.lib.asset(&m);
            let Some(id) = self.run_merged(Command::AddMedia { media: m }, key.clone()).and_then(|v| v["media"].as_u64()) else { break };
            ids.extend(self.run_merged(Command::AddClip { media: id, track: None, start: Some(secs(at)), src_in: None, src_out: None }, key.clone()).and_then(|v| v["clip"].as_u64()));
        }
        if !ids.is_empty() {
            self.editor.lock().unwrap().relabel(self.t(S::AddVoiceUndo));
        }
        self.seal();
        if !ids.is_empty() {
            self.selection = ids;
        }
    }

    // ---------- Rekam ----------

    pub(crate) fn toggle_record(&mut self) {
        match self.recorder.take() {
            Some((at, r)) => {
                self.player.pause();
                match r.stop(&self.made_dir()) {
                    Ok(m) => self.place_audio(vec![(at, m)]),
                    Err(e) => self.fail(format!("{e:#}")),
                }
            }
            // Bila izinnya baru ditanyakan, rekaman dimulai setelah diizinkan.
            None if !crate::sistem::microphone() => {}
            None => match crate::record::Recorder::start() {
                Ok(r) => {
                    let at = if self.playhead >= self.p.duration() - self.p.frame_ticks() { self.p.duration() } else { self.playhead };
                    self.recorder = Some((at, r));
                    if at < self.p.duration() {
                        self.player.play(at);
                    }
                }
                Err(e) => self.fail(format!("{e:#}")),
            },
        }
    }

    // ---------- Terjemahan ----------

    pub(crate) fn subtitles(&self) -> Vec<(u64, Ticks, Ticks, String)> {
        let mut v: Vec<_> = self.p.clips().filter_map(|c| c.text().filter(|t| t.subtitle).map(|t| (c.id, c.start, c.end(), t.text.clone()))).collect();
        v.sort_by_key(|x| x.1);
        v
    }
    pub(crate) fn translate_dialog(&mut self, ctx: &egui::Context) {
        if !self.ask_translate {
            return;
        }
        let cl = self.client();
        let subs = self.subtitles();
        modal(ctx, "izin-terjemah").show(ctx, |ui| {
            super::theme::fit(ui, 420.0);
            ui.heading(self.t(S::AllowSend));
            ui.label(self.tf3(S::SendPermission, subs.len(), cl.provider.receiver(), self.translate_to.clone()));
            ui.label(self.t(S::NothingElseSent));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let c = pal(ui.ctx());
                if ui.add(egui::Button::new(bold(self.t(S::AllowAndTranslate)).color(c.on_accent)).fill(c.accent)).clicked() {
                    self.ask_translate = false;
                    let (to, two) = (self.translate_to.clone(), self.translate_two);
                    // Untuk dua bahasa, hanya baris pertama yang diterjemahkan ulang.
                    let ids: Vec<(u64, String)> = subs.iter().map(|s| (s.0, if two { s.3.lines().next().unwrap_or("").to_string() } else { s.3.clone() })).collect();
                    self.background(
                        self.tf1(S::TranslateToBackground, to.clone()),
                        move |_, j| {
                            let lines: Vec<String> = ids.iter().map(|x| x.1.clone()).collect();
                            let v = crate::translate::translate(&cl, &lines, &to, &j.cancel, &|p| j.set(p))?;
                            Ok(ids.into_iter().zip(v).map(|((id, old), new)| (id, if two { format!("{old}\n{new}") } else { new })).collect())
                        },
                        Msg::Translated,
                    );
                }
                if ui.button(self.t(S::Cancel)).clicked() {
                    self.ask_translate = false;
                }
            });
        });
    }
    pub(crate) fn translated(&mut self, r: Result<Vec<(u64, String)>, String>) {
        match r {
            Ok(v) => {
                let commands: Vec<Command> = v.into_iter().filter(|(id, _)| self.p.clip(*id).is_some()).map(|(clip, t)| Command::SetText { clip, set: TextPatch { text: Some(t), ..Default::default() } }).collect();
                let n = commands.len();
                if n > 0 && self.run(Command::Batch { label: self.t(S::TranslatedBatch).into(), commands, atomic: true }).is_some() {
                    self.say(self.tf1(S::LinesTranslated, n));
                }
            }
            Err(e) => self.fail(e),
        }
    }

    // ---------- Adegan ----------

    pub(crate) fn split_scenes(&mut self, clip: u64) {
        let Some((_, m)) = self.origin(clip) else { return };
        let a = self.lib.asset(&m);
        crate::analysis::scenes(&self.lib, &a);
        self.want_scenes = Some(clip);
    }
    pub(crate) fn pending_scenes(&mut self) {
        let Some(clip) = self.want_scenes else { return };
        let Some((_, m)) = self.origin(clip) else {
            self.want_scenes = None;
            return;
        };
        let a = self.lib.asset(&m);
        if a.scenes.read().unwrap().is_some() {
            self.want_scenes = None;
            if let Some(v) = self.run(Command::SplitScenes { clip }) {
                match v["parts"].as_u64().unwrap_or(1) {
                    1 => self.say("Tidak ada pergantian adegan di klip ini"),
                    n => self.say(format!("Dipotong menjadi {n} adegan")),
                }
            }
        } else if !self.lib.is_running(&a, "scenes") {
            self.want_scenes = None;
        }
    }

    // ---------- Simpan gambar ----------

    pub(crate) fn save_still(&mut self) {
        if self.p.duration() == 0 {
            return self.fail("Timeline masih kosong");
        }
        let name = super::dialogs::safe_name(&format!("{} {}.png", self.p.name, super::clock(self.playhead).replace(':', ".")));
        let Some(f) = crate::sistem::save_as(&name, "Gambar PNG", "png", None) else { return };
        self.save_still_to(f);
    }
    pub fn save_still_to(&mut self, f: PathBuf) {
        let (p, at) = (self.p.clone(), self.playhead.min(self.p.duration() - 1));
        self.background(
            "Menyimpan gambar".into(),
            move |l, j| {
                crate::export::ensure_effects(&p, l, &j.cancel)?;
                let (w, h) = crate::export::canvas(&p, 1080);
                let b = crate::export::Renderer::new(&p, l, w, h)?.still(at)?;
                image::RgbaImage::from_raw(w, h, b).ok_or_else(|| anyhow::anyhow!("Gambar kosong"))?.save(&f)?;
                crate::sistem::publish(&f)?;
                Ok(())
            },
            Msg::Still,
        );
    }
}
