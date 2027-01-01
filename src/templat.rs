//! Mesin templat gaya CapCut: templat bawaan, simpan proyek jadi templat, dan isi slot media.
use crate::model::*;
use crate::store::{new_id, write_atomic};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Kategori templat untuk penyaringan di beranda.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateCategory {
    BeatSync,
    Sinematik,
    Vlog,
    Promo,
    Transisi,
    Foto,
    Kustom,
}
impl TemplateCategory {
    pub const ALL: &'static [TemplateCategory] = &[
        TemplateCategory::BeatSync,
        TemplateCategory::Sinematik,
        TemplateCategory::Vlog,
        TemplateCategory::Promo,
        TemplateCategory::Transisi,
        TemplateCategory::Foto,
        TemplateCategory::Kustom,
    ];
    pub fn label(self) -> &'static str {
        match self {
            TemplateCategory::BeatSync => "Beat Sync",
            TemplateCategory::Sinematik => "Sinematik",
            TemplateCategory::Vlog => "Vlog",
            TemplateCategory::Promo => "Promo",
            TemplateCategory::Transisi => "Transisi",
            TemplateCategory::Foto => "Foto",
            TemplateCategory::Kustom => "Templat Saya",
        }
    }
}

/// Jenis media yang disarankan untuk satu slot templat.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotKind {
    Any,
    Video,
    Image,
}
impl SlotKind {
    pub fn label(self) -> &'static str {
        match self {
            SlotKind::Any => "Video / Foto",
            SlotKind::Video => "Video",
            SlotKind::Image => "Foto",
        }
    }
}

/// Satu slot media yang dapat diisi ulang oleh pengguna.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct TemplateSlot {
    /// ID media placeholder di dalam `Template::project`.
    pub media_id: u64,
    pub label: String,
    /// Lama klip di timeline (tick).
    pub duration: Ticks,
    pub kind: SlotKind,
}

/// Teks judul/caption yang bisa langsung diubah saat memakai templat.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct TextSlot {
    pub clip_id: u64,
    pub label: String,
    pub default_text: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Template {
    pub id: String,
    pub name: String,
    pub category: TemplateCategory,
    pub description: String,
    pub ratio: Ratio,
    pub fps: u32,
    #[serde(default = "default_accent")]
    pub accent: [u32; 2],
    #[serde(default)]
    pub builtin: bool,
    pub slots: Vec<TemplateSlot>,
    #[serde(default)]
    pub texts: Vec<TextSlot>,
    pub project: Project,
}

fn default_accent() -> [u32; 2] {
    [0x246FE0, 0x43C6E8]
}

