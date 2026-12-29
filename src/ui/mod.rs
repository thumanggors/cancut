//! Tampilan CanCut.
mod agent_panel;
mod awal;
mod cards;
mod cloud;
mod dialogs;
mod gaya;
mod home;
mod inspector;
mod jobs;
mod konversi;
mod naskah;
mod panels;
mod pohon;
mod ponsel;
mod preview;
mod rasio;
mod rias;
mod shortcuts;
mod suara;
pub mod theme;
mod timeline;
mod updates;
pub use awal::Start;
pub use panels::srt;
pub use ponsel::Sheet;

use crate::agent::Agent;
use crate::audio::{Mixer, Player};
use crate::commands::{ClipPatch, Command, Editor};
use crate::media::{LibServices, Library};
use crate::model::*;
use crate::sistem;
use crate::store::{self, Entry, Store};
use eframe::egui::{self, Align2, Key, Modifiers, RichText, vec2};
use egui_phosphor::regular as ic;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use dialogs::safe_name;
use theme::{bold, modal, pal};

pub struct Options {
    pub data: PathBuf,
    pub cache: PathBuf,
    pub sound: bool,
    pub open: Vec<PathBuf>,
    /// Kunci publik untuk memeriksa pembaruan.
    pub update_key: Vec<u8>,
    pub account: Arc<crate::akun::Account>,
}
impl Default for Options {
    fn default() -> Self {
        Options { data: store::data_dir(), cache: store::cache_dir(), sound: true, open: vec![], update_key: crate::update::release_key(), account: Default::default() }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tab {
    Media,
    Audio,
    Text,
    Sticker,
    Effect,
    Transition,
    Subtitle,
    Filter,
    Adjust,
    Agent,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    Picture,
    Audio,
    Speed,
    Anim,
    Color,
    Effects,
}

/// Mode khusus saat mengeklik di pratinjau.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Pick {
    None,
    /// Tarik kotak di sekitar objek yang akan dilacak.
    Track(u64, Goal),
    /// Kuas potong latar.
    Cut(u64),
    /// Kuas bentuk.
    Mold(u64),
    /// Letak cahaya tambahan.
    Light(u64),
    /// Klik warna untuk chroma key.
    Color(u64),
}

/// Untuk apa hasil pelacakan dipakai.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Goal {
    /// Disimpan sebagai pelacak yang bisa diikuti teks atau klip lain.
    Follow,
    /// Potongan kuas ikut bergerak.
    Paint,
    /// Kamera dikunci pada posisi objek di waktu ini.
    Lock(Ticks),
}

/// Untuk apa file yang sedang dipilih pengguna.
#[derive(Clone, Copy)]
pub(crate) enum Want {
    Media,
    Relink(u64),
    Lut(Option<u64>),
    Project,
    /// File JSON client OAuth dari Google Cloud.
    Client,
    /// Proyek baru dari kartu di beranda.
    Start(Start),
    /// Huruf tambahan, langsung dipakai klip ini.
    Font(Option<u64>),
    Captions,
    /// File untuk diubah formatnya.
    Convert,
    /// Langsung ditaruh di timeline (HP); benar = sebagai overlay.
    Place(bool),
}
const PHOTO: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "avif"];
const MEDIA: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "m4v", "ts", "mts", "wmv", "flv", "3gp", "mp3", "wav", "m4a", "aac", "flac", "ogg", "opus", "wma", "png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "avif"];

const CONVERT: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "m4v", "ts", "mts", "wmv", "flv", "3gp", "gif", "mp3", "wav", "m4a", "aac", "flac", "ogg", "opus", "wma"];

pub(crate) enum Msg {
    Media(u64, Result<Media, String>),
    Relink(u64, Result<Media, String>),
    Tracked(u64, Goal, Result<Vec<TrackSample>, String>),
    Models(Result<Vec<String>, String>),
    Prices,
    Derived { clip: u64, kind: crate::derive::Kind, origin: jobs::Origin, r: Result<Media, String> },
    Frozen { clip: u64, at: Ticks, r: Result<Media, String> },
    Reframed { clip: u64, origin: jobs::Origin, r: Result<Vec<(Ticks, f32, f32)>, String> },
    Spoken(Result<Vec<(Ticks, Media)>, String>),
    Translated(Result<Vec<(u64, String)>, String>),
    Still(Result<(), String>),
    Login(bool),
    /// Versi baru ditemukan dan sedang diunduh.
    Updating(String),
    /// Kode login Google untuk diketik pengguna.
    Code(Arc<AtomicBool>, crate::akun::Code),
    Signed(Arc<AtomicBool>, Result<crate::akun::Profile, String>),
    Shelf(Result<(Vec<crate::awan::Item>, Option<crate::awan::Space>), String>),
    Sent(String, Result<crate::awan::Sent, String>),
    Fetched(Result<Box<crate::awan::Fetched>, String>),
    Removed(Result<(), String>),
    /// Sampul proyek selesai dibuat atau diunduh.
    Cover(bool),
    Updated(Result<Option<(crate::update::Release, PathBuf)>, String>),
    /// Contoh suara dari pustaka siap diputar.
    Sample(String, Result<(Arc<crate::audio::Mix>, Ticks), String>),
    Hits(Result<(Vec<crate::pustaka::Hit>, u64), String>),
    Rights(Result<Vec<(String, crate::pustaka::Rights, String)>, String>),
    Lyrics(u64, Result<Vec<(Ticks, Ticks, String)>, String>),
    /// Media dari tombol + dan Overlay di HP.
    Placed(u64, bool, Result<Vec<Media>, String>),
}

pub(crate) struct Toast {
    text: String,
    error: bool,
    until: Instant,
}

