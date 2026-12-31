//! Tata letak HP: pemutar di atas, timeline dengan garis putar di tengah, dan deretan alat di dasar layar.
//! Panelnya sama dengan versi Windows; hanya susunannya yang berbeda.
use super::lang::S;
use super::theme::{bold, card, icon_btn, pal};
use super::{App, Side, Tab, Want};
use crate::commands::{ClipPatch, Command, Edge};
use crate::derive::Kind;
use crate::export::SIZES;
use crate::model::*;
use crate::sistem;
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Rect, RichText, Sense, pos2, vec2};
use egui_phosphor::regular as ic;

/// Lembar yang menutupi timeline.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sheet {
    /// Bahan: isi tab yang dipilih.
    Tools,
    /// Pengaturan klip terpilih, atau kanvas bila tidak ada yang dipilih.
    Clip,
    Ratio,
    /// Susunan layar terbagi.
    Screens,
    /// Cari alat.
    Search,
}

/// Yang dikerjakan satu tombol di deretan bawah.
#[derive(Clone, Copy, PartialEq)]
enum Do {
    Tab(Tab),
    Side(Side, usize),
    Edit,
    Overlay,
    Ratio,
    Canvas,
    Record,
    Marker,
    SplitAll,
    Split,
    Left,
    Right,
    Delete,
    Ripple,
    Copy,
    Freeze,
    Reverse,
    Flip,
    FlipV,
    Turn,
    Scenes,
    Detach,
    Beats,
    Multi,
    Merge,
    Group,
    Ungroup,
    Screens,
}
type Item = (&'static str, &'static str, Do);

/// Deretan utama, urutannya seperti di aplikasi asli.
const ROOT: [Item; 17] = [
    (ic::SCISSORS, "Edit", Do::Edit),
    (ic::MUSIC_NOTE, "Audio", Do::Tab(Tab::Audio)),
    (ic::TEXT_T, "Teks", Do::Tab(Tab::Text)),
    (ic::SHOOTING_STAR, "Efek", Do::Tab(Tab::Effect)),
    (ic::PICTURE_IN_PICTURE, "Overlay", Do::Overlay),
    (ic::CLOSED_CAPTIONING, "Keterangan", Do::Tab(Tab::Subtitle)),
    (ic::SPARKLE, "Asisten AI", Do::Tab(Tab::Agent)),
    (ic::CIRCLE_HALF, "Filter", Do::Tab(Tab::Filter)),
    (ic::SLIDERS_HORIZONTAL, "Penyesuaian", Do::Tab(Tab::Adjust)),
    (ic::ARROWS_LEFT_RIGHT, "Transisi", Do::Tab(Tab::Transition)),
    (ic::STICKER, "Stiker", Do::Tab(Tab::Sticker)),
    (ic::FRAME_CORNERS, "Rasio aspek", Do::Ratio),
    (ic::PAINT_BUCKET, "Latar", Do::Canvas),
    (ic::FILM_STRIP, "Media", Do::Tab(Tab::Media)),
    (ic::MICROPHONE, "Rekam suara", Do::Record),
    (ic::BOOKMARK_SIMPLE, "Penanda", Do::Marker),
    (ic::SPLIT_VERTICAL, "Potong semua", Do::SplitAll),
];

impl App {
    /// Benar bila layarnya terlalu kecil untuk tata letak tiga panel.
    pub(crate) fn small(ctx: &egui::Context) -> bool {
        let r = ctx.content_rect();
        r.width() < 860.0 || r.height() < 520.0
    }