/// Validasi ID agar aman dipakai sebagai nama berkas.
pub fn valid_template_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 96 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl Template {
    pub fn total_duration(&self) -> Ticks {
        self.project.duration()
    }

    /// Ubah proyek pengguna yang sudah ada menjadi templat yang dapat dipakai ulang.
    pub fn from_project(p: &Project, name: &str, category: TemplateCategory, description: &str) -> Result<Template> {
        let mut tpl_project = p.clone();
        let id = format!("tpl-{}", new_id());
        let name = if name.trim().is_empty() { "Templat Baru" } else { name.trim() };
        tpl_project.id = id.clone();
        tpl_project.name = name.into();

        // Kumpulkan slot media dari klip visual secara berurutan menurut waktu mulai.
        let mut visual_clips: Vec<(Ticks, u64, Ticks, MediaKind)> = vec![];
        for t in &tpl_project.tracks {
            if t.kind != TrackKind::Video {
                continue;
            }
            for c in &t.clips {
                if let Some(mid) = c.media_id()
                    && let Some(m) = tpl_project.media(mid)
                    && m.kind != MediaKind::Audio
                {
                    visual_clips.push((c.start, mid, c.duration(), m.kind));
                }
            }
        }
        visual_clips.sort_by_key(|x| x.0);
        if visual_clips.is_empty() {
            bail!("Proyek harus memiliki minimal satu klip video atau foto untuk dijadikan templat.");
        }

        // Setiap media visual unik menjadi satu slot; hapus path lokal agar portabel.
        let mut seen = HashMap::<u64, usize>::new();
        let mut slots: Vec<TemplateSlot> = vec![];
        for (_, mid, dur, kind) in visual_clips {
            if let Some(&idx) = seen.get(&mid) {
                slots[idx].duration = slots[idx].duration.max(dur);
                continue;
            }
            let idx = slots.len();
            seen.insert(mid, idx);
            let slot_kind = match kind {
                MediaKind::Image => SlotKind::Image,
                MediaKind::Video => SlotKind::Video,
                MediaKind::Audio => SlotKind::Any,
            };
            slots.push(TemplateSlot {
                media_id: mid,
                label: format!("Klip {}", idx + 1),
                duration: dur.max(TPS / 5),
                kind: slot_kind,
            });
        }

        for m in &mut tpl_project.media {
            if seen.contains_key(&m.id) {
                m.path = format!("slot://{}", m.id);
                m.name = format!("Slot {}", seen[&m.id] + 1);
                m.size = 0;
                m.mtime = 0;
            }
        }

        // Kumpulkan teks yang dapat diedit.
        let mut texts = vec![];
        let mut text_clips: Vec<(Ticks, u64, String)> = tpl_project
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Text)
            .flat_map(|t| &t.clips)
            .filter_map(|c| c.text().map(|ts| (c.start, c.id, ts.text.clone())))
            .collect();
        text_clips.sort_by_key(|x| x.0);
        for (i, (_, cid, default_text)) in text_clips.into_iter().enumerate() {
            texts.push(TextSlot { clip_id: cid, label: format!("Teks {}", i + 1), default_text });
        }

        Ok(Template {
            id,
            name: name.into(),
            category,
            description: description.trim().into(),
            ratio: tpl_project.ratio,
            fps: tpl_project.fps,
            accent: default_accent(),
            builtin: false,
            slots,
            texts,
            project: tpl_project,
        })
    }

    /// Buat proyek baru dari templat ini dengan mengganti semua slot memakai media pilihan pengguna.
    pub fn instantiate(
        &self,
        project_id: &str,
        project_name: &str,
        replacements: &[Media],
        text_overrides: &HashMap<u64, String>,
    ) -> Result<Project> {
        if replacements.is_empty() {
            bail!("Pilih minimal satu video atau foto untuk mengisi templat.");
        }
        if self.slots.is_empty() {
            bail!("Templat tidak memiliki slot media.");
        }
        let mut p = self.project.clone();
        p.id = project_id.into();
        p.name = if project_name.trim().is_empty() { self.name.clone() } else { project_name.trim().into() };

        // Petakan setiap placeholder media_id ke Media baru (deduplikasi path yang sama).
        let mut path_to_new_id: HashMap<String, u64> = HashMap::new();
        let mut slot_to_new_id: HashMap<u64, u64> = HashMap::new();
        let mut new_media_by_id: HashMap<u64, Media> = HashMap::new();

        // Hapus placeholder media dari p.media; pertahankan media non-slot (mis. musik).
        let slot_ids: std::collections::HashSet<u64> = self.slots.iter().map(|s| s.media_id).collect();
        p.media.retain(|m| !slot_ids.contains(&m.id));

        for (i, slot) in self.slots.iter().enumerate() {
            let src = &replacements[i % replacements.len()];
            let assigned_id = if let Some(&existing) = path_to_new_id.get(&src.path) {
                existing
            } else {
                let nid = p.new_id();
                let mut m = src.clone();
                m.id = nid;
                path_to_new_id.insert(m.path.clone(), nid);
                new_media_by_id.insert(nid, m.clone());
                p.media.push(m);
                nid
            };
            slot_to_new_id.insert(slot.media_id, assigned_id);
        }

        // Ganti referensi media pada semua klip (termasuk di dalam grup) & sesuaikan durasi sumber.
        const MIN_CLIP: Ticks = TPS / 25;
        fn rewrite_tracks(
            tracks: &mut [Track],
            slot_to_new_id: &HashMap<u64, u64>,
            new_media_by_id: &HashMap<u64, Media>,
            text_overrides: &HashMap<u64, String>,
        ) {
            for t in tracks.iter_mut() {
                for c in &mut t.clips {
                    match &mut c.content {
                        Content::Media(mid) => {
                            if let Some(&nid) = slot_to_new_id.get(mid) {
                                *mid = nid;
                                if let Some(m) = new_media_by_id.get(&nid) {
                                    let target_src_len = (c.src_out - c.src_in).max(MIN_CLIP);
                                    c.src_in = 0;
                                    c.src_out = match m.kind {
                                        MediaKind::Image => target_src_len,
                                        MediaKind::Video | MediaKind::Audio => {
                                            let avail = m.duration.max(MIN_CLIP);
                                            target_src_len.min(avail)
                                        }
                                    };
                                    // Sesuaikan fade & transisi agar tidak melebihi durasi klip baru.
                                    let dur = c.duration();
                                    c.fade_in = c.fade_in.min(dur);
                                    c.fade_out = c.fade_out.min(dur);
                                    c.video_fade_in = c.video_fade_in.min(dur);
                                    c.video_fade_out = c.video_fade_out.min(dur);
                                    if let Some(tr) = &mut c.transition {
                                        tr.duration = tr.duration.min(dur);
                                    }
                                }
                            }
                        }
                        Content::Text(ts) => {
                            if let Some(new_text) = text_overrides.get(&c.id) {
                                ts.text = new_text.clone();
                            }
                        }
                        Content::Group(inner) => {
                            rewrite_tracks(inner, slot_to_new_id, new_media_by_id, text_overrides);
                        }
                        Content::Adjust => {}
                    }
                }
            }
        }
        rewrite_tracks(&mut p.tracks, &slot_to_new_id, &new_media_by_id, text_overrides);

        // Rapatkan track video utama bila video pengguna lebih pendek dari durasi slot
        // sehingga tidak meninggalkan layar hitam di antara klip.
        if let Some(main_track) = p.tracks.iter_mut().find(|t| t.kind == TrackKind::Video) {
            main_track.clips.sort_by_key(|c| c.start);
            let mut cursor: Ticks = 0;
            for c in &mut main_track.clips {
                if c.start > cursor {
                    c.start = cursor;
                }
                cursor = c.end();
            }
        }

        // Pangkas klip teks agar tidak melewati akhir proyek.
        let total = p.duration().max(TPS);
        for t in &mut p.tracks {
            if t.kind == TrackKind::Text {
                for c in &mut t.clips {
                    if c.start >= total {
                        c.start = (total - MIN_CLIP).max(0);
                    }
                    let max_len = (total - c.start).max(MIN_CLIP);
                    if c.duration() > max_len {
                        c.src_out = c.src_in + max_len;
                    }
                }
            }
        }

        Ok(p)
    }
}

