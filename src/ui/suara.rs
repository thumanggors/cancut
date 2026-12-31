//! Pustaka musik dan efek suara, pencarian daring, pemeriksaan hak cipta, dan teleprompter.
use super::lang::S;
use super::theme::{bold, icon_btn, pal, wide};
use super::{App, Msg, clock};
use crate::audio::{Mix, Mixer, Player};
use crate::commands::{Command, Editor, NoServices};
use crate::media::Job;
use crate::model::*;
use crate::musik::{Mood, SFX, SFX_GROUPS, Song};
use crate::pustaka::{Hit, Rights};
use anyhow::{Result, anyhow};
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Painter, Rect, RichText, pos2, vec2};
use egui_phosphor::regular as ic;
use std::path::Path;
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct Sounds {
    /// Pemutar contoh suara, terpisah dari pemutar timeline.
    player: Option<Player>,
    mixer: Arc<Mixer>,
    /// Contoh yang sedang disiapkan atau berbunyi, dan panjangnya bila sudah berbunyi.
    now: Option<(String, Option<Ticks>)>,
    mood: usize,
    group: usize,
    query: String,
    effects: bool,
    hits: Vec<Hit>,
    total: u64,
    page: u32,
    busy: bool,
    asked: bool,
    rights: Option<Vec<(String, Rights, String)>>,
    checking: bool,
    pub song: usize,
}
pub(crate) struct Prompter {
    pub text: String,
    /// Kata per menit.
    speed: f32,
    size: f32,
    /// Mulai dicoba tanpa merekam (detik layar).
    trial: Option<f64>,
}
impl Default for Prompter {
    fn default() -> Self {
        Prompter { text: String::new(), speed: 130.0, size: 24.0, trial: None }
    }
}

/// Cara mendapatkan satu suara; dijalankan di latar.
type Make = Box<dyn FnOnce(&Path, &Job) -> Result<Media> + Send>;