    pub(crate) fn phone(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let all = ui.max_rect();
        ui.painter().rect_filled(all, 0, c.bg);
        touch(ui);
        let typing = ui.ctx().egui_wants_keyboard_input();
        egui::Panel::top("hp-atas").exact_size(50.0).show_separator_line(false).frame(egui::Frame::new().fill(c.bg).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| self.phone_bar(ui));
        // Saat mengetik, papan ketik sudah memakan separuh layar.
        let cramped = typing && all.height() < 560.0;
        if !cramped {
            egui::Panel::bottom("hp-tab").exact_size(if all.height() < 480.0 { 56.0 } else { 70.0 }).show_separator_line(false).frame(egui::Frame::new().fill(c.panel)).show(ui, |ui| self.phone_tools(ui));
        }
        let rest = ui.available_rect_before_wrap();
        if rest.width() > rest.height() * 1.25 && !cramped {
            egui::Panel::left("hp-pemutar").exact_size(rest.width() * 0.48).resizable(false).show_separator_line(false).frame(card(&c, 0)).show(ui, |ui| self.preview_panel(ui));
        } else if !cramped || self.sheet.is_none() {
            let h = match self.sheet {
                None => rest.height() * 0.64,
                Some(Sheet::Ratio) => rest.height() - 176.0,
                Some(Sheet::Screens) => rest.height() - 210.0,
                Some(_) => rest.height() * 0.42,
            };
            egui::Panel::top("hp-pemutar").exact_size(h.max(120.0)).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(c.bg)).show(ui, |ui| self.preview_panel(ui));
        }
        // Tanda pengenal tetap: kolom yang sedang diisi tidak kehilangan fokus saat panel lain disembunyikan.
        let ui = &mut ui.new_child(egui::UiBuilder::new().scope_id(egui::Id::unique("hp-isi")).max_rect(ui.available_rect_before_wrap()));
        egui::CentralPanel::default().frame(if self.sheet.is_some() { card(&c, 6) } else { egui::Frame::new().fill(c.panel) }).show(ui, |ui| match self.sheet {
            None => {
                self.timeline(ui);
                self.assistant(ui);
            }
            Some(s) => {
                self.sheet_head(ui, s);
                let before = self.p.clips().count();
                match s {
                    Sheet::Tools => self.left_panel(ui),
                    Sheet::Clip => self.inspector(ui),
                    Sheet::Ratio => self.ratio_sheet(ui),
                    Sheet::Screens => self.screens_sheet(ui),
                    Sheet::Search => self.search_sheet(ui),
                }
                // Klip baru langsung terlihat di timeline.
                if s == Sheet::Tools && self.p.clips().count() > before {
                    self.sheet = None;
                }
            }
        });
    }

    fn phone_bar(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.horizontal_centered(|ui| {
            if icon_btn(ui, true, ic::X, self.t(S::ProjectList), "") {
                self.close_project();
                return;
            }
            if icon_btn(ui, true, ic::MAGNIFYING_GLASS, self.t(S::SearchTools), "") {
                self.search.clear();
                self.sheet = if self.sheet == Some(Sheet::Search) { None } else { Some(Sheet::Search) };
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(bold(self.t(S::Export)).size(15.0).color(c.on_accent)).fill(c.accent).corner_radius(8).min_size(vec2(70.0, 34.0))).clicked() {
                    self.open_export();
                }
                let now = SIZES.iter().find(|s| s.0 == self.export.short).map_or("1080p", |s| s.1);
                let m = ui.menu_button(bold(format!("{now} {}", ic::CARET_DOWN)), |ui| {
                    ui.set_min_width(250.0);
                    ui.label(RichText::new(self.t(S::Resolution)).color(c.dim).small());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        for (s, l) in SIZES {
                            ui.selectable_value(&mut self.export.short, s, l);
                        }
                    });
                    ui.label(RichText::new(self.t(S::Fps)).color(c.dim).small());
                    ui.horizontal(|ui| {
                        for f in FPS {
                            if ui.selectable_label(self.p.fps == f, f.to_string()).clicked() {
                                self.run(Command::SetCanvas { ratio: None, follow: None, fps: Some(f), background: None, background_blur: None });
                            }
                        }
                    });
                    ui.label(RichText::new(self.t(S::ProjectName)).color(c.dim).small());
                    self.name_edit(ui, Align2::LEFT_CENTER);
                    ui.separator();
                    if ui.button(format!("{} {}", ic::GEAR, self.t(S::SettingsMenu))).clicked() {
                        self.show_settings = true;
                        ui.close();
                    }
                    if ui.button(format!("{} {}", ic::IMAGE, self.t(S::SaveStill))).clicked() {
                        self.save_still();
                        ui.close();
                    }
                });
                m.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, self.t(S::ResolutionAndSettings)));
                self.update_pill(ui);
                self.job_status(ui);
            });
        });
    }

    /// Baris di bawah pemutar: layar penuh, putar, magnet, urungkan, ulangi.
    pub(super) fn phone_controls(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let bar = ui.max_rect();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if icon_btn(ui, true, ic::CORNERS_OUT, self.t(S::FullScreen), "") {
                self.set_full(ui.ctx(), true);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (u, r) = {
                    let e = self.editor.lock().unwrap();
                    (e.undo_label().is_some(), e.redo_label().is_some())
                };
                if icon_btn(ui, r, ic::ARROW_U_UP_RIGHT, self.t(S::Redo), "") {
                    self.redo();
                }
                if icon_btn(ui, u, ic::ARROW_U_UP_LEFT, self.t(S::Undo), "") {
                    self.undo();
                }
                let on = self.settings.pack;
                let (r, resp) = ui.allocate_exact_size(vec2(46.0, 36.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, self.t(S::MainTrackMagnet)));
                ui.painter().text(r.center() - vec2(7.0, 0.0), Align2::CENTER_CENTER, ic::MAGNET_STRAIGHT, FontId::proportional(19.0), if on { c.accent } else { c.text });
                ui.painter().text(r.center() + vec2(12.0, 6.0), Align2::CENTER_CENTER, if on { "ON" } else { "OFF" }, FontId::new(9.0, FontFamily::Name("bold".into())), if on { c.accent } else { c.dim });
                if resp.clicked() {
                    self.toggle_pack();
                }
            });
        });
        let play = self.player.playing();
        let b = egui::Button::new(RichText::new(if play { ic::PAUSE } else { ic::PLAY }).size(23.0)).fill(Color32::TRANSPARENT);
        let r = ui.place(Rect::from_center_size(bar.center(), vec2(56.0, 38.0)), b);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if play { self.t(S::PausePhone) } else { self.t(S::PlayPhone) }));
        if r.clicked() {
            self.toggle_play();
        }
    }
    /// Tombol bulat Asisten AI di atas timeline.
    fn assistant(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let all = ui.max_rect();
        if all.height() < 150.0 || !self.selection.is_empty() {
            return;
        }
        let r = Rect::from_center_size(all.left_bottom() + vec2(32.0, -32.0), vec2(44.0, 44.0));
        let resp = ui.interact(r, egui::Id::unique("asisten"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, self.t(S::OpenAgentAi)));
        ui.painter().circle(r.center(), 21.0, c.raised, egui::Stroke::new(1.0, c.line));
        ui.painter().text(r.center(), Align2::CENTER_CENTER, ic::SPARKLE, FontId::proportional(22.0), c.accent);
        if resp.clicked() {
            (self.tab, self.sheet) = (Tab::Agent, Some(Sheet::Tools));
        }
    }

    // ---------- Deretan alat ----------

    /// Alat untuk klip yang sedang dipilih.
    fn clip_tools(&self) -> Vec<Item> {
        let p = &self.p;
        let Some((t, cl)) = self.selection.first().and_then(|id| p.find(*id)) else { return vec![] };
        let media = cl.media_id().and_then(|m| p.media(m));
        let kind = media.map(|m| m.kind);
        let sound = media.is_some_and(|m| m.has_audio);
        let group = matches!(cl.content, Content::Group(_));
        let mut v: Vec<Item> = vec![];
        if self.multi || self.selection.len() > 1 {
            v.extend([(ic::CHECKS, "Pilih banyak", Do::Multi), (ic::ARROWS_MERGE, "Gabung klip", Do::Merge), (ic::STACK, "Klip gabungan", Do::Group), (ic::SQUARES_FOUR, "Layar terbagi", Do::Screens), (ic::TRASH, "Hapus", Do::Delete), (ic::ARROWS_IN_LINE_HORIZONTAL, "Hapus dan rapatkan", Do::Ripple)]);
            return v;
        }
        if cl.text().is_some() {
            v.push((ic::PENCIL_SIMPLE, "Atur klip", Do::Side(Side::Picture, 0)));
        }
        v.push((ic::SCISSORS, "Potong", Do::Split));
        if kind.is_some_and(|k| k != MediaKind::Image) || group {
            v.push((ic::GAUGE, "Kecepatan", Do::Side(Side::Speed, 0)));
        }
        if sound || group {
            v.push((ic::SPEAKER_HIGH, "Volume", Do::Side(Side::Audio, 0)));
        }
        let seen = t.kind != TrackKind::Audio;
        if seen && cl.content != Content::Adjust {
            v.push((ic::PLAY_CIRCLE, "Animasi", Do::Side(Side::Anim, 0)));
        }
        if seen {
            v.push((ic::SHOOTING_STAR, "Efek", Do::Tab(Tab::Effect)));
        }
        v.push((ic::TRASH, "Hapus", Do::Delete));
        let visual = seen && media.is_some();
        if visual {
            v.extend([(ic::USER_FOCUS, "Potong latar", Do::Side(Side::Picture, 1)), (ic::SMILEY, "Retouch", Do::Side(Side::Picture, 3)), (ic::PERSON, "Tubuh", Do::Side(Side::Picture, 4))]);
        }
        if t.kind == TrackKind::Video {
            v.extend([(ic::CIRCLE_HALF, "Filter", Do::Tab(Tab::Filter)), (ic::SLIDERS_HORIZONTAL, "Warna", Do::Side(Side::Color, 0)), (ic::ARROWS_LEFT_RIGHT, "Transisi", Do::Tab(Tab::Transition))]);
        }
        if visual || group {
            v.extend([(ic::CROP, "Posisi dan crop", Do::Side(Side::Picture, 0)), (ic::CIRCLE_DASHED, "Masker", Do::Side(Side::Picture, 2))]);
        }
        v.push((ic::COPY, "Gandakan", Do::Copy));
        if visual {
            v.extend([(ic::FLIP_HORIZONTAL, "Cerminkan", Do::Flip), (ic::FLIP_VERTICAL, "Balik tegak", Do::FlipV), (ic::ARROW_CLOCKWISE, "Putar", Do::Turn)]);
        }
        if visual && kind == Some(MediaKind::Video) {
            v.extend([(ic::SNOWFLAKE, "Gambar diam", Do::Freeze), (ic::FILM_SLATE, "Per adegan", Do::Scenes)]);
        }
        if kind.is_some_and(|k| k != MediaKind::Image) {
            v.push((ic::REWIND, "Putar mundur", Do::Reverse));
        }
        if sound {
            v.push((ic::MICROPHONE_STAGE, "Pengubah suara", Do::Side(Side::Audio, 1)));
            if seen { v.push((ic::WAVEFORM, "Pisahkan audio", Do::Detach)) } else { v.push((ic::METRONOME, "Ketukan", Do::Beats)) }
        }
        v.extend([(ic::ARROW_LINE_RIGHT, "Buang kiri", Do::Left), (ic::ARROW_LINE_LEFT, "Buang kanan", Do::Right), (ic::ARROWS_IN_LINE_HORIZONTAL, "Hapus dan rapatkan", Do::Ripple), (ic::CHECKS, "Pilih banyak", Do::Multi)]);
        if group {
            v.push((ic::ARROWS_OUT, "Urai gabungan", Do::Ungroup));
        }
        if cl.text().is_none() {
            v.push((ic::FADERS, "Atur klip", if seen && cl.content != Content::Adjust { Do::Side(Side::Picture, 0) } else if seen { Do::Side(Side::Color, 0) } else { Do::Side(Side::Audio, 0) }));
        }
        v
    }

    /// Deretan alat di dasar layar: alat utama, atau alat klip selama ada klip yang dipilih.
    fn phone_tools(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.painter().hline(ui.max_rect().x_range(), ui.max_rect().top(), egui::Stroke::new(1.0, c.line));
        let own = !self.selection.is_empty() && !matches!(self.sheet, Some(Sheet::Tools | Sheet::Ratio | Sheet::Search));
        let items = if own { self.clip_tools() } else { ROOT.to_vec() };
        let own = own && !items.is_empty();
        let h = ui.max_rect().height();
        let mut hit = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if own {
                let (r, resp) = ui.allocate_exact_size(vec2(38.0, h), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, self.t(S::MainToolsBack)));
                ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(26.0, 44.0)), 8, c.raised);
                ui.painter().text(r.center(), Align2::CENTER_CENTER, ic::CARET_LEFT, FontId::proportional(18.0), c.text);
                if resp.clicked() {
                    self.selection.clear();
                    (self.multi, self.sheet, self.pick) = (false, None, super::Pick::None);
                }
            }
            egui::ScrollArea::horizontal().id_salt(("hp-alat", own)).auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (icon, label, act) in items {
                        let f = FontId::new(11.0, FontFamily::Name("bold".into()));
                        let w = ui.painter().layout_no_wrap(label.into(), f.clone(), c.text).size().x;
                        let (r, resp) = ui.allocate_exact_size(vec2((w + 16.0).max(62.0), h), Sense::click());
                        let on = match act {
                            Do::Tab(t) => self.sheet == Some(Sheet::Tools) && self.tab == t,
                            Do::Side(s, n) => self.sheet == Some(Sheet::Clip) && self.side == s && self.page.get(&s).copied().unwrap_or(0) == n && label != self.t(S::AdjustClip),
                            Do::Ratio => self.sheet == Some(Sheet::Ratio),
                            Do::Screens => self.sheet == Some(Sheet::Screens),
                            Do::Canvas => self.sheet == Some(Sheet::Clip) && self.selection.is_empty(),
                            Do::Multi => self.multi,
                            Do::Record => self.recorder.is_some(),
                            _ => false,
                        };
                        let name = match act {
                            Do::Tab(t) => format!("Tab {}", super::panels::TABS.iter().find(|x| x.0 == t).map_or("", |x| x.2)),
                            _ => label.to_string(),
                        };
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name.clone()));
                        let col = if on { c.accent } else { c.text };
                        if resp.is_pointer_button_down_on() || resp.has_focus() {
                            ui.painter().rect_filled(r.shrink2(vec2(3.0, 5.0)), 8, c.raised);
                        }
                        ui.painter().text(r.center() - vec2(0.0, 11.0), Align2::CENTER_CENTER, icon, FontId::proportional(24.0), col);
                        ui.painter().text(r.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, label, f, col);
                        if act == Do::Tab(Tab::Agent) {
                            // Tanda "AI" kecil di sudut ikon.
                            let b = Rect::from_center_size(r.center() + vec2(17.0, -22.0), vec2(20.0, 12.0));
                            ui.painter().rect_filled(b, 4, c.accent);
                            ui.painter().text(b.center(), Align2::CENTER_CENTER, "AI", FontId::new(9.0, FontFamily::Name("bold".into())), c.on_accent);
                        }
                        if resp.clicked() {
                            hit = Some((act, on));
                        }
                    }
                });
            });
        });
        if let Some((a, on)) = hit {
            self.act(a, on);
        }
    }
    fn act(&mut self, a: Do, on: bool) {
        let id = self.selection.first().copied().unwrap_or(0);
        let set = |set: ClipPatch| Command::SetClip { clip: id, set };
        let flip = self.p.clip(id).map(|c| c.transform);
        match a {
            _ if on && !matches!(a, Do::Multi | Do::Record) => self.sheet = None,
            Do::Tab(t) => {
                if self.tab != t {
                    self.search.clear();
                }
                (self.tab, self.sheet) = (t, Some(Sheet::Tools));
            }
            Do::Side(s, n) => {
                self.side = s;
                self.page.insert(s, n);
                self.sheet = Some(Sheet::Clip);
            }
            Do::Edit => {
                let at = self.playhead;
                let main = self.p.tracks.iter().find(|t| t.kind == TrackKind::Video);
                let hit = main.and_then(|t| t.clips.iter().find(|c| at >= c.start && at < c.end()).or(t.clips.iter().max_by_key(|c| c.start))).map(|c| c.id);
                match hit {
                    Some(id) => {
                        self.selection = vec![id];
                        self.sheet = None;
                    }
                    None => self.fail(self.t(S::NoClipsYet)),
                }
            }
            Do::Overlay => self.ask(Want::Place(true)),
            Do::Ratio => self.sheet = Some(Sheet::Ratio),
            Do::Screens => self.sheet = Some(Sheet::Screens),
            Do::Canvas => {
                self.selection.clear();
                self.sheet = Some(Sheet::Clip);
            }
            Do::Record => {
                (self.tab, self.sheet) = (Tab::Audio, Some(Sheet::Tools));
                self.sub.insert(Tab::Audio, super::panels::AUDIO_RECORD);
            }
            Do::Marker => self.toggle_marker(),
            Do::SplitAll => self.split_all(),
            Do::Split => self.split(),
            Do::Left => self.trim_to_playhead(Edge::Start),
            Do::Right => self.trim_to_playhead(Edge::End),
            Do::Delete | Do::Ripple => {
                self.delete(a == Do::Ripple);
                (self.multi, self.sheet) = (false, None);
            }
            Do::Copy => {
                self.run(Command::DuplicateClip { clip: id });
            }
            Do::Freeze => self.freeze(id),
            Do::Reverse => self.derive(id, Kind::Reverse),
            Do::Flip => {
                self.run(set(ClipPatch { flip_h: flip.map(|t| !t.flip_h), ..Default::default() }));
            }
            Do::FlipV => {
                self.run(set(ClipPatch { flip_v: flip.map(|t| !t.flip_v), ..Default::default() }));
            }
            Do::Turn => self.turn(id),
            Do::Scenes => self.split_scenes(id),
            Do::Detach => {
                self.run(Command::DetachAudio { clip: id });
            }
            Do::Beats => self.find_beats(id),
            Do::Multi => {
                self.multi = !self.multi;
                if self.multi {
                    self.say(self.t(S::TapAnotherClip));
                } else {
                    self.selection.truncate(1);
                }
            }
            Do::Merge => self.merge(),
            Do::Group => self.group(),
            Do::Ungroup => self.ungroup(),
        }
    }

    // ---------- Lembar kecil ----------

    fn ratio_sheet(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::horizontal().id_salt("rasio-hp").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                self.ratio_list(ui, false);
            });
        });
        self.ratio_custom(ui);
    }
    fn screens_sheet(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label(RichText::new(self.t(S::SelectedClipsTogether)).color(c.dim).small());
        ui.horizontal_wrapped(|ui| {
            for l in Layout::ALL {
                if layout_tile(ui, *l) {
                    self.split_screen(*l);
                    self.sheet = None;
                }
            }
        });
    }
    fn search_sheet(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let hint = self.t(S::ToolNameHint);
        let r = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(hint).desired_width(ui.available_width() - 6.0));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, self.t(S::ToolName)));
        let q = self.search.trim().to_lowercase();
        let mut v: Vec<Item> = self.clip_tools();
        v.extend(ROOT);
        let mut hit = None;
        egui::ScrollArea::vertical().id_salt("cari-alat").auto_shrink(false).show(ui, |ui| {
            super::theme::reveal(ui);
            for (i, (icon, label, act)) in v.iter().enumerate() {
                if !label.to_lowercase().contains(&q) || v[..i].iter().any(|x| x.1 == *label) {
                    continue;
                }
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, self.tf1(S::ToolWithName, label)));
                ui.painter().text(r.left_center() + vec2(18.0, 0.0), Align2::CENTER_CENTER, icon, FontId::proportional(20.0), c.text);
                ui.painter().text(r.left_center() + vec2(42.0, 0.0), Align2::LEFT_CENTER, *label, FontId::proportional(14.0), c.text);
                if resp.clicked() {
                    hit = Some(*act);
                }
            }
            if ui.button(self.t(S::SearchWordsInSpeech)).clicked() {
                (self.tab, self.sheet) = (Tab::Subtitle, Some(Sheet::Tools));
                self.sub.insert(Tab::Subtitle, super::panels::FIND);
            }
        });
        if let Some(a) = hit {
            self.sheet = None;
            self.act(a, false);
        }
    }

    fn sheet_head(&mut self, ui: &mut egui::Ui, s: Sheet) {
        ui.horizontal(|ui| {
            let t = match s {
                Sheet::Tools => super::panels::TABS.iter().find(|t| t.0 == self.tab).map_or("", |t| t.2),
                Sheet::Clip if self.selection.is_empty() => self.t(S::CanvasAndBackground),
                Sheet::Clip => self.t(S::AdjustClip),
                Sheet::Ratio => self.t(S::AspectRatio),
                Sheet::Screens => self.t(S::SplitTrackMenu),
                Sheet::Search => self.t(S::SearchTools),
            };
            ui.add_space(4.0);
            ui.label(bold(t).size(15.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_btn(ui, true, ic::CHECK, "Kembali ke timeline", "") {
                    self.sheet = None;
                    self.pick = super::Pick::None;
                }
            });
        });
    }

    /// Tombol kembali HP: tutup yang paling atas dulu.
    pub(crate) fn back(&mut self, ctx: &egui::Context) {
        if self.show_licenses {
            self.show_licenses = false;
        } else if self.show_settings {
            self.show_settings = false;
        } else if self.konversi.open {
            self.konversi.open = false;
        } else if self.awan.close() {
        } else if self.updates.open {
            self.updates.open = false;
        } else if self.export.open {
            self.export.open = false;
        } else if self.ask_translate {
            self.ask_translate = false;
        } else if self.confirm_delete.is_some() {
            self.confirm_delete = None;
        } else if self.full {
            self.set_full(ctx, false);
        } else if self.pick != super::Pick::None {
            self.pick = super::Pick::None;
        } else if self.sheet.is_some() {
            self.sheet = None;
        } else if !self.selection.is_empty() {
            self.selection.clear();
            self.multi = false;
        } else if self.in_project {
            self.close_project();
        } else if self.home_back() {
        } else {
            #[cfg(target_os = "android")]
            sistem::leave();
        }
    }

    /// Kabar dari sistem: file terpilih, izin mikrofon.
    pub(crate) fn system_news(&mut self) {
        for n in sistem::news() {
            match n {
                sistem::News::Picked(v) => self.picked(v),
                sistem::News::Microphone(true) => self.toggle_record(),
                sistem::News::Microphone(false) => self.fail(sistem::IZIN_MIK),
                sistem::News::Failed(e) => self.fail(e),
            }
        }
    }
    /// Tab media dibuka lebih dulu di proyek yang masih kosong.
    pub(crate) fn first_sheet(&mut self) {
        self.sheet = self.p.media.is_empty().then_some(Sheet::Tools);
        self.tab = Tab::Media;
    }
}