// ---------- Penyimpanan templat kustom ----------

pub struct TemplateStore {
    dir: PathBuf,
}

impl TemplateStore {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("templates") }
    }

    fn path(&self, id: &str) -> Result<PathBuf> {
        if !valid_template_id(id) {
            bail!("ID templat tidak valid: {id}");
        }
        Ok(self.dir.join(format!("{id}.json")))
    }

    pub fn save(&self, tpl: &Template) -> Result<()> {
        let p = self.path(&tpl.id)?;
        std::fs::create_dir_all(&self.dir)?;
        let bytes = serde_json::to_vec_pretty(tpl)?;
        write_atomic(&p, &bytes)
    }

    pub fn load(&self, id: &str) -> Result<Template> {
        let p = self.path(id)?;
        let bytes = std::fs::read(&p).with_context(|| format!("Gagal membaca templat {id}"))?;
        let mut tpl: Template = serde_json::from_slice(&bytes).context("Format templat tidak valid")?;
        tpl.builtin = false;
        Ok(tpl)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let p = self.path(id)?;
        match std::fs::remove_file(p) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// Daftar templat kustom pengguna saja.
    pub fn list_custom(&self) -> Vec<Template> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return vec![] };
        let mut out = vec![];
        for e in rd.flatten() {
            let path = e.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&path)
                && let Ok(mut tpl) = serde_json::from_slice::<Template>(&bytes)
                && valid_template_id(&tpl.id)
            {
                tpl.builtin = false;
                out.push(tpl);
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// Semua templat: bawaan + kustom pengguna.
    pub fn list_all(&self) -> Vec<Template> {
        let mut all = builtins();
        all.extend(self.list_custom());
        all
    }
}

// ---------- Pembangun templat bawaan gaya CapCut ----------

fn placeholder_media(id: u64, label: &str, dur: Ticks, kind: SlotKind, ratio: Ratio) -> Media {
    let (w, h) = ratio.size(1080);
    Media {
        id,
        path: format!("slot://{id}"),
        name: label.into(),
        kind: if kind == SlotKind::Image { MediaKind::Image } else { MediaKind::Video },
        duration: dur,
        width: w,
        height: h,
        fps: 30.0,
        has_audio: kind != SlotKind::Image,
        hdr: false,
        size: 0,
        mtime: 0,
        credit: String::new(),
    }
}