fn song(s: Song) -> Make {
    Box::new(move |d, _| crate::derive::sound(d, &s.id(), &format!("{} ({})", s.name(), s.mood.label()), || s.render()))
}
fn effect(i: usize) -> Make {
    Box::new(move |d, _| crate::derive::sound(d, &format!("efek-{i}-{}", SFX[i].name.to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-")), SFX[i].name, || SFX[i].render()))
}
fn online(h: Hit) -> Make {
    Box::new(move |d, j| crate::pustaka::fetch(&h, &d.join("daring"), &j.cancel, &|p| j.set(p)))
}

impl App {
    /// Hentikan contoh suara yang sedang berbunyi.
    pub(crate) fn hush(&mut self) {
        self.sounds.now = None;
        if let Some(p) = &self.sounds.player {
            p.pause();
        }
    }
    fn sample(&mut self, key: &str, make: Make) {
        let same = self.sounds.now.as_ref().is_some_and(|n| n.0 == key);
        self.hush();
        if same {
            return;
        }
        self.player.pause();
        self.sounds.now = Some((key.into(), None));
        let (dir, mixer, k) = (self.made_dir(), self.sounds.mixer.clone(), key.to_string());
        self.background(
            "Menyiapkan contoh suara".into(),
            move |l, j| {
                let m = make(&dir, j)?;
                l.wait_ready(&l.asset(&m), &j.cancel)?;
                let mut e = Editor::new(Project::new("contoh", "contoh"));
                let id = e.apply(&Command::AddMedia { media: m }, &NoServices)?["media"].as_u64().ok_or_else(|| anyhow!("Suaranya tidak bisa diputar"))?;
                e.apply(&Command::AddClip { media: id, track: None, start: Some(0.0), src_in: None, src_out: None }, &NoServices)?;
                Ok((Arc::new(mixer.build(e.project(), l, true)?), e.project().duration()))
            },
            move |r| Msg::Sample(k, r),
        );
    }
    pub(crate) fn sampled(&mut self, key: String, r: Result<(Arc<Mix>, Ticks), String>) {
        // Pengguna sudah menekan yang lain.
        if self.sounds.now.as_ref().is_none_or(|n| n.0 != key) {
            return;
        }
        match r {
            Ok((m, len)) => {
                let on = self.sound;
                let p = self.sounds.player.get_or_insert_with(|| Player::new(on));
                p.set_mix(m);
                p.play(0);
                self.sounds.now = Some((key, Some(len)));
            }
            Err(e) => {
                self.sounds.now = None;
                self.fail(e);
            }
        }
    }
    /// Contoh berhenti sendiri di ujungnya, dan saat timeline diputar.
    pub(crate) fn watch_sample(&mut self, ctx: &egui::Context) {
        let Some((_, Some(len))) = self.sounds.now else { return };
        if self.player.playing() || self.sounds.player.as_ref().is_none_or(|p| p.position() >= len) {
            self.hush();
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    fn place(&mut self, name: &str, make: Make) {
        self.hush();
        let (at, dir) = (self.playhead, self.made_dir());
        self.background(format!("Menyiapkan {name}"), move |_, j| Ok(vec![(at, make(&dir, j)?)]), Msg::Spoken);
    }
    /// Satu baris suara: putar contoh, nama, keterangan, dan tombol tambah.
    fn sound_row(&mut self, ui: &mut egui::Ui, key: &str, name: &str, about: &str, tip: &str, make: impl Fn() -> Make) {
        let c = pal(ui.ctx());
        let now = self.sounds.now.as_ref().filter(|n| n.0 == key).map(|n| n.1);
        egui::Frame::new().fill(if now.is_some() { c.raised } else { Color32::TRANSPARENT }).corner_radius(6).inner_margin(egui::Margin::symmetric(4, 2)).show(ui, |ui| {
            ui.horizontal(|ui| {
                match now {
                    Some(None) => {
                        ui.add_sized(super::theme::finger(ui), egui::Spinner::new().size(16.0));
                    }
                    _ => {
                        if icon_btn(ui, true, if now.is_some() { ic::STOP } else { ic::PLAY }, &format!("{} {name}", if now.is_some() { "Hentikan" } else { "Dengar" }), "") {
                            self.sample(key, make());
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_btn(ui, true, ic::PLUS, &format!("Pakai {name}"), "taruh di garis putar") {
                        self.place(name, make());
                    }
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(egui::Label::new(name).truncate()).on_hover_text(tip);
                        ui.add(egui::Label::new(RichText::new(about).color(c.dim).small()).truncate());
                    });
                });
            });
        });
    }
    fn chips(ui: &mut egui::Ui, names: &[&str], cur: &mut usize) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (i, n) in names.iter().enumerate() {
                ui.selectable_value(cur, i, *n);
            }
        });
    }
    fn search_box(&mut self, ui: &mut egui::Ui) -> String {
        let hint = format!("{} {}", ic::MAGNIFYING_GLASS, self.t(S::SearchHint));
        let r = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(hint).desired_width(ui.available_width() - 8.0));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, self.t(S::SearchA11y)));
        self.search.trim().to_lowercase()
    }

    pub(super) fn music_library(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label(RichText::new(self.t(S::MusicDesc)).color(c.dim).small());
        let q = self.search_box(ui);
        if q.is_empty() {
            Self::chips(ui, &Mood::ALL.map(Mood::label), &mut self.sounds.mood);
        }
        let mood = Mood::ALL[self.sounds.mood];
        egui::ScrollArea::vertical().id_salt(("musik", self.sounds.mood)).auto_shrink(false).show(ui, |ui| {
            for s in Song::all().into_iter().filter(|s| if q.is_empty() { s.mood == mood } else { format!("{} {}", s.name(), s.mood.label()).to_lowercase().contains(&q) }) {
                self.sound_row(ui, &s.id(), s.name(), &format!("{} · {:.0} BPM · {}", s.mood.label(), s.bpm(), clock(ticks(s.seconds() as f64))), self.t(S::CanCutMusic), || song(s));
            }
        });
    }
    pub(super) fn sfx_library(&mut self, ui: &mut egui::Ui) {
        let q = self.search_box(ui);
        if q.is_empty() {
            Self::chips(ui, &SFX_GROUPS, &mut self.sounds.group);
        }
        let g = self.sounds.group;
        egui::ScrollArea::vertical().id_salt(("efek-suara", g)).auto_shrink(false).show(ui, |ui| {
            for (i, x) in SFX.iter().enumerate().filter(|(_, x)| if q.is_empty() { x.group == g } else { format!("{} {}", x.name, SFX_GROUPS[x.group]).to_lowercase().contains(&q) }) {
                self.sound_row(ui, &format!("efek{i}"), x.name, &format!("{} · {:.1} dtk", SFX_GROUPS[x.group], x.seconds()), self.t(S::CanCutSfx), || effect(i));
            }
        });
    }

    // ---------- Daring ----------

    fn search_online(&mut self, page: u32) {
        let (q, music) = (self.sounds.query.clone(), !self.sounds.effects);
        (self.sounds.busy, self.sounds.page) = (true, page);
        self.background(self.t(S::SearchOnlineBg).into(), move |_, _| crate::pustaka::search(&q, music, page), Msg::Hits);
    }
    pub(crate) fn hits(&mut self, r: Result<(Vec<Hit>, u64), String>) {
        let s = &mut self.sounds;
        (s.busy, s.asked) = (false, true);
        match r {
            Ok((v, n)) => {
                if s.page <= 1 {
                    s.hits.clear();
                }
                s.total = n;
                s.hits.extend(v);
            }
            Err(e) => self.fail(e),
        }
    }
    pub(super) fn sound_online(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label(RichText::new(self.t(S::OnlineDesc)).color(c.dim).small());
        let song_l = self.t(S::Song);
        let effect_l = self.t(S::Effect);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.sounds.effects, false, song_l);
            ui.selectable_value(&mut self.sounds.effects, true, effect_l);
        });
        let mut go = false;
        ui.horizontal(|ui| {
            let w = ui.available_width() - 66.0;
            let hint = self.t(S::SearchHintExample);
            let r = ui.add(egui::TextEdit::singleline(&mut self.sounds.query).hint_text(hint).desired_width(w));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, self.t(S::SearchOnlineA11y)));
            go = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            go |= ui.add_enabled(!self.sounds.busy, egui::Button::new(self.t(S::Search))).clicked();
        });
        if go && !self.sounds.busy && !self.sounds.query.trim().is_empty() {
            self.search_online(1);
        }
        if self.sounds.busy {
            ui.spinner();
        } else if self.sounds.asked && self.sounds.hits.is_empty() {
            ui.label(RichText::new(self.t(S::NotFoundEnglish)).color(c.dim));
        }
        let hits = self.sounds.hits.clone();
        egui::ScrollArea::vertical().id_salt("daring").auto_shrink(false).show(ui, |ui| {
            for h in &hits {
                self.sound_row(ui, &h.url, &h.title, &format!("{} · {} · {}", h.creator, h.license, clock(ticks(h.seconds as f64))), &h.credit, || online(h.clone()));
            }
            if !hits.is_empty() && (hits.len() as u64) < self.sounds.total && !self.sounds.busy && ui.button(self.t(S::ShowMore)).clicked() {
                self.search_online(self.sounds.page + 1);
            }
        });
    }

    // ---------- Hak cipta ----------

    pub(crate) fn checked(&mut self, r: Result<Vec<(String, Rights, String)>, String>) {
        self.sounds.checking = false;
        match r {
            Ok(v) => self.sounds.rights = Some(v),
            Err(e) => self.fail(e),
        }
    }
    pub(super) fn copyright(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label(RichText::new(self.t(S::CheckLicenseDesc)).color(c.dim));
        if wide(ui, !self.sounds.checking, if self.sounds.checking { self.t(S::Checking) } else { self.t(S::CheckCopyright) }) {
            let used: std::collections::BTreeSet<u64> = self.p.all_clips().iter().filter(|c| !c.muted).filter_map(|c| c.media_id()).collect();
            let v: Vec<Media> = self.p.media.iter().filter(|m| m.has_audio && used.contains(&m.id)).cloned().collect();
            let dir = self.made_dir();
            self.sounds.checking = true;
            self.background(self.t(S::CheckCopyrightBg).into(), move |_, _| Ok(v.iter().map(|m| crate::pustaka::rights(m, &[&dir])).zip(&v).map(|((r, s), m)| (m.name.clone(), r, s)).collect()), Msg::Rights);
        }
        let Some(v) = self.sounds.rights.clone() else { return };
        if v.is_empty() {
            ui.label(self.t(S::NoAudioTimeline));
        }
        egui::ScrollArea::vertical().id_salt("hak").auto_shrink([false, true]).show(ui, |ui| {
            for (n, r, s) in &v {
                let (icon, col, l) = match r {
                    Rights::Own => (ic::CHECK_CIRCLE, c.ok, self.t(S::SafeUse)),
                    Rights::Credit => (ic::INFO, c.accent, self.t(S::CreditUse)),
                    Rights::Unknown => (ic::QUESTION, c.dim, self.t(S::UnknownUse)),
                    Rights::Risk => (ic::WARNING, c.danger, self.t(S::RiskUse)),
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon).color(col).size(17.0));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add(egui::Label::new(bold(n)).truncate());
                        ui.label(RichText::new(l).color(col).small());
                        ui.add(egui::Label::new(RichText::new(s).color(c.dim).small()).wrap());
                    });
                });
            }
            let credit: Vec<&str> = v.iter().filter(|x| x.1 == Rights::Credit).map(|x| x.2.as_str()).collect();
            if !credit.is_empty() && ui.button(self.tf1(S::CopyCreditList, ic::COPY)).on_hover_text(self.t(S::PasteInCaption)).clicked() {
                ui.ctx().copy_text(credit.join("\n"));
                self.say(self.t(S::CreditCopied));
            }
            ui.label(RichText::new(self.t(S::NotScannerNote)).color(c.dim).small());
        });
    }

    // ---------- Rekam dan teleprompter ----------

    pub(super) fn record_tab(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label(RichText::new(self.t(S::RecordDesc)).color(c.dim));
        let now = self.recorder.as_ref().map(|r| (r.1.seconds(), r.1.level()));
        if let Some((s, l)) = now {
            ui.label(bold(format!("{} {:.1} dtk", ic::RECORD, s)).color(c.danger).size(16.0));
            ui.add(egui::ProgressBar::new(l.min(1.0)).desired_height(6.0));
            ui.ctx().request_repaint();
        }
        if wide(ui, true, if now.is_some() { self.t(S::StopAndSave) } else { self.t(S::StartRecording) }) {
            self.prompter.trial = None;
            self.toggle_record();
        }
        ui.separator();
        ui.label(bold(self.t(S::Teleprompter)));
        let hint = self.t(S::TeleprompterHint);
        let r = ui.add(egui::TextEdit::multiline(&mut self.prompter.text).desired_rows(5).desired_width(f32::INFINITY).hint_text(hint));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, self.t(S::TeleprompterA11y)));
        ui.horizontal(|ui| {
            ui.label(self.t(S::ReadingSpeed));
            ui.spacing_mut().slider_width = (ui.available_width() - 110.0).max(50.0);
            let wpm = self.t(S::WordsPerMinuteSuffix);
            ui.add(egui::Slider::new(&mut self.prompter.speed, 60.0..=260.0).fixed_decimals(0).suffix(wpm));
        });
        ui.horizontal(|ui| {
            ui.label(self.t(S::LetterSize));
            ui.spacing_mut().slider_width = (ui.available_width() - 60.0).max(50.0);
            ui.add(egui::Slider::new(&mut self.prompter.size, 14.0..=48.0).fixed_decimals(0));
        });
        let on = self.prompter.trial.is_some();
        let trial_l = if on { self.t(S::StopTrial) } else { self.t(S::TryScroll) };
        if ui.add_enabled(!self.prompter.text.trim().is_empty() && now.is_none(), egui::Button::new(trial_l)).clicked() {
            self.prompter.trial = (!on).then(|| ui.input(|i| i.time));
        }
    }
    /// Naskah yang bergulir di atas pratinjau.
    pub(super) fn prompter_view(&mut self, ui: &egui::Ui, rect: Rect, paint: &Painter) {
        let words = self.prompter.text.split_whitespace().count();
        let now = ui.input(|i| i.time);
        let at = match (&self.recorder, self.prompter.trial) {
            (Some(r), _) => r.1.seconds(),
            (None, Some(t)) => now - t,
            _ => return,
        };
        if words == 0 {
            return;
        }
        let k = (at as f32 * self.prompter.speed / 60.0) / words as f32;
        if k > 1.15 && self.recorder.is_none() {
            self.prompter.trial = None;
        }
        let b = Rect::from_min_size(rect.min, vec2(rect.width(), rect.height() * 0.5));
        let p = paint.with_clip_rect(b);
        p.rect_filled(b, 0, Color32::from_black_alpha(165));
        let g = p.layout(self.prompter.text.clone(), FontId::new(self.prompter.size, FontFamily::Name("bold".into())), Color32::WHITE, b.width() - 44.0);
        // Baris yang dibaca selalu berada di sepertiga atas, dekat kamera.
        let line = b.top() + b.height() * 0.38;
        p.galley(pos2(b.left() + 26.0, line - g.size().y * k), g, Color32::WHITE);
        p.text(pos2(b.left() + 6.0, line + self.prompter.size * 0.6), Align2::LEFT_CENTER, ic::CARET_RIGHT, FontId::proportional(16.0), Color32::from_rgb(92, 235, 245));
        ui.ctx().request_repaint();
    }
}
