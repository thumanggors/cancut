//! Panel kiri atas: tab ikon, kolom kategori, dan isinya.
use super::cards::{Card, STICKER_GROUPS, STICKERS, TEXT_GROUPS, TEXTS};
use super::theme::{bold, pal, wide};
use super::{App, Tab, Want, clock};
use crate::commands::{ClipPatch, Command, TextPatch};
use crate::look::FILTERS;
use crate::model::*;
use crate::tools::SPEECH_MODELS;
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use egui_phosphor::regular as ic;

pub(super) const TABS: [(Tab, &str, &str); 10] = [
    (Tab::Media, ic::FILM_STRIP, "Media"),
    (Tab::Audio, ic::MUSIC_NOTES, "Audio"),
    (Tab::Text, ic::TEXT_T, "Teks"),
    (Tab::Sticker, ic::STICKER, "Stiker"),
    (Tab::Effect, ic::STAR_FOUR, "Efek"),
    (Tab::Transition, ic::ARROWS_LEFT_RIGHT, "Transisi"),
    (Tab::Subtitle, ic::CLOSED_CAPTIONING, "Subtitle"),
    (Tab::Filter, ic::CIRCLE_HALF, "Filter"),
    (Tab::Adjust, ic::SLIDERS_HORIZONTAL, "Penyesuaian"),
    (Tab::Agent, ic::SPARKLE, "Agent AI"),
];
/// Letak "Rekam suara" di tab Audio dan "Cari" di tab Subtitle.
pub(super) const AUDIO_RECORD: usize = 5;
pub(super) const FIND: usize = 8;
const FX_GROUPS: [(&str, &[FxKind]); 13] = {
    use FxKind::*;
    [
        ("Semua", FxKind::ALL),
        ("Dasar", &[Blur, Glow, EdgeBlur, TiltShift, FocusPulse, MotionBlur, VBlur, ZoomBlur, SpinBlur, Mosaic, Flash, Letterbox, Opening]),
        ("Gerak", &[Shake, ZoomPulse, Heartbeat, Jump, Swing, Roll, Handheld, PushIn, SlowSpin, Strobe]),
        ("Retro", &[OldFilm, Super8, Grain, Dust, Vhs, Camcorder, FilmStrip, Polaroid, CurvedTv, Scanline, Interlace, Static]),
        ("Glitch", &[Glitch, RgbSplit, BrokenBlocks, Hologram, Matrix, ScanBar, Viewfinder, Game8]),
        ("Cahaya", &[LightLeak, Rays, Flare, Bokeh, Sparkle, Rainbow, Aurora, Candle, Spotlight, Disco, Laser]),
        ("Alam", &[Snow, Rain, Storm, Fog, Smoke, Embers, Petals, Leaves, Bubbles, Fireflies, Underwater]),
        ("Pesta", &[Confetti, Hearts, Fireworks, StarFall]),
        ("Layar bagi", &[Split2, Split3, Split4, Split9, PopArt, Mirror, BlurFrame, Binoculars]),
        ("Distorsi", &[Wave, Ripple, Swirl, Fisheye, Bulge, Pinch, Heat, Glass, GlassBlocks, Shatter, Kaleido, Tunnel, TinyPlanet, Reflection]),
        ("Seni", &[Sketch, Oil, Watercolor, Comic, Hatch, Halftone, Neon, Emboss, Stencil, Blueprint, Duotone, Posterize, RedOnly]),
        ("Suasana", &[Horror, Flicker, NightVision, Thermal, XRay, Invert]),
        ("Tubuh", &[BodyNeon, BodyAura, BodyElectric, BodyFire, BodyCutout, BodyClone, BodyColor, BodyDark, BodyPixel, BodyRush]),
    ]
};
const TR_GROUPS: [(&str, &[TransitionKind]); 13] = {
    use TransitionKind::*;
    [
        ("Semua", TransitionKind::ALL),
        ("Dasar", &[Dissolve, FadeBlack, FadeWhite, Blur, Pixelate, Bloom, Invert]),
        ("Usap", &[WipeLeft, WipeRight, WipeUp, WipeDown, Diagonal, DiagonalBack, Split, SplitV, Clock, Fan, Blinds, VBlinds, Stripes, Zigzag, WaveEdge, Slices]),
        ("Geser", &[Slide, SlideRight, SlideUp, SlideDown, Push, PushRight, PushUp, PushDown, Drop, Swing]),
        ("Kamera", &[Whip, WhipRight, WhipUp, WhipDown, Zoom, ZoomOut, ZoomBlur, ZoomSpin, Spin, SpinBack, FlipH, FlipV, Cube, CubeUp, Stretch, StretchUp, Shake, SpinBlur, MotionBlur, PanZoom, PanTilt, Roll]),
        ("Cahaya", &[LightLeak, Flare, Rays, Strobe, Neon, Burn]),
        ("Glitch", &[Glitch, RgbSplit, Static, Blocks, Vhs, Hologram]),
        ("Distorsi", &[Swirl, Ripple, Wave, Shatter, Fisheye, Glass, GlassBlocks, Heat, Mirror, Kaleido]),
        ("Bentuk", &[Circle, Iris, Star, Heart, Diamond, Triangle, Box, Cross, Hexagons, Dots, Checker, Mosaic, Scatter, Spiral]),
        ("Alam", &[Ink, Clouds, Brush, Fog, Petals, Bubbles]),
        ("Pesta", &[Confetti, Hearts]),
        ("Overlay", &[Snowfall, Sparkles, Film]),
        ("Grafis (MG)", &[Bars, BarsUp, Curtain, Ring]),
    ]
};