fn add_text(p: &mut Project, text_track: u64, start: Ticks, dur: Ticks, style: TextStyle, y: f32, anim_in: Option<Anim>, anim_out: Option<Anim>) -> u64 {
    let id = p.new_id();
    let mut c = Clip::new(id, Content::Text(style), start, 0, dur);
    c.transform.y = y;
    c.anim_in = anim_in;
    c.anim_out = anim_out;
    p.track_mut(text_track).unwrap().clips.push(c);
    id
}

/// 6 templat bawaan siap pakai (bekerja 100% luring di Windows, Linux, dan Android).
pub fn builtins() -> Vec<Template> {
    vec![
        tpl_beat_sync(),
        tpl_sinematik(),
        tpl_vlog_estetik(),
        tpl_promo_produk(),
        tpl_glitch_energi(),
        tpl_kenangan_foto(),
    ]
}

fn tpl_beat_sync() -> Template {
    let mut p = Project::new("beat-sync-cepat", "Beat Sync Cepat");
    p.ratio = Ratio::Tall;
    p.fps = 30;
    let video_track = p.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().id;
    let text_track = p.add_track(TrackKind::Text);

    let durs = [ticks(1.8), ticks(1.2), ticks(1.2), ticks(2.0)];
    let labels = ["Pembuka", "Beat 1", "Beat 2", "Klimaks"];
    let transitions = [None, Some(TransitionKind::ZoomBlur), Some(TransitionKind::Shake), Some(TransitionKind::Whip)];
    let mut slots = vec![];
    let mut cursor = 0;

    for i in 0..4 {
        let mid = p.new_id();
        let m = placeholder_media(mid, labels[i], durs[i] * 2, SlotKind::Any, p.ratio);
        p.media.push(m);
        let cid = p.new_id();
        let mut c = Clip::new(cid, Content::Media(mid), cursor, 0, durs[i]);
        c.filter = Some(Filter { name: "segar".into(), amount: 0.7 });
        c.transition = transitions[i].map(|kind| Transition { kind, duration: ticks(0.35) });
        if i == 0 {
            c.speed = Speed::Ramp(vec![
                SpeedPoint { p: 0.0, v: 0.6 },
                SpeedPoint { p: 0.5, v: 1.6 },
                SpeedPoint { p: 1.0, v: 1.0 },
            ])
            .sanitized();
            c.src_out = ticks(2.0);
        } else if i == 3 {
            c.fx.push(Fx { kind: FxKind::ZoomPulse, amount: 0.45, speed: 1.4 });
        }
        c.anim_in = Some(Anim { kind: AnimKind::ZoomIn, duration: 0.25 });
        let actual_dur = c.duration();
        p.track_mut(video_track).unwrap().clips.push(c);
        slots.push(TemplateSlot { media_id: mid, label: labels[i].into(), duration: actual_dur, kind: SlotKind::Any });
        cursor += actual_dur;
    }

    let mut title = TextStyle::default();
    title.text = "MOMEN TERBAIK".into();
    title.size = 0.095;
    title.upper = true;
    title.outline = 0.08;
    title.glow = Some([67, 198, 232]);
    let tid = add_text(
        &mut p,
        text_track,
        ticks(0.15),
        ticks(1.5),
        title,
        -0.18,
        Some(Anim { kind: AnimKind::Bounce, duration: 0.35 }),
        Some(Anim { kind: AnimKind::Fade, duration: 0.25 }),
    );

    Template {
        id: "beat-sync-cepat".into(),
        name: "Beat Sync Cepat".into(),
        category: TemplateCategory::BeatSync,
        description: "Potongan cepat 9:16 dengan kurva kecepatan, transisi zoom & guncang untuk Reels/TikTok.".into(),
        ratio: p.ratio,
        fps: p.fps,
        accent: [0x2F7BE0, 0x43C6E8],
        builtin: true,
        slots,
        texts: vec![TextSlot { clip_id: tid, label: "Judul Pembuka".into(), default_text: "MOMEN TERBAIK".into() }],
        project: p,
    }
}