pub struct App {
    pub(crate) store: Store,
    pub settings: store::Settings,
    pub lib: Arc<Library>,
    pub editor: Arc<Mutex<Editor>>,
    /// Potret proyek untuk frame ini.
    pub p: Arc<Project>,
    pub in_project: bool,
    entries: Vec<Entry>,
    seen_revision: u64,
    mix_state: (u64, u64),
    pub(crate) player: Player,
    mixer: Arc<Mixer>,
    pub playhead: Ticks,
    pub selection: Vec<u64>,
    pub(crate) range_selection: Option<(Ticks, Ticks)>,
    pub(crate) range_anchor: Option<Ticks>,
    pub(crate) marquee_drag: Option<(egui::Pos2, egui::Pos2)>,
    pub(crate) blade_mode: bool,
    pub tab: Tab,
    pub side: Side,
    /// Kategori yang terbuka di tiap tab kiri, dan sub-halaman di panel kanan.
    pub(crate) sub: HashMap<Tab, usize>,
    pub(crate) page: HashMap<Side, usize>,
    /// Isi kolom cari di tab efek, filter, dan transisi.
    pub(crate) search: String,
    /// Pratinjau memenuhi layar.
    pub(crate) full: bool,
    pub(crate) pick: Pick,
    pub(crate) preview: Option<preview::Preview>,
    pub(crate) tl: timeline::Timeline,
    pub(crate) tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub(crate) toast: Option<Toast>,
    pub agent: Arc<Agent>,
    pub(crate) agent_ui: agent_panel::AgentUi,
    pub export: dialogs::ExportUi,
    pub(crate) show_settings: bool,
    pub(crate) shortcut_capture: Option<&'static str>,
    pub(crate) shortcut_message: Option<String>,
    pub(crate) show_licenses: bool,
    crashed: Vec<String>,
    pub(crate) families: Vec<String>,
    confirm_delete: Option<Entry>,
    importing: usize,
    /// Bertambah tiap kali sebuah proyek dibuka.
    opened: u64,
    /// Proyek dari kartu beranda yang medianya masih dibaca.
    starting: Option<(Start, Vec<PathBuf>)>,
    /// Subtitle menunggu transkrip klip-klip ini.
    pub(crate) want_subtitle: Option<Vec<u64>>,
    /// Klip yang menunggu analisis adegan.
    pub(crate) want_scenes: Option<u64>,
    pub(crate) data: PathBuf,
    pub(crate) speech: jobs::Speech,
    pub(crate) recorder: Option<(Ticks, crate::record::Recorder)>,
    pub(crate) translate_to: String,
    pub(crate) translate_two: bool,
    pub(crate) ask_translate: bool,
    /// Kalimat yang dicoret di transkrip sebuah klip.
    pub(crate) struck: (u64, BTreeSet<Ticks>),
    pub(crate) updates: updates::Updates,
    want: Option<Want>,
    /// Layar kecil: tata letak HP dipakai.
    pub(crate) small: bool,
    pub sheet: Option<Sheet>,
    pub(crate) awan: cloud::CloudUi,
    covers: home::Covers,
    prompt: Option<home::Prompt>,
    trash: Vec<Entry>,
    #[cfg(target_os = "android")]
    keyboard: sistem::Keyboard,
    #[cfg(target_os = "android")]
    light_icons: Option<bool>,
    logo: egui::TextureHandle,
    sound: bool,
    pub(crate) rias: rias::State,
    pub(crate) sounds: suara::Sounds,
    pub(crate) prompter: suara::Prompter,
    pub(crate) naskah: naskah::State,
    pub(crate) konversi: konversi::State,
    /// Klip yang diketuk menambah pilihan, bukan menggantinya (HP).
    pub(crate) multi: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, o: Options) -> anyhow::Result<App> {
        theme::setup(&cc.egui_ctx);
        let store = Store::new(o.data.clone())?;
        let settings = store.settings();
        theme::apply(&cc.egui_ctx, &settings.theme);
        theme::apply_accent(&cc.egui_ctx, &settings.accent);
        let lib = Library::new(o.cache)?;
        let ctx = cc.egui_ctx.clone();
        *lib.notify.write().unwrap() = Some(Box::new(move || ctx.request_repaint()));
        let crashed = store.crashed();
        let editor = Arc::new(Mutex::new(Editor::new(Project::new("kosong", "Tanpa judul"))));
        let (tx, rx) = channel();
        crate::media::set_proxy(settings.proxy);
        crate::text::use_fonts(o.data.join("huruf"));
        let mut preview = cc.wgpu_render_state.as_ref().map(preview::Preview::new);
        let families = preview.as_mut().map(|p| p.families()).unwrap_or_default();
        let first = editor.lock().unwrap().snapshot();
        let mut app = App {
            p: first,
            agent: Agent::new(editor.clone(), lib.clone()),
            entries: store.list(),
            agent_ui: agent_panel::AgentUi::new(&settings),
            export: Default::default(),
            store,
            settings,
            lib,
            editor,
            in_project: false,
            seen_revision: 0,
            mix_state: (u64::MAX, 0),
            player: Player::new(o.sound),
            mixer: Default::default(),
            playhead: 0,
            selection: vec![],
            range_selection: None,
            range_anchor: None,
            marquee_drag: None,
            blade_mode: false,
            tab: Tab::Media,
            side: Side::Picture,
            pick: Pick::None,
            preview,
            tl: Default::default(),
            tx,
            rx,
            toast: None,
            show_settings: false,
            shortcut_capture: None,
            shortcut_message: None,
            show_licenses: false,
            crashed,
            families,
            confirm_delete: None,
            importing: 0,
            opened: 0,
            starting: None,
            want_subtitle: None,
            want_scenes: None,
            speech: Default::default(),
            recorder: None,
            translate_to: "Inggris".into(),
            translate_two: false,
            ask_translate: false,
            struck: Default::default(),
            sub: HashMap::new(),
            page: HashMap::new(),
            search: String::new(),
            full: false,
            want: None,
            small: false,
            sheet: None,
            awan: cloud::CloudUi::new(o.account, &o.data),
            data: o.data,
            covers: Default::default(),
            prompt: None,
            trash: vec![],
            #[cfg(target_os = "android")]
            keyboard: Default::default(),
            #[cfg(target_os = "android")]
            light_icons: None,
            updates: updates::Updates::new(o.update_key),
            sound: o.sound,
            rias: Default::default(),
            sounds: Default::default(),
            prompter: Default::default(),
            naskah: Default::default(),
            konversi: Default::default(),
            multi: false,
            logo: {
                let i = logo();
                cc.egui_ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba), egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)))
            },
        };
        #[cfg(target_os = "android")]
        {
            sistem::attach(&cc.egui_ctx);
            // Android menutup aplikasi tanpa pamit, jadi itu bukan tanda ada yang rusak.
            app.crashed.clear();
        }
        if !o.open.is_empty() {
            app.new_project();
            app.import(o.open);
        }
        Ok(app)
    }

    // ---------- Aksi ----------

    pub(crate) fn say(&mut self, t: impl Into<String>) {
        self.toast = Some(Toast { text: t.into(), error: false, until: Instant::now() + Duration::from_secs(4) });
    }
    pub(crate) fn fail(&mut self, t: impl Into<String>) {
        self.toast = Some(Toast { text: t.into(), error: true, until: Instant::now() + Duration::from_secs(8) });
    }
    pub fn run(&mut self, c: Command) -> Option<Value> {
        self.run_merged(c, None)
    }
    pub(crate) fn run_merged(&mut self, c: Command, key: Option<String>) -> Option<Value> {
        let sv = LibServices(self.lib.clone());
        let r = self.editor.lock().unwrap().apply_merged(&c, &sv, key);
        self.p = self.editor.lock().unwrap().snapshot();
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.fail(format!("{e:#}"));
                None
            }
        }
    }
    pub(crate) fn patch(&mut self, clip: u64, set: ClipPatch, key: &str) {
        self.run_merged(Command::SetClip { clip, set }, Some(format!("{clip}-{key}")));
    }
    /// Ubah properti; bila sudah punya keyframe, pasang keyframe di posisi sekarang.
    pub(crate) fn set_prop(&mut self, clip: u64, prop: Prop, v: f32, group: &str) {
        let Some(c) = self.p.clip(clip) else { return };
        let key = Some(format!("{clip}-{group}"));
        if c.keys.contains_key(&prop) {
            self.run_merged(Command::SetKeyframe { clip, prop, at: secs(self.playhead), value: v, ease: ease_at(c, prop, self.playhead) }, key);
            return;
        }
        let mut s = ClipPatch::default();
        match prop {
            Prop::X => s.x = Some(v),
            Prop::Y => s.y = Some(v),
            Prop::Scale => s.scale = Some(v),
            Prop::Rotation => s.rotation = Some(v),
            Prop::Opacity => s.opacity = Some(v),
            Prop::Volume => s.volume = Some(v),
            _ => {
                let mut k = c.color;
                k.set(prop, v);
                s.color = Some(k);
            }
        }
        self.run_merged(Command::SetClip { clip, set: s }, key);
    }
    pub(crate) fn seal(&self) {
        self.editor.lock().unwrap().seal();
    }
    /// Mulai analisis yang dibutuhkan klip-klip di proyek ini, juga sesudah proyek dibuka lagi.
    fn prepare(&self) {
        for c in self.p.all_clips() {
            let Some(m) = c.media_id().and_then(|m| self.p.media(m)) else { continue };
            let wants = [c.needs_matte(), c.figure.needs_faces(), c.stabilize > 0.0, c.denoise_audio && !c.muted];
            if !wants.contains(&true) || !std::path::Path::new(&m.path).exists() {
                continue;
            }
            let a = self.lib.asset(m);
            for (on, start) in wants.into_iter().zip([crate::matte::start, crate::wajah::start, crate::analysis::stabilize, crate::audio::denoise] as [fn(&Arc<Library>, &Arc<crate::media::Asset>); 4]) {
                if on {
                    start(&self.lib, &a);
                }
            }
        }
    }
    /// Periksa file di latar, lalu taruh di timeline.
    pub fn place_files(&mut self, v: Vec<PathBuf>, over: bool) {
        let at = self.opened;
        self.background("Menambahkan klip".into(), move |_, _| v.iter().map(|p| crate::media::probe(p)).collect::<anyhow::Result<Vec<Media>>>(), move |r| Msg::Placed(at, over, r));
    }
    /// Taruh media baru di ujung track utama, atau di atasnya sebagai overlay pada garis putar.
    fn place_media(&mut self, v: Vec<Media>, over: bool) {
        let key = Some(format!("tambah-{}", self.editor.lock().unwrap().revision));
        let mut at = self.playhead;
        let mut last = None;
        for m in v {
            self.lib.asset(&m);
            let seen = m.kind != MediaKind::Audio;
            let Some(id) = self.run_merged(Command::AddMedia { media: m }, key.clone()).and_then(|v| v["media"].as_u64()) else { break };
            let lift = over && seen;
            let track = if !lift {
                None
            } else {
                let len = self.p.media(id).map_or(5 * TPS, |m| if m.kind == MediaKind::Image { 5 * TPS } else { m.duration });
                let free = self.p.tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.locked).skip(1).find(|t| t.clips.iter().all(|c| c.content != Content::Adjust && (c.end() <= at || c.start >= at + len))).map(|t| t.id);
                free.or_else(|| self.run_merged(Command::AddTrack { kind: TrackKind::Video }, key.clone()).and_then(|v| v["track"].as_u64()))
            };
            let start = if over || !seen { Some(secs(at)) } else { None };
            let Some(c) = self.run_merged(Command::AddClip { media: id, track, start, src_in: None, src_out: None }, key.clone()) else { break };
            last = c["clip"].as_u64();
            if lift && let Some(clip) = last {
                self.run_merged(Command::SetClip { clip, set: ClipPatch { scale: Some(0.6), ..Default::default() } }, key.clone());
                at = c["end"].as_f64().map_or(at, ticks);
            }
        }
        if let Some(id) = last {
            self.editor.lock().unwrap().relabel(if over { "Tambah overlay" } else { "Tambah klip" });
            self.selection = vec![id];
            self.sheet = None;
            if !over && let Some(c) = self.p.clip(id) {
                self.seek(c.start);
            }
        }
        self.seal();
    }
    pub(crate) fn turn(&mut self, id: u64) {
        let Some(c) = self.p.clip(id) else { return };
        let now = c.value(Prop::Rotation, self.playhead);
        let v = ((now / 90.0).round() * 90.0 + 90.0 + 180.0).rem_euclid(360.0) - 180.0;
        self.set_prop(id, Prop::Rotation, v, "putar-90");
        self.seal();
    }
    /// Potong semua track yang tidak terkunci di garis putar.
    pub(crate) fn split_all(&mut self) {
        self.run(Command::SplitClip { clip: None, at: secs(self.playhead) });
    }
    /// Gabungkan klip terpilih menjadi satu klip.
    pub(crate) fn group(&mut self) {
        if self.selection.len() < 2 {
            return self.fail("Pilih dua klip atau lebih dulu");
        }
        if let Some(id) = self.run(Command::GroupClips { clips: self.selection.clone() }).and_then(|v| v["clip"].as_u64()) {
            self.selection = vec![id];
            self.multi = false;
        }
    }
    pub(crate) fn ungroup(&mut self) {
        let Some(id) = self.selection.iter().copied().find(|c| self.p.clip(*c).is_some_and(|c| matches!(c.content, Content::Group(_)))) else {
            return self.fail("Pilih klip gabungan dulu");
        };
        self.run(Command::Ungroup { clip: id });
    }
    pub(crate) fn merge(&mut self) {
        let n = self.selection.len();
        if n < 2 {
            return self.fail("Pilih dua klip atau lebih di track yang sama");
        }
        if let Some(v) = self.run(Command::MergeClips { clips: self.selection.clone() }) {
            self.selection = v["clips"].as_array().map(|v| v.iter().filter_map(|v| v.as_u64()).collect()).unwrap_or_default();
            self.multi = false;
            self.say(if v["joined"].as_u64().unwrap_or(0) > 0 { "Potongan yang bersambung disatukan lagi" } else { "Klip dirapatkan tanpa celah. Untuk menjadikannya satu, pakai Klip gabungan." });
        }
    }
    pub(crate) fn split_screen(&mut self, layout: Layout) {
        let ids: Vec<u64> = self.selection.iter().copied().filter(|c| self.p.clip(*c).is_some_and(|c| c.media_id().is_some())).collect();
        if self.run(Command::SplitScreen { clips: ids, layout, gap: 0.01 }).is_some() {
            self.multi = false;
        }
    }
    pub(crate) fn toggle_pack(&mut self) {
        self.settings.pack = !self.settings.pack;
        self.save_settings();
        self.say(if self.settings.pack { "Magnet track utama menyala" } else { "Magnet track utama mati" });
    }
    pub(crate) fn toggle_snap(&mut self) {
        self.settings.snap = !self.settings.snap;
        self.save_settings();
        self.say(if self.settings.snap { "Snap menyala" } else { "Snap mati" });
    }
    pub fn undo(&mut self) {
        let l = self.editor.lock().unwrap().undo();
        if let Some(l) = l {
            self.say(format!("Diurungkan: {l}"));
        }
    }
    pub fn redo(&mut self) {
        let l = self.editor.lock().unwrap().redo();
        if let Some(l) = l {
            self.say(format!("Diulangi: {l}"));
        }
    }
    pub fn seek(&mut self, t: Ticks) {
        self.playhead = t.clamp(0, self.p.duration());
        if self.player.playing() {
            self.player.play(self.playhead);
        }
    }
    pub fn toggle_play(&mut self) {
        if self.player.playing() {
            self.player.pause();
        } else if self.p.duration() > 0 {
            if self.playhead >= self.p.duration() - self.p.frame_ticks() {
                self.playhead = 0;
            }
            self.player.play(self.playhead);
        }
    }
    pub fn split(&mut self) {
        let at = secs(self.playhead);
        let ids: Vec<u64> = self.selection.iter().copied().filter(|c| self.p.clip(*c).is_some_and(|c| self.playhead > c.start && self.playhead < c.end())).collect();
        if ids.is_empty() {
            self.run(Command::SplitClip { clip: None, at });
        } else {
            let commands = ids.into_iter().map(|c| Command::SplitClip { clip: Some(c), at }).collect();
            self.run(Command::Batch { label: "Potong klip".into(), commands, atomic: true });
        }
    }
    pub(crate) fn delete(&mut self, ripple: bool) {
        if let Some((start, end)) = self.range_selection.take() {
            self.range_anchor = None;
            self.marquee_drag = None;
            if end > start {
                self.run(Command::DeleteRange { start: secs(start), end: secs(end), ripple });
                self.selection.retain(|c| self.p.clip(*c).is_some());
                if ripple {
                    self.playhead = self.playhead.min(start);
                }
            }
            return;
        }
        if !self.selection.is_empty() {
            let clips = std::mem::take(&mut self.selection);
            let ripple = ripple || self.packed(&clips);
            self.run(Command::DeleteClips { clips, ripple });
        }
    }
    /// Pasang penanda di garis putar, atau lepas bila sudah ada di sana.
    pub fn toggle_marker(&mut self) {
        let (t, near) = (self.playhead, self.p.frame_ticks() / 2);
        let mut v = self.p.markers.clone();
        let n = v.len();
        v.retain(|m| (m - t).abs() > near);
        if v.len() == n {
            v.push(t);
        }
        self.run(Command::SetMarkers { at: v.into_iter().map(secs).collect() });
    }
    pub(crate) fn set_full(&mut self, ctx: &egui::Context, on: bool) {
        self.full = on;
        #[cfg(target_os = "android")]
        sistem::fullscreen(on, self.p.ratio.aspect() > 1.0);
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }
    pub(crate) fn trim_to_playhead(&mut self, edge: crate::commands::Edge) {
        let to = secs(self.playhead);
        let ids: Vec<u64> = self.p.clips().filter(|c| self.playhead > c.start && self.playhead < c.end() && (self.selection.is_empty() || self.selection.contains(&c.id))).map(|c| c.id).collect();
        if ids.is_empty() {
            return;
        }
        let commands = ids.into_iter().map(|clip| Command::TrimClip { clip, edge, to, ripple: self.packed(&[clip]) }).collect();
        self.run(Command::Batch { label: "Trim klip".into(), commands, atomic: true });
    }

    pub fn import(&mut self, paths: Vec<PathBuf>) {
        let at = self.opened;
        for p in paths {
            self.importing += 1;
            let tx = self.tx.clone();
            let lib = self.lib.clone();
            std::thread::spawn(move || {
                let r = crate::media::probe(&p).map_err(|e| format!("{e:#}"));
                let _ = tx.send(Msg::Media(at, r));
                lib.ping();
            });
        }
    }
    pub(crate) fn pick_files(&mut self) {
        self.ask(Want::Media);
    }

    /// Minta pengguna memilih file. Di HP hasilnya menyusul lewat `news`.
    pub(crate) fn ask(&mut self, w: Want) {
        let (title, label, ext) = match w {
            Want::Media => ("Pilih video, audio, atau gambar", "Media", MEDIA),
            Want::Relink(_) => ("Pilih file pengganti", "Media", MEDIA),
            Want::Lut(_) => ("Pilih LUT", "LUT", &["cube"][..]),
            Want::Project => ("Buka file proyek", "Proyek CanCut", &["cancut", "json"][..]),
            Want::Start(Start::Photo) => ("Pilih foto", "Foto", PHOTO),
            Want::Start(_) => ("Pilih video atau gambar", "Media", MEDIA),
            Want::Client => ("Pilih file JSON dari Google Cloud", "File JSON", &["json"][..]),
            Want::Font(_) => ("Pilih file huruf", "Huruf", &["ttf", "otf", "ttc"][..]),
            Want::Captions => ("Pilih file subtitle", "Subtitle", &["srt", "vtt", "lrc", "txt"][..]),
            Want::Convert => ("Pilih video atau suara", "Media", CONVERT),
            Want::Place(_) => ("Pilih video atau gambar", "Media", MEDIA),
        };
        self.want = Some(w);
        if let Some(v) = sistem::pick(title, label, ext, matches!(w, Want::Media | Want::Start(_) | Want::Convert | Want::Place(_))) {
            self.picked(v);
        }
    }
    fn picked(&mut self, v: Vec<PathBuf>) {
        let Some(w) = self.want.take() else { return };
        let Some(f) = v.first().cloned() else { return };
        match w {
            Want::Media => self.import(v),
            Want::Relink(id) => {
                let (tx, lib) = (self.tx.clone(), self.lib.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(Msg::Relink(id, crate::media::probe(&f).map_err(|e| format!("{e:#}"))));
                    lib.ping();
                });
            }
            Want::Lut(clip) => self.use_lut(f, clip),
            Want::Client => self.use_client(&f),
            Want::Convert => self.convert_files(v),
            Want::Place(over) => self.place_files(v, over),
            Want::Captions => self.use_captions(f),
            Want::Font(clip) => match crate::text::import_font(&self.data.join("huruf"), &f) {
                Ok(n) => {
                    self.families = self.preview.as_mut().map(|p| p.families()).unwrap_or_default();
                    if let Some(clip) = clip {
                        self.run(Command::SetText { clip, set: crate::commands::TextPatch { font: Some(n.clone()), ..Default::default() } });
                    }
                    self.say(format!("Huruf {n} ditambahkan"));
                }
                Err(e) => self.fail(format!("{e:#}")),
            },
            Want::Start(s) => self.begin_with(s, v),
            Want::Project => match store::load_file(&f) {
                Ok(mut p) => {
                    p.id = store::new_id();
                    self.open(p);
                }
                Err(e) => self.fail(format!("{e:#}")),
            },
        }
    }
    /// Tulis file kecil ke tempat pilihan pengguna.
    pub(crate) fn save_small(&mut self, name: &str, label: &str, ext: &str, data: &[u8]) {
        let Some(f) = sistem::save_as(&safe_name(name), label, ext, None) else { return };
        match store::write_atomic(&f, data).and_then(|_| sistem::publish(&f)) {
            Ok(at) => self.say(format!("Disimpan: {at}")),
            Err(e) => self.fail(format!("Tidak bisa menyimpan: {e:#}")),
        }
    }

    pub fn new_project(&mut self) {
        let n = self.entries.len() + 1;
        let mut p = Project::new(&store::new_id(), &format!("Proyek {n}"));
        // Seperti aslinya: kanvas mengikuti klip pertama sampai rasionya dipilih.
        p.follow = true;
        self.open(p);
    }
    pub(crate) fn open(&mut self, p: Project) {
        self.player.pause();
        self.opened += 1;
        self.importing = 0;
        self.starting = None;
        for m in &p.media {
            self.lib.asset(m);
        }
        if let Err(e) = self.store.begin_session(&p.id) {
            self.fail(format!("Penanda sesi gagal dibuat: {e:#}"));
        }
        *self.editor.lock().unwrap() = Editor::new(p);
        self.p = self.editor.lock().unwrap().snapshot();
        self.store.save(self.p.clone());
        self.seen_revision = 0;
        self.mix_state = (u64::MAX, 0);
        self.selection.clear();
        self.hush();
        (self.multi, self.pick, self.prompter) = (false, Pick::None, Default::default());
        self.playhead = 0;
        self.tl = Default::default();
        self.tl.fit = true;
        self.agent.reset();
        self.agent.state.lock().unwrap().undo_mark = None;
        self.in_project = true;
        self.first_sheet();
        let lost = self.p.media.iter().filter(|m| !std::path::Path::new(&m.path).exists()).count();
        if lost > 0 {
            self.fail(format!("{lost} file media tidak ditemukan. Klik kanan media untuk menghubungkan ulang."));
        }
    }
    fn close_project(&mut self) {
        self.player.pause();
        // Pesan tentang proyek ini tidak ikut ke beranda; galat tetap ditampilkan.
        self.toast.take_if(|t| !t.error);
        self.recorder = None;
        self.hush();
        self.store.save(self.p.clone());
        self.store.flush();
        self.store.end_session();
        self.in_project = false;
        self.entries = self.store.list();
        self.search.clear();
        self.draw_cover(self.p.clone(), true);
        self.auto_upload();
    }

    // ---------- Tiap frame ----------

    fn tick(&mut self, ctx: &egui::Context) {
        self.small = App::small(ctx);
        self.system_news();
        while let Ok(m) = self.rx.try_recv() {
            match m {
                // Proyeknya sudah berganti sebelum file ini selesai dibaca.
                Msg::Media(at, _) if at != self.opened => {}
                Msg::Media(_, r) => {
                    self.importing = self.importing.saturating_sub(1);
                    match r {
                        Ok(m) => {
                            self.lib.asset(&m);
                            self.run(Command::AddMedia { media: m });
                        }
                        Err(e) => self.fail(e),
                    }
                    self.begun();
                }
                Msg::Relink(id, r) => match r {
                    Ok(m) => {
                        self.lib.asset(&m);
                        self.run(Command::RelinkMedia { media: id, info: m });
                    }
                    Err(e) => self.fail(e),
                },
                Msg::Tracked(clip, goal, r) => self.tracked(clip, goal, r),
                Msg::Sample(k, r) => self.sampled(k, r),
                Msg::Hits(r) => self.hits(r),
                Msg::Rights(r) => self.checked(r),
                Msg::Lyrics(clip, r) => self.sung(clip, r),
                Msg::Placed(at, ..) if at != self.opened => {}
                Msg::Placed(_, over, r) => match r {
                    Ok(v) => self.place_media(v, over),
                    Err(e) => self.fail(e),
                },
                Msg::Models(r) => match r {
                    Ok(v) => {
                        self.say(format!("{} model tersedia", v.len()));
                        self.agent_ui.models = v;
                    }
                    Err(e) => self.fail(e),
                },
                Msg::Prices => {}
                Msg::Derived { clip, kind, origin, r } => self.derived(clip, kind, origin, r),
                Msg::Frozen { clip, at, r } => match r {
                    Ok(media) if self.p.clip(clip).is_some() => {
                        self.lib.asset(&media);
                        if let Some(id) = self.run(Command::Freeze { clip, media, at: secs(at), duration: 3.0 }).and_then(|v| v["clip"].as_u64()) {
                            // Langsung terpilih supaya lamanya bisa diatur.
                            self.selection = vec![id];
                        }
                    }
                    Ok(_) => {}
                    Err(e) => self.fail(e),
                },
                Msg::Reframed { clip, origin, r } => self.reframed(clip, origin, r),
                Msg::Spoken(r) => match r {
                    Ok(v) => self.place_audio(v),
                    Err(e) => self.fail(e),
                },
                Msg::Translated(r) => self.translated(r),
                Msg::Still(r) => match r {
                    Ok(()) => self.say("Gambar disimpan"),
                    Err(e) => self.fail(e),
                },
                Msg::Login(b) => self.agent_ui.logged_in = Some(b),
                Msg::Updating(v) => self.updates.stage = updates::Stage::Downloading(v),
                Msg::Code(f, c) => self.show_code(f, c),
                Msg::Signed(f, r) => self.signed(ctx, f, r),
                Msg::Shelf(r) => self.shelf(r),
                Msg::Sent(id, r) => self.sent(id, r),
                Msg::Fetched(r) => self.fetched(r),
                Msg::Removed(r) => self.removed(r),
                Msg::Cover(made) => self.covered(made),
                Msg::Updated(r) => self.updated(r),
            }
        }
        let (snap, rev) = {
            let e = self.editor.lock().unwrap();
            (e.snapshot(), e.revision)
        };
        self.p = snap;
        if self.in_project && rev != self.seen_revision {
            self.seen_revision = rev;
            self.store.save(self.p.clone());
            self.selection.retain(|c| self.p.clip(*c).is_some());
            self.prepare();
            self.playhead = self.playhead.min(self.p.duration());
        }
        let generation = self.lib.generation.load(std::sync::atomic::Ordering::Relaxed);
        if self.mix_state != (rev, generation) {
            self.mix_state = (rev, generation);
            if let Ok(m) = self.mixer.build(&self.p, &self.lib, false) {
                self.player.set_mix(Arc::new(m));
            }
        }
        if self.player.playing() {
            self.playhead = self.player.position().max(0);
            if self.playhead >= self.p.duration() {
                self.playhead = self.p.duration();
                self.player.pause();
            }
            ctx.request_repaint();
        }
        self.pending_subtitle();
        self.pending_scenes();
        self.watch_sample(ctx);
        self.auto_update();
        if self.lib.jobs.lock().unwrap().iter().any(|j| !j.finished.load(std::sync::atomic::Ordering::Relaxed)) || self.importing > 0 {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            let convert = self.konversi.open;
            let (accepted, rejected) = supported_drops(dropped, if convert { CONVERT } else { MEDIA });
            if rejected > 0 {
                if accepted.is_empty() {
                    self.fail("File yang dijatuhkan tidak didukung. Jatuhkan file video, audio, atau gambar; folder tidak bisa diimpor.");
                } else {
                    self.fail(format!("{rejected} file/folder dilewati karena tidak didukung."));
                }
            }
            if !accepted.is_empty() && convert {
                self.convert_files(accepted);
            } else if !accepted.is_empty() {
                if !self.in_project {
                    self.new_project();
                }
                self.import(accepted);
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.export.running() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.export.open = true;
            self.fail("Ekspor masih berjalan. Batalkan dulu atau tunggu selesai.");
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.converting() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.konversi.open = true;
            self.fail("File masih diubah. Batalkan dulu atau tunggu selesai.");
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::BrowserBack)) {
            return self.back(ctx);
        }
        if ctx.egui_wants_keyboard_input() || self.export.open || self.show_settings || self.updates.open || self.konversi.open || self.awan.modal() {
            return;
        }
        let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        let none = Modifiers::NONE;
        let saved = self.settings.shortcuts.clone();
        let saved = &saved;
        let action_hit = |ctx: &egui::Context, id: &str| {
            let action = shortcuts::ACTIONS.iter().find(|a| a.id == id).unwrap();
            let primary = shortcuts::chord_for(saved, id);
            if ctx.input_mut(|i| i.consume_key(primary.modifiers(), primary.key)) {
                return true;
            }
            action.aliases.iter().any(|alias| {
                shortcuts::alias_free(saved, id, *alias)
                    && ctx.input_mut(|i| i.consume_key(alias.modifiers(), alias.key))
            })
        };
        if action_hit(ctx, "redo") {
            self.redo();
        }
        if action_hit(ctx, "undo") {
            self.undo();
        }
        if action_hit(ctx, "play") {
            self.toggle_play();
        }
        // Yang memakai Shift/Ctrl diperiksa dulu: Ctrl+B juga cocok saat Shift ditekan.
        if action_hit(ctx, "split_all") {
            self.split_all();
        }
        if action_hit(ctx, "ungroup") {
            self.ungroup();
        }
        if action_hit(ctx, "group") {
            self.group();
        }
        if action_hit(ctx, "save") {
            self.store.save(self.p.clone());
            self.store.flush();
            self.say("Proyek tersimpan.");
        }
        if action_hit(ctx, "zoom_in") {
            self.zoom_timeline(1.4);
        }
        if action_hit(ctx, "zoom_out") {
            self.zoom_timeline(1.0 / 1.4);
        }
        if action_hit(ctx, "text") {
            self.apply_card(cards::Card::Text(0), None, self.playhead);
        }
        if action_hit(ctx, "pack") {
            self.toggle_pack();
        }
        if action_hit(ctx, "snap") {
            self.toggle_snap();
        }
        if action_hit(ctx, "split") {
            self.split();
        }
        // Windows mengirim Shift+Delete sebagai perintah "potong ke papan klip".
        let cut = ctx.input_mut(|i| {
            let n = i.events.len();
            if i.modifiers.shift {
                i.events.retain(|e| !matches!(e, egui::Event::Cut));
            }
            i.events.len() < n
        });
        if cut || action_hit(ctx, "ripple_delete") {
            self.delete(true);
        }
        if action_hit(ctx, "delete") {
            self.delete(false);
        }
        if action_hit(ctx, "trim_start") {
            self.trim_to_playhead(crate::commands::Edge::Start);
        }
        if action_hit(ctx, "trim_end") {
            self.trim_to_playhead(crate::commands::Edge::End);
        }
        if action_hit(ctx, "duplicate")
            && let Some(c) = self.selection.first().copied()
        {
            self.run(Command::DuplicateClip { clip: c });
        }
        if action_hit(ctx, "select_all") {
            self.selection = self.p.clips().map(|c| c.id).collect();
        }
        if action_hit(ctx, "blade") {
            self.blade_mode = !self.blade_mode;
            if self.blade_mode {
                self.marquee_drag = None;
                self.say("Mode pisau menyala. Klik klip di timeline untuk memotong di titik itu. A untuk mode pilih.");
            } else {
                self.say("Mode pisau mati.");
            }
        }
        if action_hit(ctx, "select_mode") {
            self.blade_mode = false;
            self.marquee_drag = None;
            self.say("Mode pilih. Seret kotak di timeline untuk memilih klip/sequence.");
        }
        if action_hit(ctx, "import") {
            self.pick_files();
        }
        if action_hit(ctx, "export") {
            self.open_export();
        }
        if action_hit(ctx, "range_start") {
            self.range_anchor = Some(self.playhead);
            self.range_selection = Some((self.playhead, self.playhead));
            self.say("Titik masuk/awal blok ditandai. Geser garis putar lalu tekan O untuk titik keluar/akhir blok.");
        }
        if action_hit(ctx, "range_end") {
            let start = self.range_anchor.unwrap_or(self.playhead);
            let (a, b) = if start <= self.playhead { (start, self.playhead) } else { (self.playhead, start) };
            self.range_selection = Some((a, b));
            self.range_anchor = None;
            self.say(format!("Blok rentang {:.2} detik dipilih. D hapus, Shift+Delete hapus dan rapatkan.", secs(b - a)));
        }
        if action_hit(ctx, "marker") {
            self.toggle_marker();
        }
        let escape = hit(none, Key::Escape);
        if escape && self.full {
            self.set_full(ctx, false);
        } else if escape && (self.range_selection.is_some() || self.marquee_drag.is_some() || self.blade_mode) {
            if self.marquee_drag.is_some() {
                self.selection.clear();
            }
            self.range_selection = None;
            self.range_anchor = None;
            self.marquee_drag = None;
            self.blade_mode = false;
        } else if escape {
            if std::mem::replace(&mut self.pick, Pick::None) == Pick::None {
                self.selection.clear();
            }
        }
        let f = self.p.frame_ticks();
        if action_hit(ctx, "second_back") {
            self.seek(self.playhead - TPS);
        }
        if action_hit(ctx, "second_forward") {
            self.seek(self.playhead + TPS);
        }
        if action_hit(ctx, "frame_back") {
            self.seek((self.playhead / f - 1) * f);
        }
        if action_hit(ctx, "frame_forward") {
            self.seek((self.playhead / f + 1) * f);
        }
        if action_hit(ctx, "home") {
            self.seek(0);
        }
        if action_hit(ctx, "end") {
            self.seek(self.p.duration());
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let bar = ui.max_rect();
        // Linux: satu bar saja. Kontrol aplikasi di kiri tombol jendela.
        let controls_w = if cfg!(target_os = "linux") { 46.0 * 3.0 } else { 0.0 };
        let content = egui::Rect::from_min_max(
            bar.min + vec2(10.0, 4.0),
            egui::pos2(bar.right() - controls_w - if controls_w > 0.0 { 8.0 } else { 10.0 }, bar.bottom() - 4.0),
        );
        #[cfg(target_os = "linux")]
        {
            let ctx = ui.ctx().clone();
            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            let drag_rect = egui::Rect::from_min_max(bar.min, egui::pos2(bar.right() - controls_w, bar.bottom()));
            let drag = ui.interact(drag_rect, egui::Id::unique("seret-jendela-linux"), egui::Sense::click_and_drag());
            if drag.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            } else if drag.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        // Nama proyek tepat di tengah area aplikasi.
        let w = 240.0;
        {
            let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(content.center(), vec2(w, content.height()))).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
            self.name_edit(ui, Align2::CENTER_CENTER);
        }
        let mut content_ui = ui.new_child(egui::UiBuilder::new().max_rect(content));
        content_ui.horizontal_centered(|ui| {
            ui.add(egui::Image::new((self.logo.id(), vec2(26.0, 26.0))));
            ui.label(bold("CanCut").size(15.0));
            ui.menu_button(format!("Menu {}", ic::CARET_DOWN), |ui| {
                let go = |ui: &mut egui::Ui, l: &str, key: &str| {
                    let r = ui.add(egui::Button::new(l).shortcut_text(key)).clicked();
                    if r {
                        ui.close();
                    }
                    r
                };
                if go(ui, "Daftar proyek", "") {
                    self.close_project();
                }
                if go(ui, "Impor media…", "Ctrl+I") {
                    self.pick_files();
                }
                if go(ui, "Impor subtitle…", "") {
                    self.ask(Want::Captions);
                }
                if go(ui, "Simpan gambar ini…", "") {
                    self.save_still();
                }
                if go(ui, "Ekspor video…", "Ctrl+E") {
                    self.open_export();
                }
                ui.separator();
                if go(ui, "Ubah format file…", "") {
                    self.open_convert(false);
                }
                if go(ui, "Perkecil video…", "") {
                    self.open_convert(true);
                }
                ui.separator();
                if go(ui, "Pengaturan…", "") {
                    self.show_settings = true;
                }
            });
            let (saved, err) = self.store.status();
            match err {
                Some(e) => ui.label(RichText::new(format!("{} Gagal menyimpan", ic::WARNING)).color(c.danger)).on_hover_text(e),
                None => ui.label(RichText::new(if saved { "Tersimpan otomatis" } else { "Menyimpan…" }).color(c.dim).small()),
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let b = egui::Button::new(bold(format!("{} Ekspor", ic::EXPORT)).color(c.on_accent)).fill(c.accent);
                if ui.add(b).on_hover_text("Ctrl+E").clicked() {
                    self.open_export();
                }
                if ui.button(ic::GEAR).on_hover_text("Pengaturan").clicked() {
                    self.show_settings = true;
                }
                let dark = ui.ctx().theme() == egui::Theme::Dark;
                if ui.button(if dark { ic::SUN } else { ic::MOON }).on_hover_text(if dark { "Tema terang" } else { "Tema gelap" }).clicked() {
                    self.set_theme(ui.ctx(), if dark { "light" } else { "dark" });
                }
                self.update_pill(ui);
                self.job_status(ui);
            });
        });
        #[cfg(target_os = "linux")]
        self.linux_window_controls(ui, bar, c.bg);
    }
    fn name_edit(&mut self, ui: &mut egui::Ui, align: Align2) {
        let id = egui::Id::unique("nama-proyek");
        let mut name = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| self.p.name.clone());
        let r = ui.add(egui::TextEdit::singleline(&mut name).align(align).background_color(egui::Color32::TRANSPARENT).frame(egui::Frame::NONE).hint_text("Nama proyek"));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Nama proyek"));
        if r.lost_focus() {
            if name.trim() != self.p.name && !name.trim().is_empty() {
                self.run(Command::Rename { name });
            }
            ui.data_mut(|d| d.remove::<String>(id));
        } else if r.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, name));
        }
    }
    pub(crate) fn set_theme(&mut self, ctx: &egui::Context, t: &str) {
        self.settings.theme = t.into();
        theme::apply(ctx, t);
        self.save_settings();
    }
    pub(crate) fn set_accent(&mut self, ctx: &egui::Context, id: &str) {
        self.settings.accent = id.into();
        theme::apply_accent(ctx, id);
        self.save_settings();
    }
    /// Pustaka efek lanjutan sudah disiapkan GPU.
    pub fn effects_ready(&self) -> bool {
        self.preview.as_ref().is_none_or(|p| p.ready())
    }
    pub(crate) fn save_settings(&mut self) {
        if let Err(e) = self.store.save_settings(&self.settings) {
            self.fail(format!("Pengaturan tidak bisa disimpan: {e:#}"));
        }
    }

    /// Ganti salinan pratinjau: ringan, atau lebih tajam bila mode proxy dimatikan.
    fn set_proxy(&mut self, light: bool) {
        self.settings.proxy = light;
        crate::media::set_proxy(light);
        self.save_settings();
        self.player.pause();
        self.lib.reload();
        for m in &self.p.media {
            self.lib.asset(m);
        }
    }
    fn job_status(&mut self, ui: &mut egui::Ui) {
        use std::sync::atomic::Ordering::Relaxed;
        let jobs = self.lib.jobs.lock().unwrap().clone();
        let run: Vec<_> = jobs.iter().filter(|j| !j.finished.load(Relaxed)).cloned().collect();
        let bad: Vec<_> = jobs.iter().filter_map(|j| j.error.lock().unwrap().clone().map(|e| (j.clone(), e))).collect();
        let c = pal(ui.ctx());
        if !bad.is_empty() {
            ui.menu_button(RichText::new(format!("{} {} masalah", ic::WARNING, bad.len())).color(c.danger), |ui| {
                ui.set_max_width(340.0);
                for (j, e) in &bad {
                    ui.label(bold(&j.label));
                    ui.label(e);
                }
                if ui.button("Tutup semua").clicked() {
                    self.lib.jobs.lock().unwrap().retain(|j| j.error.lock().unwrap().is_none());
                    ui.close();
                }
            });
        }
        if let Some(j) = run.iter().max_by(|a, b| a.progress().total_cmp(&b.progress())) {
            let more = if run.len() > 1 { format!(" +{}", run.len() - 1) } else { String::new() };
            let label: String = if self.small { ic::HOURGLASS.into() } else if j.label.chars().count() > 26 { j.label.chars().take(25).chain(['…']).collect() } else { j.label.clone() };
            ui.menu_button(RichText::new(format!("{label} {:.0}%{more}", j.progress() * 100.0)).color(c.dim).small(), |ui| {
                ui.set_min_width(280.0);
                for j in &run {
                    ui.horizontal(|ui| {
                        ui.add(egui::ProgressBar::new(j.progress()).desired_width(200.0).text(&j.label));
                        if ui.button("Batal").clicked() {
                            j.cancel.store(true, Relaxed);
                        }
                    });
                }
            });
        }
    }

    fn recovery(&mut self, ctx: &egui::Context) {
        let Some(id) = self.crashed.first().cloned() else { return };
        let Ok(p) = self.store.load(&id) else {
            self.crashed.remove(0);
            return;
        };
        modal(ctx, "pulihkan").show(ctx, |ui| {
            theme::fit(ui, 420.0);
            ui.heading("Pulihkan proyek?");
            ui.label(format!("CanCut terakhir kali berhenti mendadak. Proyek \"{}\" ({} klip) masih tersimpan.", p.name, p.clips().count()));
            ui.add_space(8.0);
            let older = self.store.history(&id).into_iter().next();
            ui.horizontal(|ui| {
                let c = pal(ui.ctx());
                if ui.add(egui::Button::new(bold("Pulihkan").color(c.on_accent)).fill(c.accent)).clicked() {
                    self.crashed.remove(0);
                    self.open(p.clone());
                }
                if let Some(o) = older
                    && ui.button("Buka versi sebelumnya").on_hover_text("Cadangan sebelum perubahan terakhir, dibuka sebagai salinan").clicked()
                {
                    self.crashed.remove(0);
                    match store::load_file(&o) {
                        Ok(mut p) => {
                            p.id = store::new_id();
                            p.name += " (cadangan)";
                            self.open(p);
                        }
                        Err(e) => self.fail(format!("{e:#}")),
                    }
                }
                if ui.button("Nanti saja").clicked() {
                    self.crashed.remove(0);
                }
            });
        });
    }

    /// Tombol minimize/maximize/close minimalis di ujung kanan bar.
    #[cfg(target_os = "linux")]
    fn linux_window_controls(&mut self, ui: &mut egui::Ui, bar: egui::Rect, bar_fill: egui::Color32) {
        let ctx = ui.ctx().clone();
        let c = pal(&ctx);
        let dark = ctx.theme() == egui::Theme::Dark;
        let icon = if dark { egui::Color32::WHITE } else { c.text };
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let controls_w = 46.0 * 3.0;
        let painter = ui.painter().clone();
        for (index, label) in ["Minimize", "Maximize", "Close"].into_iter().enumerate() {
            let rect = egui::Rect::from_min_size(egui::pos2(bar.right() - controls_w + index as f32 * 46.0, bar.top()), vec2(46.0, bar.height()));
            let response = ui.interact(rect, egui::Id::unique(("tombol-jendela-linux", index)), egui::Sense::click());
            let label = if index == 1 && maximized { "Restore" } else { label };
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            if response.hovered() {
                let hover = if index == 2 {
                    egui::Color32::from_rgb(0xE8, 0x11, 0x23)
                } else if dark {
                    egui::Color32::from_white_alpha(28)
                } else {
                    egui::Color32::from_black_alpha(18)
                };
                painter.rect_filled(rect, 0, hover);
            }
            let center = rect.center();
            let stroke = egui::Stroke::new(1.2, if index == 2 && response.hovered() { egui::Color32::WHITE } else { icon });
            match index {
                0 => {
                    painter.line_segment([center + vec2(-5.0, 3.0), center + vec2(5.0, 3.0)], stroke);
                }
                1 if maximized => {
                    let back = egui::Rect::from_min_size(center + vec2(-2.0, -6.0), vec2(9.0, 9.0));
                    let front = egui::Rect::from_min_size(center + vec2(-6.0, -2.0), vec2(9.0, 9.0));
                    painter.rect_stroke(back, 0, stroke, egui::StrokeKind::Inside);
                    painter.rect_filled(front, 0, if response.hovered() { c.hover } else { bar_fill });
                    painter.rect_stroke(front, 0, stroke, egui::StrokeKind::Inside);
                }
                1 => {
                    painter.rect_stroke(egui::Rect::from_center_size(center, vec2(10.0, 10.0)), 0, stroke, egui::StrokeKind::Inside);
                }
                _ => {
                    painter.line_segment([center + vec2(-5.0, -5.0), center + vec2(5.0, 5.0)], stroke);
                    painter.line_segment([center + vec2(5.0, -5.0), center + vec2(-5.0, 5.0)], stroke);
                }
            }
            if response.clicked() {
                match index {
                    0 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                    1 => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
                    _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                }
            }
        }
    }

    /// Bilah judul khusus Linux: dekorasi GNOME/XWayland diganti tombol
    /// minimalis garis tipis di kanan agar bentuknya konsisten di Zorin.
    #[cfg(target_os = "linux")]
    fn linux_titlebar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let c = pal(&ctx);
        let dark = ctx.theme() == egui::Theme::Dark;
        let bar_fill = if dark { egui::Color32::from_rgb(0x11, 0x13, 0x18) } else { c.panel };
        let icon = if dark { egui::Color32::WHITE } else { c.text };
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        egui::Panel::top("judul-linux")
            .exact_size(36.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(bar_fill).inner_margin(0))
            .show(ui, |ui| {
                let bar = ui.available_rect_before_wrap();
                let controls_w = 46.0 * 3.0;
                let drag_rect = egui::Rect::from_min_max(bar.min, egui::pos2(bar.right() - controls_w, bar.bottom()));
                let drag = ui.interact(drag_rect, egui::Id::unique("seret-jendela-linux"), egui::Sense::click_and_drag());
                if drag.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                } else if drag.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                let painter = ui.painter().clone();
                painter.image(self.logo.id(), egui::Rect::from_min_size(bar.min + vec2(10.0, 7.0), vec2(22.0, 22.0)), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                painter.text(bar.min + vec2(40.0, 18.0), Align2::LEFT_CENTER, "CanCut", egui::FontId::proportional(13.0), icon);
                self.linux_window_controls(ui, bar, bar_fill);
            });
    }

    /// Pegangan ubah ukuran untuk jendela Linux tanpa dekorasi bawaan.
    #[cfg(target_os = "linux")]
    fn linux_resize_handles(&self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let r = ctx.content_rect();
        let edge = 6.0;
        let corner = 14.0;
        let handles = [
            (egui::Rect::from_min_max(r.min + vec2(corner, 0.0), egui::pos2(r.right() - corner, edge)), egui::ResizeDirection::North, egui::CursorIcon::ResizeVertical),
            (egui::Rect::from_min_max(egui::pos2(r.left() + corner, r.bottom() - edge), r.max - vec2(corner, 0.0)), egui::ResizeDirection::South, egui::CursorIcon::ResizeVertical),
            (egui::Rect::from_min_max(egui::pos2(r.right() - edge, r.top() + corner), egui::pos2(r.right(), r.bottom() - corner)), egui::ResizeDirection::East, egui::CursorIcon::ResizeHorizontal),
            (egui::Rect::from_min_max(egui::pos2(r.left(), r.top() + corner), egui::pos2(r.left() + edge, r.bottom() - corner)), egui::ResizeDirection::West, egui::CursorIcon::ResizeHorizontal),
            (egui::Rect::from_min_size(r.min, vec2(corner, corner)), egui::ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe),
            (egui::Rect::from_min_size(egui::pos2(r.right() - corner, r.top()), vec2(corner, corner)), egui::ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw),
            (egui::Rect::from_min_size(r.max - vec2(corner, corner), vec2(corner, corner)), egui::ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe),
            (egui::Rect::from_min_size(egui::pos2(r.left(), r.bottom() - corner), vec2(corner, corner)), egui::ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw),
        ];
        egui::Area::new(egui::Id::unique("ubah-ukuran-linux"))
            .fixed_pos(r.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                for (index, (rect, direction, cursor)) in handles.into_iter().enumerate() {
                    let response = ui.interact(rect, egui::Id::unique(("pegangan-ukuran-linux", index)), egui::Sense::drag());
                    if response.hovered() || response.dragged() {
                        ctx.set_cursor_icon(cursor);
                    }
                    if response.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
                    }
                }
            });
    }

    fn overlays(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "linux")]
        if !self.full {
            self.linux_resize_handles(ctx);
        }
        self.recovery(ctx);
        self.export_dialog(ctx);
        self.convert_dialog(ctx);
        self.settings_dialog(ctx);
        self.translate_dialog(ctx);
        self.update_dialog(ctx);
        self.account_dialog(ctx);
        self.home_prompts(ctx);
        if let Some(t) = &self.toast {
            if t.until < Instant::now() {
                self.toast = None;
            } else {
                let c = pal(ctx);
                let (icon, col) = if t.error { (ic::WARNING, c.danger) } else { (ic::CHECK, c.ok) };
                let r = egui::Area::new(egui::Id::unique("pesan")).anchor(Align2::CENTER_TOP, vec2(0.0, 60.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
                    egui::Frame::new().fill(c.raised).stroke(egui::Stroke::new(1.0, col)).corner_radius(8).inner_margin(egui::Margin::symmetric(14, 9)).show(ui, |ui| {
                        ui.set_max_width(560f32.min(ctx.content_rect().width() - 60.0));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(icon).color(col));
                            ui.add(egui::Label::new(&t.text).wrap());
                        });
                    });
                    ui.interact(ui.min_rect(), egui::Id::unique("tutup-pesan"), egui::Sense::click()).clicked()
                });
                if r.inner {
                    self.toast = None;
                }
                ctx.request_repaint_after(Duration::from_millis(300));
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Di luar bilah status, lekukan kamera, dan papan ketik HP.
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(ctx.content_rect()));
        let ui = if sistem::PONSEL { &mut inside } else { ui };
        self.tick(&ctx);
        let c = pal(&ctx);
        #[cfg(target_os = "linux")]
        if !self.full && (!self.in_project || self.small) {
            self.linux_titlebar(ui);
        }
        if !self.in_project {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::BrowserBack)) {
                self.back(&ctx);
            }
            self.home(ui);
            self.overlays(&ctx);
            return;
        }
        #[cfg(target_os = "android")]
        self.bars(self.settings.theme != "light");
        self.keys(&ctx);
        if self.full {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(c.stage)).show(ui, |ui| self.preview_panel(ui));
            self.overlays(&ctx);
            return;
        }
        if self.small {
            self.phone(ui);
            self.overlays(&ctx);
            return;
        }
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0, c.bg);
        egui::Panel::top("atas").exact_size(42.0).show_separator_line(false).frame(egui::Frame::new().fill(c.bg).inner_margin(if cfg!(target_os = "linux") { egui::Margin::same(0) } else { egui::Margin::symmetric(10, 4) })).show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("bawah").resizable(true).show_separator_line(false).default_size(330.0).size_range(190.0..=600.0).frame(theme::card(&c, 0)).show(ui, |ui| self.timeline(ui));
        egui::Panel::left("kiri").resizable(true).show_separator_line(false).default_size(452.0).size_range(330.0..=640.0).frame(theme::card(&c, 2)).show(ui, |ui| self.left_panel(ui));
        egui::Panel::right("kanan").resizable(true).show_separator_line(false).default_size(372.0).size_range(300.0..=480.0).frame(theme::card(&c, 10)).show(ui, |ui| self.inspector(ui));
        egui::CentralPanel::default().frame(theme::card(&c, 0)).show(ui, |ui| self.preview_panel(ui));
        self.overlays(&ctx);
    }
    fn clear_color(&self, v: &egui::Visuals) -> [f32; 4] {
        // Terlihat di balik bilah status HP.
        v.extreme_bg_color.to_normalized_gamma_f32()
    }
    #[cfg(target_os = "android")]
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.keyboard.feed(ctx, raw);
    }
    #[cfg(target_os = "android")]
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.keyboard.follow(ctx);
    }
    fn on_exit(&mut self) {
        self.awan.stop();
        self.player.pause();
        self.agent.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        if self.in_project {
            self.store.save(self.p.clone());
        }
        self.store.flush();
        self.store.end_session();
        self.update_on_exit();
    }
}