impl App {
    pub(crate) fn left_panel(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.spacing_mut().item_spacing.y = 0.0;
        if !self.small {
        // Lebar tab mengikuti panjang namanya.
        let f = FontId::proportional(11.0);
        let text: Vec<f32> = TABS.iter().map(|t| ui.painter().layout_no_wrap(t.2.into(), f.clone(), c.text).size().x).collect();
        let pad = ((ui.available_width() - 12.0 - text.iter().sum::<f32>()) / TABS.len() as f32).clamp(6.0, 26.0);
        egui::ScrollArea::horizontal().id_salt("tab-kiri").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(6.0);
                for ((t, icon, l), w) in TABS.into_iter().zip(text) {
                    let on = self.tab == t;
                    let (r, resp) = ui.allocate_exact_size(vec2(w + pad, 52.0), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, format!("Tab {l}")));
                    let p = ui.painter();
                    let col = if on { c.accent } else if resp.hovered() { c.text } else { c.dim };
                    if resp.has_focus() {
                        p.rect_stroke(r.shrink(2.0), 6, Stroke::new(1.5, c.accent), StrokeKind::Inside);
                    }
                    p.text(pos2(r.center().x, r.top() + 19.0), Align2::CENTER_CENTER, icon, FontId::proportional(19.0), col);
                    p.text(pos2(r.center().x, r.bottom() - 13.0), Align2::CENTER_CENTER, l, f.clone(), col);
                    if resp.clicked() {
                        self.tab = t;
                        self.search.clear();
                    }
                }
            });
        });
        let y = ui.cursor().top();
        ui.painter().hline(ui.max_rect().expand(2.0).x_range(), y, Stroke::new(1.0, c.line));
        }
        let subs: Vec<&str> = match self.tab {
            Tab::Media => vec!["Semua", "Video", "Foto", "Audio"],
            Tab::Audio => vec!["Musik saya", "Musik", "Efek suara", "Cari daring", "Teks jadi suara", "Rekam suara", "Ketukan", "Hak cipta"],
            Tab::Text => TEXT_GROUPS.to_vec(),
            Tab::Sticker => STICKER_GROUPS.to_vec(),
            Tab::Effect => FX_GROUPS.iter().map(|g| g.0).collect(),
            Tab::Transition => TR_GROUPS.iter().map(|g| g.0).collect(),
            Tab::Subtitle => vec!["Otomatis", "Daftar", "Gaya", "Gaya kata", "Terjemahan", "Edit lewat teks", "Lirik", "Rapikan ucapan", "Cari"],
            Tab::Filter => filter_groups(),
            Tab::Adjust => vec!["Lapisan", "LUT"],
            Tab::Agent => vec![],
        };
        let sub = if subs.is_empty() { 0 } else { self.subnav(ui, &subs) };
        egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 8, top: 10, bottom: 6 })).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 7.0;
            match self.tab {
                Tab::Media => self.media_tab(ui, sub),
                Tab::Audio => self.audio_tab(ui, sub),
                Tab::Text => self.text_tab(ui, sub),
                Tab::Sticker => {
                    let v: Vec<Card> = (0..STICKERS.len()).filter(|i| STICKERS[*i].group == STICKER_GROUPS[sub]).map(Card::Sticker).collect();
                    self.placing_grid(ui, if self.small { "Ketuk stiker untuk menaruhnya di garis putar." } else { "Klik atau tarik stiker ke timeline." }, &v);
                }
                Tab::Effect => self.effect_tab(ui, sub),
                Tab::Transition => self.transition_tab(ui, sub),
                Tab::Subtitle => self.subtitle_tab(ui, sub),
                Tab::Filter => self.filter_tab(ui, subs[sub]),
                Tab::Adjust => self.adjust_tab(ui, sub),
                Tab::Agent => self.agent_tab(ui),
            }
        });
    }
    /// Kolom kategori di sisi kiri panel.
    fn subnav(&mut self, ui: &mut egui::Ui, items: &[&str]) -> usize {
        let c = pal(ui.ctx());
        let mut cur = self.sub.get(&self.tab).copied().unwrap_or(0).min(items.len() - 1);
        if self.small {
            // Layar sempit: kategori berderet ke samping.
            egui::Panel::top("kategori-hp").exact_size(42.0).show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 3))).show(ui, |ui| {
                egui::ScrollArea::horizontal().id_salt(("kategori", self.tab)).auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (i, l) in items.iter().enumerate() {
                            let r = ui.add(egui::Button::selectable(i == cur, *l));
                            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, i == cur, format!("Bagian {l}")));
                            if r.clicked() {
                                cur = i;
                            }
                        }
                    });
                });
            });
            self.sub.insert(self.tab, cur);
            return cur;
        }
        egui::Panel::left("kategori").exact_size(98.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { left: 2, right: 4, top: 10, bottom: 4 })).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            egui::ScrollArea::vertical().id_salt(("kategori", self.tab)).auto_shrink(false).show(ui, |ui| {
            for (i, l) in items.iter().enumerate() {
                let on = i == cur;
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, format!("Bagian {l}")));
                if on || resp.hovered() {
                    ui.painter().rect_filled(r, 6, if on { c.raised } else { c.raised.gamma_multiply(0.5) });
                }
                if resp.has_focus() {
                    ui.painter().rect_stroke(r, 6, Stroke::new(1.5, c.accent), StrokeKind::Inside);
                }
                ui.painter().text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, *l, FontId::proportional(12.0), if on { c.text } else { c.dim });
                if resp.clicked() {
                    cur = i;
                    self.search.clear();
                }
            }
            });
        });
        self.sub.insert(self.tab, cur);
        cur
    }
    /// Kartu yang ditaruh di garis putar atau dipasang ke klip terpilih.
    fn placing_grid(&mut self, ui: &mut egui::Ui, hint: &str, v: &[Card]) {
        let c = pal(ui.ctx());
        if v.is_empty() {
            ui.label(RichText::new(format!("Tidak ada yang bernama \"{}\".", self.search.trim())).color(c.dim));
            return;
        }
        ui.label(RichText::new(hint).color(c.dim).small());
        let sel = self.visual_selection();
        let cl = sel.and_then(|id| self.p.clip(id)).cloned();
        let on = |k: Card| {
            cl.as_ref().is_some_and(|c| match k {
                Card::Fx(k) => c.fx.iter().any(|f| f.kind == k),
                Card::Filter(i) => c.filter.as_ref().is_some_and(|f| f.name == FILTERS[i].id),
                Card::Transition(k) => c.transition.is_some_and(|t| t.kind == k),
                _ => false,
            })
        };
        let hit = egui::ScrollArea::vertical().id_salt(("kisi", self.sub.get(&self.tab).copied())).auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 4.0);
            self.card_grid(ui, v, on)
        });
        if let Some(k) = hit.inner {
            self.apply_card(k, sel, self.playhead);
        }
    }

    /// Kolom cari. Selagi diisi, semua kartu tab ini disaring menurut namanya.
    fn searched(&mut self, ui: &mut egui::Ui, all: impl Iterator<Item = Card>, group: Vec<Card>) -> Vec<Card> {
        if !self.effects_ready() {
            ui.label(RichText::new("Menyiapkan contoh efek…").color(pal(ui.ctx()).dim).small());
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        let r = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(format!("{} Cari", ic::MAGNIFYING_GLASS)).desired_width(ui.available_width() - 8.0));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Cari"));
        let q = self.search.trim().to_lowercase();
        if q.is_empty() { group } else { all.filter(|k| k.label().to_lowercase().contains(&q)).collect() }
    }
    fn effect_tab(&mut self, ui: &mut egui::Ui, sub: usize) {
        let v = self.searched(ui, FxKind::ALL.iter().map(|k| Card::Fx(*k)), FX_GROUPS[sub].1.iter().map(|k| Card::Fx(*k)).collect());
        let hint = if FX_GROUPS[sub].0 == "Tubuh" { "Mengikuti siluet orang di klip video yang dipilih. Siluetnya dicari dulu di perangkat ini." } else if self.visual_selection().is_some() { "Dipasang ke klip terpilih. Klik lagi untuk melepas." } else { "Tanpa klip terpilih, efek menjadi lapisan di garis putar." };
        self.placing_grid(ui, hint, &v);
    }
    fn filter_tab(&mut self, ui: &mut egui::Ui, group: &str) {
        let v = self.searched(ui, (0..FILTERS.len()).map(Card::Filter), (0..FILTERS.len()).filter(|i| group == "Semua" || FILTERS[*i].group == group).map(Card::Filter).collect());
        if let Some((id, f)) = self.visual_selection().and_then(|id| Some((id, self.p.clip(id)?.filter.clone()?))) {
            let mut k = f.amount * 100.0;
            ui.horizontal(|ui| {
                ui.label("Kekuatan");
                ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(60.0);
                let r = ui.add(egui::Slider::new(&mut k, 0.0..=100.0).fixed_decimals(0).suffix("%"));
                if r.changed() {
                    self.patch(id, ClipPatch { filter: Some(Some(Filter { amount: k / 100.0, ..f })), ..Default::default() }, "filter");
                }
                if r.drag_stopped() {
                    self.seal();
                }
            });
        }
        let hint = if self.visual_selection().is_some() { "Dipasang ke klip terpilih. Klik lagi untuk melepas." } else { "Tanpa klip terpilih, filter menjadi lapisan di garis putar." };
        self.placing_grid(ui, hint, &v);
    }

    fn adjust_tab(&mut self, ui: &mut egui::Ui, sub: usize) {
        let c = pal(ui.ctx());
        if sub == 1 {
            ui.label(RichText::new("File .cube dari kamera atau koreksi warna Anda sendiri.").color(c.dim));
            if wide(ui, true, "Pilih file .cube") {
                self.pick_lut(self.visual_selection());
            }
            ui.label(RichText::new("Dipasang ke klip terpilih. Tanpa pilihan, menjadi lapisan penyesuaian.").color(c.dim).small());
            return;
        }
        if let Some(id) = self.visual_selection()
            && ui.button(format!("{} Atur warna klip terpilih", ic::SLIDERS_HORIZONTAL)).clicked()
        {
            self.selection = vec![id];
            self.side = super::Side::Color;
            self.sheet = Some(super::Sheet::Clip);
        }
        ui.label(RichText::new("Lapisan penyesuaian mengubah warna semua gambar di bawahnya, selama lapisan itu terlihat di timeline.").color(c.dim));
        if wide(ui, true, "Tambah lapisan penyesuaian") {
            let v = self.run(Command::AddAdjustment { start: secs(self.playhead), duration: 5.0, set: Default::default() });
            self.selection = v.and_then(|v| v["clip"].as_u64()).into_iter().collect();
            self.side = super::Side::Color;
        }
    }
    /// Pilih LUT untuk klip, atau untuk lapisan baru.
    pub(crate) fn pick_lut(&mut self, clip: Option<u64>) {
        self.ask(Want::Lut(clip));
    }
    pub(crate) fn use_lut(&mut self, f: std::path::PathBuf, clip: Option<u64>) {
        if let Err(e) = std::fs::read_to_string(&f).map_err(anyhow::Error::from).and_then(|s| crate::compositor::Lut3d::parse(&s)) {
            return self.fail(format!("{e:#}"));
        }
        let set = ClipPatch { lut: Some(Some(Lut { path: f.to_string_lossy().into_owned(), amount: 1.0 })), ..Default::default() };
        match clip {
            Some(clip) => self.run(Command::SetClip { clip, set }),
            None => self.run(Command::AddAdjustment { start: secs(self.playhead), duration: 5.0, set: Box::new(set) }),
        };
    }

    fn audio_tab(&mut self, ui: &mut egui::Ui, sub: usize) {
        let c = pal(ui.ctx());
        match sub {
            0 => self.media_tab(ui, 3),
            1 => self.music_library(ui),
            2 => self.sfx_library(ui),
            3 => self.sound_online(ui),
            5 => self.record_tab(ui),
            7 => self.copyright(ui),
            4 => {
                ui.label(RichText::new(format!("Dibacakan oleh suara {} di {} ini.", crate::sistem::NAMA, crate::sistem::PERANGKAT)).color(c.dim).small());
                let r = ui.add(egui::TextEdit::multiline(&mut self.speech.text).desired_rows(4).desired_width(f32::INFINITY).hint_text("Tulis kalimat yang dibacakan"));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Kalimat yang dibacakan"));
                let ok = self.voice_picker(ui);
                if wide(ui, ok && !self.speech.text.trim().is_empty(), "Buat suara") {
                    self.speak(vec![(self.playhead, None, self.speech.text.clone())]);
                }
                if !self.subtitles().is_empty() && ui.add_enabled(ok, egui::Button::new("Bacakan semua subtitle")).clicked() {
                    self.speak_subtitles();
                }
            }
            _ => {
                ui.label(RichText::new("Cari ketukan musik, lalu potong video mengikuti ketukannya. Penanda juga bisa dipasang sendiri dengan tombol M.").color(c.dim));
                let music = self.selection.iter().copied().find(|id| self.p.clip(*id).and_then(|c| c.media_id()).and_then(|m| self.p.media(m)).is_some_and(|m| m.has_audio)).or_else(|| self.p.tracks.iter().filter(|t| t.kind == TrackKind::Audio).flat_map(|t| &t.clips).next().map(|c| c.id));
                if wide(ui, music.is_some(), "Cari ketukan") {
                    self.find_beats(music.unwrap());
                }
                let marks = !self.p.markers.is_empty();
                let main = self.main_track();
                if ui.add_enabled(marks && main.is_some(), egui::Button::new("Potong video mengikuti ketukan")).clicked()
                    && let Some(track) = main
                    && let Some(v) = self.run(Command::CutToBeat { track, min: 0.4 })
                {
                    self.say(format!("{} pergantian klip pas di ketukan", v["on_beat"]));
                }
                if ui.add_enabled(marks, egui::Button::new("Hapus semua penanda")).clicked() {
                    self.run(Command::SetMarkers { at: vec![] });
                }
                if marks {
                    ui.label(RichText::new(format!("{} penanda di timeline", self.p.markers.len())).color(c.dim));
                }
            }
        }
    }
    pub(crate) fn find_beats(&mut self, clip: u64) {
        if let Some(v) = self.run(Command::AddBeats { clip }) {
            self.say(format!("{} ketukan ditemukan", v["count"]));
        }
    }
    /// Track video utama: yang paling bawah.
    pub(crate) fn main_track(&self) -> Option<u64> {
        self.p.tracks.iter().find(|t| t.kind == TrackKind::Video).map(|t| t.id)
    }
    pub(crate) fn speak_subtitles(&mut self) {
        let v = self.subtitles();
        let items = v.iter().enumerate().map(|(i, s)| (s.1, v.get(i + 1).map(|n| n.1 - s.1), s.3.clone())).filter(|x| !x.2.trim().is_empty()).collect();
        self.speak(items);
    }

    fn media_tab(&mut self, ui: &mut egui::Ui, sub: usize) {
        let c = pal(ui.ctx());
        if ui.add_sized([ui.available_width(), 34.0], egui::Button::new(bold(format!("{} Impor", ic::PLUS)).color(c.accent))).on_hover_text(format!("{}+I, atau tarik file ke jendela", crate::sistem::CTRL)).clicked() {
            self.pick_files();
        }
        let p = self.p.clone();
        if p.media.is_empty() {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| ui.label(RichText::new("Belum ada media.\nVideo, foto, dan musik yang diimpor muncul di sini.\nFile asli tidak pernah diubah.").color(c.dim)));
            return;
        }
        let mut cmds = vec![];
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            super::theme::reveal(ui);
            let n = (ui.available_width() / 118.0).floor().max(2.0);
            let w = ((ui.available_width() - 4.0 - 8.0 * (n - 1.0)) / n).floor();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::TOP).with_main_wrap(true), |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
                for m in p.media.iter().filter(|m| match sub {
                    1 => m.kind == MediaKind::Video,
                    2 => m.kind == MediaKind::Image,
                    3 => m.kind == MediaKind::Audio,
                    _ => true,
                }) {
                    let (r, resp) = ui.allocate_exact_size(vec2(w, w * 0.56 + 22.0), if self.small { Sense::click() } else { Sense::click_and_drag() });
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Media {}", m.name)));
                    let img = Rect::from_min_size(r.min, vec2(w, w * 0.56));
                    let paint = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                    paint.rect_filled(img, 6, c.raised);
                    let a = self.lib.asset(m);
                    let tex = match (&a.proxy, &*a.image.read().unwrap()) {
                        (Some(reel), _) if !reel.is_empty() => {
                            // Seperempat awal video biasanya lebih mewakili daripada frame pertama.
                            let k = (reel.index(m.duration / 4)).min(reel.len() - 1);
                            let k = if reel.done.load(std::sync::atomic::Ordering::Acquire) { k } else { 0 };
                            self.thumb(ui, reel.id, k, || reel.decode(k).ok())
                        }
                        (_, Some(f)) => self.thumb(ui, f.id, 0, || Some(crate::media::Frame::new(f.w, f.h, f.data.clone()))),
                        _ => None,
                    };
                    match tex {
                        Some(t) => {
                            let k = (img.width() / m.width.max(1) as f32).min(img.height() / m.height.max(1) as f32);
                            let q = Rect::from_center_size(img.center(), vec2(m.width as f32 * k, m.height as f32 * k));
                            paint.image(t, q, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        None => {
                            let i = if m.kind == MediaKind::Audio { ic::MUSIC_NOTES } else { ic::HOURGLASS };
                            paint.text(img.center(), Align2::CENTER_CENTER, i, FontId::proportional(26.0), c.dim);
                        }
                    }
                    let lost = a.error.lock().unwrap().is_some() || !a.media.path.is_empty() && self.tl_missing(&a.media.path);
                    if lost {
                        paint.rect_filled(img, 6, Color32::from_black_alpha(150));
                        paint.text(img.center(), Align2::CENTER_CENTER, "File hilang", FontId::proportional(13.0), Color32::from_rgb(255, 140, 140));
                    }
                    if m.kind != MediaKind::Image {
                        let g = paint.layout_no_wrap(clock(m.duration), FontId::proportional(11.0), Color32::WHITE);
                        let b = Rect::from_min_size(img.right_bottom() - g.size() - vec2(12.0, 8.0), g.size() + vec2(8.0, 4.0));
                        paint.rect_filled(b, 4, Color32::from_black_alpha(170));
                        paint.galley(b.min + vec2(4.0, 2.0), g, Color32::WHITE);
                    }
                    let used = p.clips().any(|x| x.media_id() == Some(m.id));
                    let name: String = if m.name.chars().count() > 17 { m.name.chars().take(16).chain(['…']).collect() } else { m.name.clone() };
                    paint.text(pos2(r.left() + 2.0, r.bottom() - 9.0), Align2::LEFT_CENTER, name, FontId::proportional(12.0), if used { c.text } else { c.dim });
                    if resp.hovered() {
                        paint.rect_stroke(img, 6, Stroke::new(1.5, c.accent), StrokeKind::Inside);
                    }
                    let plus = ui.place(Rect::from_min_size(img.right_top() + vec2(-32.0, 5.0), vec2(27.0, 25.0)), egui::Button::new(RichText::new(ic::PLUS).color(c.on_accent)).fill(c.accent.gamma_multiply(0.95)));
                    plus.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Tambahkan {}", m.name)));
                    if plus.on_hover_text("Tambahkan ke timeline").clicked() || resp.double_clicked() {
                        cmds.push(Command::AddClip { media: m.id, track: None, start: None, src_in: None, src_out: None });
                    }
                    if !self.small {
                        resp.dnd_set_drag_payload(m.id);
                    }
                    let info = match m.kind {
                        MediaKind::Audio => m.name.clone(),
                        _ => format!("{}\n{}x{}{}", m.name, m.width, m.height, if m.kind == MediaKind::Video { format!(", {:.4} fps", (m.fps * 100.0).round() / 100.0) } else { String::new() }),
                    };
                    resp.context_menu(|ui| {
                        if ui.button("Tambahkan ke timeline").clicked() {
                            cmds.push(Command::AddClip { media: m.id, track: None, start: None, src_in: None, src_out: None });
                            ui.close();
                        }
                        if ui.button("Hubungkan ulang file…").clicked() {
                            self.ask(Want::Relink(m.id));
                            ui.close();
                        }
                        if ui.button(RichText::new("Keluarkan dari proyek").color(c.danger)).on_hover_text("File aslinya tidak dihapus").clicked() {
                            cmds.push(Command::RemoveMedia { media: m.id });
                            ui.close();
                        }
                    });
                    resp.on_hover_text(info);
                }
            });
        });
        for x in cmds {
            if let Some(v) = self.run(x)
                && let Some(id) = v["clip"].as_u64()
            {
                self.selection = vec![id];
                if self.p.clips().count() == 1 {
                    self.tl.fit = true;
                }
            }
        }
    }
    /// Cek keberadaan file paling sering sekali per beberapa detik.
    fn tl_missing(&self, path: &str) -> bool {
        use std::collections::HashMap;
        use std::sync::Mutex;
        use std::time::Instant;
        static C: Mutex<Option<HashMap<String, (Instant, bool)>>> = Mutex::new(None);
        let mut g = C.lock().unwrap();
        let m = g.get_or_insert_default();
        match m.get(path) {
            Some((t, v)) if t.elapsed().as_secs() < 4 => *v,
            _ => {
                let v = !std::path::Path::new(path).exists();
                m.insert(path.into(), (Instant::now(), v));
                v
            }
        }
    }

    fn text_tab(&mut self, ui: &mut egui::Ui, sub: usize) {
        let v = self.searched(ui, (0..TEXTS.len()).filter(|i| TEXT_GROUPS.contains(&TEXTS[*i].group)).map(Card::Text), (0..TEXTS.len()).filter(|i| TEXTS[*i].group == TEXT_GROUPS[sub]).map(Card::Text).collect());
        self.placing_grid(ui, if self.small { "Ketuk untuk menaruh teks di garis putar." } else { "Klik untuk menaruh teks di garis putar, atau tarik ke timeline." }, &v);
    }

    fn transition_tab(&mut self, ui: &mut egui::Ui, sub: usize) {
        // Transisi menempel di awal klip; pilih klip kedua dari sambungan.
        let cl = self.visual_selection().and_then(|id| self.p.clip(id)).cloned();
        if let Some((cl, t)) = cl.as_ref().and_then(|c| Some((c, c.transition?))) {
            let mut d = secs(t.duration);
            ui.horizontal(|ui| {
                ui.label("Lama");
                ui.spacing_mut().slider_width = (ui.available_width() - 160.0).max(50.0);
                let r = ui.add(egui::Slider::new(&mut d, 0.1..=3.0).fixed_decimals(1).suffix(" dtk"));
                if r.changed() {
                    self.run_merged(Command::SetTransition { clip: cl.id, kind: Some(t.kind), duration: Some(d) }, Some(format!("{}-transisi", cl.id)));
                }
                if r.drag_stopped() {
                    self.seal();
                }
                if ui.button("Hapus").on_hover_text("Hapus transisi ini").clicked() {
                    self.run(Command::SetTransition { clip: cl.id, kind: None, duration: None });
                }
            });
        }
        let hint = if cl.is_some() { "Dipasang di awal klip terpilih." } else { if self.small { "Pilih klip kedua dari sambungan, lalu ketuk transisi." } else { "Pilih klip kedua dari sambungan, atau tarik transisi ke klip itu." } };
        let v = self.searched(ui, TransitionKind::ALL.iter().map(|k| Card::Transition(*k)), TR_GROUPS[sub].1.iter().map(|k| Card::Transition(*k)).collect());
        self.placing_grid(ui, hint, &v);
    }

    pub(crate) fn model_picker(&mut self, ui: &mut egui::Ui) {
        let cur = SPEECH_MODELS.iter().find(|m| m.id == self.settings.whisper_model).unwrap_or(&SPEECH_MODELS[1]);
        let old = (self.settings.whisper_model.clone(), self.settings.language.clone());
        ui.label("Model suara");
        egui::ComboBox::from_id_salt("model-suara").width(ui.available_width() - 10.0).selected_text(cur.label).show_ui(ui, |ui| {
            for m in &SPEECH_MODELS {
                ui.selectable_value(&mut self.settings.whisper_model, m.id.to_string(), m.label);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Bahasa ucapan");
            let langs = crate::speech::LANGUAGES;
            let l = langs.iter().find(|l| l.0 == self.settings.language).map_or("Indonesia", |l| l.1);
            egui::ComboBox::from_id_salt("bahasa").selected_text(l).show_ui(ui, |ui| {
                for (id, n) in langs {
                    ui.selectable_value(&mut self.settings.language, id.to_string(), n);
                }
            });
        });
        if crate::tools::speech_model_path(&self.settings.whisper_model).is_none() {
            let c = pal(ui.ctx());
            ui.label(RichText::new(format!("Model ini belum ada. Sekali unduh {} dari Hugging Face saat pertama dipakai.", crate::export::human(cur.bytes))).color(c.dim).small());
        }
        if old != (self.settings.whisper_model.clone(), self.settings.language.clone()) {
            self.save_settings();
        }
    }

    fn subtitle_tab(&mut self, ui: &mut egui::Ui, sub: usize) {
        match sub {
            0 => self.subtitle_auto(ui),
            1 => self.subtitle_list(ui),
            2 | 3 => {
                let (group, hint) = if sub == 2 { ("Subtitle", "Gaya dipasang ke semua subtitle sekaligus.") } else { ("Kata", "Kata menyala satu per satu mengikuti ucapan. Dipasang ke semua subtitle.") };
                let v: Vec<Card> = (0..TEXTS.len()).filter(|i| TEXTS[*i].group == group).map(Card::Subtitle).collect();
                self.placing_grid(ui, hint, &v);
            }
            4 => self.subtitle_translate(ui),
            5 => self.transcript_edit(ui),
            6 => self.lyrics_tab(ui),
            7 => self.clutter_tab(ui),
            _ => self.find_tab(ui),
        }
    }
    fn subtitle_auto(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label(RichText::new("Subtitle dibuat di perangkat ini. Suara tidak diunggah ke mana pun.").color(c.dim));
        self.model_picker(ui);
        let voiced = |id: &u64| self.p.clip(*id).and_then(|c| c.media_id()).and_then(|m| self.p.media(m)).is_some_and(|m| m.has_audio);
        let sel: Vec<u64> = self.selection.iter().copied().filter(voiced).collect();
        let label: String = if sel.is_empty() { "Buat subtitle untuk semua video".into() } else { format!("Buat subtitle untuk {} klip terpilih", sel.len()) };
        let busy = self.want_subtitle.is_some();
        if wide(ui, !busy, &label) {
            self.request_subtitle(sel, true);
        }
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Mendengarkan ucapan…");
            });
        }
        ui.separator();
        self.caption_files(ui);
    }
    fn subtitle_translate(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let n = self.subtitles().len();
        ui.label(RichText::new("Diterjemahkan oleh AI yang Anda hubungkan di tab Agent AI. Hanya teks subtitle yang dikirim, setelah Anda izinkan.").color(c.dim));
        ui.horizontal(|ui| {
            ui.label("Ke bahasa");
            egui::ComboBox::from_id_salt("bahasa-tujuan").selected_text(&self.translate_to).show_ui(ui, |ui| {
                for l in crate::translate::LANGUAGES {
                    ui.selectable_value(&mut self.translate_to, l.to_string(), l);
                }
            });
        });
        ui.checkbox(&mut self.translate_two, "Tampilkan dua bahasa");
        let cl = self.client();
        self.check_provider();
        let ready = self.ready(&cl);
        if wide(ui, n > 0 && ready, "Terjemahkan subtitle") {
            self.ask_translate = true;
        }
        if n == 0 {
            ui.label(RichText::new("Belum ada subtitle untuk diterjemahkan.").color(c.dim));
        } else if !ready && ui.button("Hubungkan AI").clicked() {
            self.tab = Tab::Agent;
        }
    }
    /// Memotong video dengan mencoret kalimat yang tidak dipakai.
    fn transcript_edit(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label(RichText::new("Pilih klip yang ada ucapannya. Coret kalimat yang tidak dipakai, lalu videonya ikut terpotong.").color(c.dim));
        let p = self.p.clone();
        let Some((cl, m)) = self.selection.first().and_then(|id| p.clip(*id)).and_then(|c| Some((c, p.media(c.media_id()?).filter(|m| m.has_audio)?))) else {
            ui.label(bold("Belum ada klip bersuara yang dipilih."));
            return;
        };
        let a = self.lib.asset(m);
        let Some(t) = a.transcript.read().unwrap().clone() else {
            if self.lib.is_running(&a, "transcript") {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Mendengarkan ucapan…");
                });
            } else {
                self.model_picker(ui);
                if wide(ui, true, "Tulis ucapan di klip ini") {
                    crate::speech::transcribe(&self.lib, &a, &self.settings.whisper_model, &self.settings.language);
                }
            }
            return;
        };
        if self.struck.0 != cl.id {
            self.struck = (cl.id, Default::default());
        }
        let lines: Vec<&(Ticks, Ticks, String)> = t.iter().filter(|l| l.1 > cl.src_in && l.0 < cl.src_out).collect();
        let n = self.struck.1.len();
        if wide(ui, n > 0, &format!("Buang {n} bagian yang dicoret")) {
            let ranges = lines.iter().filter(|l| self.struck.1.contains(&l.0)).map(|l| (secs(l.0), secs(l.1))).collect();
            if self.run(Command::CutRanges { clip: cl.id, ranges }).is_some() {
                self.struck.1.clear();
                self.say("Bagian yang dicoret sudah dibuang");
            }
            return;
        }
        egui::ScrollArea::vertical().id_salt("naskah").auto_shrink(false).show(ui, |ui| {
            super::theme::reveal(ui);
            for l in lines {
                ui.horizontal(|ui| {
                    let gone = self.struck.1.contains(&l.0);
                    let b = ui.add(egui::Button::new(if gone { ic::ARROW_COUNTER_CLOCKWISE } else { ic::SCISSORS }).fill(Color32::TRANSPARENT));
                    b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {}", if gone { "Pakai lagi" } else { "Coret" }, l.2)));
                    if b.clicked() && !self.struck.1.remove(&l.0) {
                        self.struck.1.insert(l.0);
                    }
                    let mut s = RichText::new(&l.2);
                    if gone {
                        s = s.strikethrough().color(c.dim);
                    }
                    if ui.add(egui::Label::new(s).wrap().sense(Sense::click())).clicked() {
                        self.seek(cl.timeline_time(l.0.max(cl.src_in)));
                    }
                });
            }
        });
    }
    fn subtitle_list(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let subs: Vec<(u64, Ticks, String)> = self.p.tracks.iter().flat_map(|t| &t.clips).filter_map(|c| c.text().filter(|t| t.subtitle).map(|t| (c.id, c.start, t.text.clone()))).collect();
        if subs.is_empty() {
            ui.label(RichText::new("Belum ada subtitle. Buat di bagian Otomatis, atau impor filenya.").color(c.dim));
            self.caption_files(ui);
            return;
        }
        ui.horizontal(|ui| {
            ui.label(bold(format!("{} baris", subs.len())));
            if ui.button("Bacakan").on_hover_text("Ubah semua subtitle menjadi suara").clicked() {
                self.speech.voices.get_or_insert_with(crate::tts::voices);
                if self.speech.voice.is_empty() {
                    self.speech.voice = self.speech.voices.as_ref().and_then(|v| v.first()).map(|v| v.id.clone()).unwrap_or_default();
                }
                self.speak_subtitles();
            }
        });
        self.caption_files(ui);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            super::theme::reveal(ui);
            for (id, t, s) in subs {
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new(clock(t)).small().color(c.dim)).frame(false)).clicked() {
                        self.selection = vec![id];
                        self.seek(t);
                    }
                    let mut v = s.clone();
                    let r = ui.add(egui::TextEdit::multiline(&mut v).desired_rows(1).desired_width(ui.available_width() - 6.0));
                    if r.changed() {
                        self.run_merged(Command::SetText { clip: id, set: TextPatch { text: Some(v), ..Default::default() } }, Some(format!("{id}-isi")));
                    }
                    if r.lost_focus() {
                        self.seal();
                    }
                });
            }
        });
    }

    /// Mulai transkrip yang belum ada; subtitle dipasang setelah semuanya siap.
    pub(crate) fn request_subtitle(&mut self, clips: Vec<u64>, again: bool) {
        let p = self.p.clone();
        let targets = subtitle_media(&p, &clips);
        if targets.is_empty() {
            self.fail("Tidak ada klip bersuara di timeline");
            return;
        }
        for m in targets {
            let a = self.lib.asset(p.media(m).unwrap());
            if again {
                *a.transcript.write().unwrap() = None;
            }
            crate::speech::transcribe(&self.lib, &a, &self.settings.whisper_model, &self.settings.language);
        }
        self.want_subtitle = Some(clips);
    }
    pub(crate) fn pending_subtitle(&mut self) {
        let Some(clips) = self.want_subtitle.clone() else { return };
        let p = self.p.clone();
        let mut ready = true;
        for m in subtitle_media(&p, &clips) {
            let a = self.lib.asset(p.media(m).unwrap());
            if a.transcript.read().unwrap().is_none() {
                ready = false;
                if !self.lib.is_running(&a, "transcript") {
                    // Selesai tanpa hasil: gagal atau dibatalkan.
                    if a.transcript.read().unwrap().is_none() {
                        self.want_subtitle = None;
                        return;
                    }
                }
            }
        }
        if ready {
            self.want_subtitle = None;
            if let Some(v) = self.run(Command::AutoSubtitle { clips, style: Default::default() }) {
                match v["count"].as_u64().unwrap_or(0) {
                    0 => self.fail("Tidak ada ucapan yang terdengar jelas"),
                    n => self.say(format!("{n} baris subtitle ditambahkan")),
                }
            }
        }
    }
}