fn tpl_sinematik() -> Template {
    let mut p = Project::new("sinematik-travel", "Sinematik Travel");
    p.ratio = Ratio::Wide;
    p.fps = 24;
    let video_track = p.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().id;
    let text_track = p.add_track(TrackKind::Text);

    let durs = [ticks(3.0), ticks(3.0), ticks(3.5)];
    let labels = ["Pemandangan", "Perjalanan", "Penutup"];
    let mut slots = vec![];
    let mut cursor = 0;

    for i in 0..3 {
        let mid = p.new_id();
        p.media.push(placeholder_media(mid, labels[i], durs[i], SlotKind::Video, p.ratio));
        let cid = p.new_id();
        let mut c = Clip::new(cid, Content::Media(mid), cursor, 0, durs[i]);
        c.filter = Some(Filter { name: "sinema".into(), amount: 0.85 });
        c.fx.push(Fx { kind: FxKind::Letterbox, amount: 0.5, speed: 0.0 });
        c.color.contrast = 0.12;
        c.color.vignette = 0.25;
        if i == 0 {
            c.video_fade_in = ticks(0.6);
        } else {
            c.transition = Some(Transition { kind: TransitionKind::Dissolve, duration: ticks(0.6) });
        }
        if i == 2 {
            c.video_fade_out = ticks(0.8);
        }
        p.track_mut(video_track).unwrap().clips.push(c);
        slots.push(TemplateSlot { media_id: mid, label: labels[i].into(), duration: durs[i], kind: SlotKind::Video });
        cursor += durs[i];
    }

    let mut title = TextStyle::default();
    title.text = "JEJAK PERJALANAN".into();
    title.size = 0.085;
    title.spacing = 0.22;
    title.upper = true;
    let tid = add_text(
        &mut p,
        text_track,
        ticks(0.5),
        ticks(2.6),
        title,
        0.0,
        Some(Anim { kind: AnimKind::Fade, duration: 0.6 }),
        Some(Anim { kind: AnimKind::Fade, duration: 0.5 }),
    );

    Template {
        id: "sinematik-travel".into(),
        name: "Sinematik Travel".into(),
        category: TemplateCategory::Sinematik,
        description: "Gaya film 16:9 24fps dengan filter Sinema, bingkai bioskop, dan larut halus.".into(),
        ratio: p.ratio,
        fps: p.fps,
        accent: [0x142E6C, 0xE8B98A],
        builtin: true,
        slots,
        texts: vec![TextSlot { clip_id: tid, label: "Judul Film".into(), default_text: "JEJAK PERJALANAN".into() }],
        project: p,
    }
}

fn tpl_vlog_estetik() -> Template {
    let mut p = Project::new("vlog-estetik", "Vlog Estetik");
    p.ratio = Ratio::Tall;
    p.fps = 30;
    let video_track = p.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().id;
    let text_track = p.add_track(TrackKind::Text);

    let durs = [ticks(2.5), ticks(2.0), ticks(2.5), ticks(2.5)];
    let labels = ["Sapaan", "Aktivitas 1", "Aktivitas 2", "Penutup"];
    let mut slots = vec![];
    let mut cursor = 0;

    for i in 0..4 {
        let mid = p.new_id();
        p.media.push(placeholder_media(mid, labels[i], durs[i], SlotKind::Any, p.ratio));
        let cid = p.new_id();
        let mut c = Clip::new(cid, Content::Media(mid), cursor, 0, durs[i]);
        c.filter = Some(Filter { name: "pagi".into(), amount: 0.75 });
        c.color.fade = 0.08;
        c.keys.insert(
            Prop::Scale,
            vec![
                Key { t: 0, v: 1.0, ease: Ease::Smooth, bezier: None },
                Key { t: durs[i], v: 1.08, ease: Ease::Smooth, bezier: None },
            ],
        );
        if i > 0 {
            c.transition = Some(Transition { kind: TransitionKind::SlideUp, duration: ticks(0.4) });
        }
        p.track_mut(video_track).unwrap().clips.push(c);
        slots.push(TemplateSlot { media_id: mid, label: labels[i].into(), duration: durs[i], kind: SlotKind::Any });
        cursor += durs[i];
    }

    let mut cap = TextStyle::default();
    cap.text = "Hari yang tenang".into();
    cap.size = 0.065;
    cap.bubble = Some(Bubble::Round);
    cap.background_color = [255, 250, 240];
    cap.color = [35, 30, 28];
    cap.shadow = false;
    let tid = add_text(
        &mut p,
        text_track,
        ticks(0.3),
        ticks(2.2),
        cap,
        0.26,
        Some(Anim { kind: AnimKind::SlideUp, duration: 0.35 }),
        Some(Anim { kind: AnimKind::Fade, duration: 0.3 }),
    );

    Template {
        id: "vlog-estetik".into(),
        name: "Vlog Estetik".into(),
        category: TemplateCategory::Vlog,
        description: "Warna hangat pagi dengan zoom halus dan balon teks untuk vlog harian.".into(),
        ratio: p.ratio,
        fps: p.fps,
        accent: [0xE06A3C, 0xF5B95A],
        builtin: true,
        slots,
        texts: vec![TextSlot { clip_id: tid, label: "Caption Pembuka".into(), default_text: "Hari yang tenang".into() }],
        project: p,
    }
}