/// 1:02:03 atau 2:03
pub(crate) fn clock(t: Ticks) -> String {
    let s = (t / TPS).max(0);
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
/// 00:02:03:14 (frame di belakang)
pub(crate) fn timecode(t: Ticks, fps: u32) -> String {
    let t = t.max(0);
    let s = t / TPS;
    let f = (t % TPS) * fps as i64 / TPS;
    format!("{:02}:{:02}:{:02}:{f:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Pisahkan file hasil drag-and-drop yang bisa diimpor dari folder/format lain.
fn supported_drops(paths: Vec<PathBuf>, extensions: &[&str]) -> (Vec<PathBuf>, usize) {
    let mut accepted = Vec::new();
    let mut rejected = 0;
    for path in paths {
        let supported = path.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| extensions.iter().any(|allowed| ext.eq_ignore_ascii_case(allowed)));
        if supported {
            accepted.push(path);
        } else {
            rejected += 1;
        }
    }
    (accepted, rejected)
}

pub fn launch(o: Options) -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default().with_title("CanCut").with_inner_size([1360.0, 820.0]).with_min_inner_size([1040.0, 640.0]).with_icon(logo()).with_drag_and_drop(true);
    #[cfg(target_os = "linux")]
    {
        // Tombol jendela digambar sendiri agar rapi dan konsisten di GNOME/Zorin.
        viewport = viewport.with_decorations(false);
    }
    let mut native = eframe::NativeOptions { viewport, ..Default::default() };
    // Backend Wayland winit 0.30 belum mengirim DroppedFile/HoveredFile ke egui,
    // jadi drag-and-drop dari file manager hilang di sesi Wayland. Bila XWayland
    // tersedia (DISPLAY terisi), paksa backend X11 agar event drop sampai.
    // Tanpa DISPLAY, biarkan winit memilih Wayland seperti biasa.
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_some_and(|display| !display.is_empty()) {
        native.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            builder.with_x11();
        }));
    }
    eframe::run_native("CanCut", native, Box::new(|cc| Ok(Box::new(App::new(cc, o)?))))
}