fn filter_groups() -> Vec<&'static str> {
    let mut v = vec!["Semua"];
    for r in &FILTERS {
        if !v.contains(&r.group) {
            v.push(r.group);
        }
    }
    v
}

fn subtitle_media(p: &Project, clips: &[u64]) -> Vec<u64> {
    let mut v: Vec<u64> = p
        .tracks
        .iter()
        .filter(|t| !t.muted && (t.kind == TrackKind::Video || !clips.is_empty()))
        .flat_map(|t| &t.clips)
        .filter(|c| if clips.is_empty() { !c.muted } else { clips.contains(&c.id) })
        .filter_map(|c| c.media_id())
        .filter(|m| p.media(*m).is_some_and(|m| m.has_audio))
        .collect();
    v.sort();
    v.dedup();
    v
}

pub use crate::takarir::srt;

#[cfg(test)]
mod tests {
    use super::*;
    /// Setiap efek dan transisi harus bisa ditemukan di salah satu kategori, tepat sekali.
    #[test]
    fn semua_kartu_punya_kategori() {
        for k in FxKind::ALL {
            assert_eq!(FX_GROUPS[1..].iter().filter(|g| g.1.contains(k)).count(), 1, "{k:?}");
        }
        for k in TransitionKind::ALL {
            assert_eq!(TR_GROUPS[1..].iter().filter(|g| g.1.contains(k)).count(), 1, "{k:?}");
        }
        assert!(TEXTS.iter().filter(|t| TEXT_GROUPS.contains(&t.group)).count() >= 200);
        for (i, t) in TEXTS.iter().enumerate() {
            assert!(TEXTS[..i].iter().all(|x| x.name != t.name), "{}", t.name);
        }
        for (i, r) in FILTERS.iter().enumerate() {
            assert!(FILTERS[..i].iter().all(|x| x.id != r.id && x.label != r.label), "{}", r.label);
        }
    }
}