fn tpl_promo_produk() -> Template {
    let mut p = Project::new("promo-produk", "Promo Produk");
    p.ratio = Ratio::Square;
    p.fps = 30;
    let video_track = p.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().id;
    let text_track = p.add_track(TrackKind::Text);

    let durs = [ticks(2.0), ticks(2.5), ticks(2.5)];
    let labels = ["Tampilan Produk", "Detail Unggulan", "Ajakan Beli"];
    let mut slots = vec![];
    let mut cursor = 0;

    for i in 0..3 {
        let mid = p.new_id();
        p.media.push(placeholder_media(mid, labels[i], durs[i], SlotKind::Any, p.ratio));
        let cid = p.new_id();
        let mut c = Clip::new(cid, Content::Media(mid), cursor, 0, durs[i]);
        c.filter = Some(Filter { name: "cerah".into(), amount: 0.8 });
        c.color.sharpen = 0.2;
        if i > 0 {
            c.transition = Some(Transition { kind: if i == 1 { TransitionKind::Push } else { TransitionKind::Zoom }, duration: ticks(0.35) });
        }
        p.track_mut(video_track).unwrap().clips.push(c);
        slots.push(TemplateSlot { media_id: mid, label: labels[i].into(), duration: durs[i], kind: SlotKind::Any });
        cursor += durs[i];
    }

    let mut head = TextStyle::default();
    head.text = "DISKON 50%".into();
    head.size = 0.11;
    head.upper = true;
    head.color = [255, 240, 80];
    head.outline = 0.1;
    let t1 = add_text(&mut p, text_track, ticks(0.1), ticks(1.8), head, -0.22, Some(Anim { kind: AnimKind::Bounce, duration: 0.3 }), None);

    let mut cta = TextStyle::default();
    cta.text = "PESAN SEKARANG".into();
    cta.size = 0.08;
    cta.upper = true;
    cta.bubble = Some(Bubble::Tag);
    cta.background_color = [230, 50, 70];
    let t2 = add_text(&mut p, text_track, ticks(4.6), ticks(2.3), cta, 0.24, Some(Anim { kind: AnimKind::ZoomIn, duration: 0.3 }), None);

    Template {
        id: "promo-produk".into(),
        name: "Promo Produk".into(),
        category: TemplateCategory::Promo,
        description: "Format 1:1 cerah & tajam dengan judul diskon dan label ajakan beli.".into(),
        ratio: p.ratio,
        fps: p.fps,
        accent: [0xD0508A, 0xF5B0C0],
        builtin: true,
        slots,
        texts: vec![
            TextSlot { clip_id: t1, label: "Judul Promo".into(), default_text: "DISKON 50%".into() },
            TextSlot { clip_id: t2, label: "Ajakan (CTA)".into(), default_text: "PESAN SEKARANG".into() },
        ],
        project: p,
    }
}