#[cfg(test)]
mod drop_tests {
    use super::*;

    #[test]
    fn supported_drops_filters_case_folder_and_unknown() {
        let dir = std::env::temp_dir().join(format!("cancut-drop-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("folder.mp4")).unwrap();
        let video = dir.join("klip.MP4");
        let image = dir.join("gambar.png");
        let unknown = dir.join("catatan.txt");
        for path in [&video, &image, &unknown] {
            std::fs::write(path, b"x").unwrap();
        }
        let (accepted, rejected) = supported_drops(
            vec![video.clone(), image.clone(), unknown, dir.join("folder.mp4")],
            MEDIA,
        );
        assert_eq!(accepted, vec![video, image]);
        assert_eq!(rejected, 2);
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Logo CanCut milik pengguna.
fn logo() -> egui::IconData {
    let i = image::load_from_memory(include_bytes!("../../assets/logo.png")).expect("logo tertanam rusak").into_rgba8();
    egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }
}

/// Gerak keyframe di waktu ini: tetap seperti yang sudah dipilih, atau meneruskan yang sebelumnya.
pub(crate) fn ease_at(c: &Clip, prop: Prop, at: Ticks) -> Ease {
    let t = at - c.start;
    c.keys.get(&prop).and_then(|k| k.iter().rev().find(|k| k.t <= t + TPS / 120).or(k.first())).map_or(Ease::Smooth, |k| k.ease)
}