/// Gambar kecil susunan layar terbagi.
pub(super) fn layout_tile(ui: &mut egui::Ui, l: Layout) -> bool {
    let c = pal(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(66.0, 58.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Layar {}", l.label())));
    let hot = resp.hovered() || resp.has_focus();
    let b = Rect::from_min_size(r.min + vec2(9.0, 4.0), vec2(48.0, 32.0));
    for [x, y, w, h] in l.cells() {
        let q = Rect::from_min_size(pos2(b.left() + x * b.width(), b.top() + y * b.height()), vec2(w * b.width(), h * b.height()));
        ui.painter().rect(q.shrink(1.0), 2, if hot { c.accent.gamma_multiply(0.5) } else { c.raised }, egui::Stroke::new(1.0, if hot { c.accent } else { c.dim }), egui::StrokeKind::Inside);
    }
    ui.painter().text(pos2(r.center().x, r.bottom() - 9.0), Align2::CENTER_CENTER, l.label(), FontId::proportional(10.5), if hot { c.text } else { c.dim });
    resp.clicked()
}

/// Ukuran yang nyaman untuk jari.
pub(crate) fn touch(ui: &mut egui::Ui) {
    let s = ui.spacing_mut();
    s.interact_size.y = 34.0;
    s.button_padding = vec2(11.0, 7.0);
    s.icon_width = 20.0;
    s.scroll = egui::style::ScrollStyle { bar_width: 4.0, ..egui::style::ScrollStyle::floating() };
}