fn tpl_glitch_energi() -> Template {
    let mut p = Project::new("glitch-energi", "Transisi Glitch");
    p.ratio = Ratio::Tall;
    p.fps = 60;
    let video_track = p.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().id;
    let text_track = p.add_track(TrackKind::Text);

    let durs = [ticks(1.5), ticks(1.5), ticks(1.5), ticks(2.0)];
    let labels = ["Aksi 1", "Aksi 2", "Aksi 3", "Aksi 4"];
    let mut slots = vec![];
    let mut cursor = 0;

    for i in 0..4 {
        let mid = p.new_id();
        p.media.push(placeholder_media(mid, labels[i], durs[i], SlotKind::Any, p.ratio));
        let cid = p.new_id();
        let mut c = Clip::new(cid, Content::Media(mid), cursor, 0, durs[i]);
        c.filter = Some(Filter { name: "drama".into(), amount: 0.65 });
        c.fx.push(Fx { kind: if i % 2 == 0 { FxKind::RgbSplit } else { FxKind::Glitch }, amount: 0.35, speed: 1.5 });
        if i > 0 {
            c.transition = Some(Transition { kind: if i % 2 == 1 { TransitionKind::Glitch } else { TransitionKind::RgbSplit }, duration: ticks(0.3) });
        }
        p.track_mut(video_track).unwrap().clips.push(c);
        slots.push(TemplateSlot { media_id: mid, label: labels[i].into(), duration: durs[i], kind: SlotKind::Any });
        cursor += durs[i];
    }

    let mut title = TextStyle::default();
    title.text = "ENERGI PENUH".into();
    title.size = 0.09;
    title.upper = true;
    title.glow = Some([224, 122, 216]);
    let tid = add_text(&mut p, text_track, ticks(0.1), ticks(1.4), title, 0.0, Some(Anim { kind: AnimKind::Glitch, duration: 0.3 }), None);

    Template {
        id: "glitch-energi".into(),
        name: "Transisi Glitch".into(),
        category: TemplateCategory::Transisi,
        description: "Edit 60fps berenergi tinggi dengan efek Glitch, pisah warna RGB, dan judul neon.".into(),
        ratio: p.ratio,
        fps: p.fps,
        accent: [0x8A3FD0, 0xE07AD8],
        builtin: true,
        slots,
        texts: vec![TextSlot { clip_id: tid, label: "Judul Utama".into(), default_text: "ENERGI PENUH".into() }],
        project: p,
    }
}

fn tpl_kenangan_foto() -> Template {
    let mut p = Project::new("kenangan-foto", "Kenangan Foto");
    p.ratio = Ratio::Tall;
    p.fps = 30;
    let video_track = p.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().id;
    let text_track = p.add_track(TrackKind::Text);

    let dur = ticks(2.2);
    let mut slots = vec![];
    let mut cursor = 0;

    for i in 0..5 {
        let mid = p.new_id();
        let label = format!("Foto {}", i + 1);
        p.media.push(placeholder_media(mid, &label, dur, SlotKind::Image, p.ratio));
        let cid = p.new_id();
        let mut c = Clip::new(cid, Content::Media(mid), cursor, 0, dur);
        c.filter = Some(Filter { name: "lembut".into(), amount: 0.8 });
        c.fx.push(Fx { kind: FxKind::Glow, amount: 0.25, speed: 0.0 });
        // Efek Ken Burns bergantian zoom-in dan zoom-out.
        let (s0, s1) = if i % 2 == 0 { (1.0, 1.12) } else { (1.12, 1.0) };
        c.keys.insert(
            Prop::Scale,
            vec![
                Key { t: 0, v: s0, ease: Ease::Smooth, bezier: None },
                Key { t: dur, v: s1, ease: Ease::Smooth, bezier: None },
            ],
        );
        if i > 0 {
            c.transition = Some(Transition { kind: TransitionKind::Dissolve, duration: ticks(0.55) });
        }
        p.track_mut(video_track).unwrap().clips.push(c);
        slots.push(TemplateSlot { media_id: mid, label, duration: dur, kind: SlotKind::Image });
        cursor += dur;
    }

    let mut title = TextStyle::default();
    title.text = "Kenangan Indah".into();
    title.size = 0.08;
    title.italic = true;
    let tid = add_text(
        &mut p,
        text_track,
        ticks(0.3),
        ticks(2.5),
        title,
        0.24,
        Some(Anim { kind: AnimKind::Fade, duration: 0.6 }),
        Some(Anim { kind: AnimKind::Fade, duration: 0.5 }),
    );

    Template {
        id: "kenangan-foto".into(),
        name: "Kenangan Foto".into(),
        category: TemplateCategory::Foto,
        description: "Kolase 5 foto dengan gerak Ken Burns lembut, cahaya hangat, dan transisi larut.".into(),
        ratio: p.ratio,
        fps: p.fps,
        accent: [0x127A6C, 0x6FE0B8],
        builtin: true,
        slots,
        texts: vec![TextSlot { clip_id: tid, label: "Judul Album".into(), default_text: "Kenangan Indah".into() }],
        project: p,
    }
}
