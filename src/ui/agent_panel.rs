//! Panel Agent AI: perintah langsung, ide, izin, perkiraan biaya, rencana, persetujuan, dan hasil.
use super::theme::{bold, modal, pal, segments, wide};
use super::{App, Msg};
use crate::agent::{Consent, Keadaan, Laju, Phase, Plan, Task, Ucapan, estimate, estimate_perintah, frames};
use crate::llm::{Client, Provider, cli_logged_in, cli_path, load_prices};
use crate::model::*;
use crate::store::Settings;
use crate::{llm, secrets};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ic;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

pub struct AgentUi {
    pub idea: String,
    pub consent: Consent,
    pub models: Vec<String>,
    pub logged_in: Option<bool>,
    key: String,
    has_key: bool,
    checked: Option<Provider>,
    /// Menunggu jawaban di dialog izin; benar = untuk perintah langsung.
    ask: Option<(Vec<String>, bool)>,
    plan: Option<Plan>,
    task: Option<Arc<Task>>,
    edit_connection: bool,
    /// Perintah langsung atau video utuh; kosong = menurut isi timeline.
    langsung: Option<bool>,
    /// Pekerjaan terakhir adalah perintah langsung.
    tadi_langsung: bool,
    pesan: String,
    /// Izin perintah langsung yang sudah disetujui: data yang dikirim, penerima, dan proyeknya.
    setuju: Option<(Consent, String, String)>,
    pub(crate) masalah: Option<(u64, Vec<crate::periksa::Masalah>)>,
    pub(crate) galat_ekspor: Option<String>,
    pub(crate) kursor: super::kursor::Kursor,
    /// Buka lagi lembar agent di HP setelah pekerjaannya selesai.
    pub(crate) buka_lagi: bool,
}
impl AgentUi {
    /// Lupakan yang hanya berlaku untuk proyek sebelumnya.
    pub(crate) fn proyek_baru(&mut self) {
        (self.langsung, self.tadi_langsung, self.setuju, self.masalah, self.galat_ekspor) = (None, false, None, None, None);
        (self.ask, self.plan, self.task, self.buka_lagi) = (None, None, None, false);
        self.pesan.clear();
        self.kursor = Default::default();
    }
    pub fn new(_: &Settings) -> AgentUi {
        AgentUi { langsung: None, tadi_langsung: false, pesan: String::new(), setuju: None, masalah: None, galat_ekspor: None, kursor: Default::default(), buka_lagi: false, idea: String::new(), consent: Consent::default(), models: vec![], logged_in: None, key: String::new(), has_key: false, checked: None, ask: None, plan: None, task: None, edit_connection: false }
    }
}

/// Nama tombol untuk pembaca layar.
trait Bernama {
    fn bernama(self, n: &str) -> Self;
}
impl Bernama for egui::Response {
    fn bernama(self, n: &str) -> Self {
        self.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, n));
        self
    }
}

impl App {
    pub(crate) fn client(&self) -> Client {
        let p = Provider::from_id(&self.settings.provider);
        Client { provider: p, model: self.settings.models.get(p.id()).cloned().unwrap_or_else(|| p.default_model().into()), local_url: self.settings.local_url.clone() }
    }
    fn refresh_provider(&mut self, p: Provider) {
        self.agent_ui.checked = Some(p);
        self.agent_ui.models.clear();
        self.agent_ui.key.clear();
        self.agent_ui.logged_in = None;
        self.agent_ui.has_key = self.client().key().is_some();
        let (tx, lib) = (self.tx.clone(), self.lib.clone());
        std::thread::spawn(move || {
            if p.is_cli() {
                if cli_path(p).is_some() {
                    let _ = tx.send(Msg::Login(cli_logged_in(p).unwrap_or(false)));
                }
            } else if p != Provider::Local && load_prices().is_ok() {
                let _ = tx.send(Msg::Prices);
            }
            lib.ping();
        });
    }
    /// Periksa sambungan sekali untuk penyedia yang sedang dipilih.
    pub(crate) fn check_provider(&mut self) {
        let p = self.client().provider;
        if self.agent_ui.checked != Some(p) {
            self.refresh_provider(p);
        }
    }
    pub(crate) fn ready(&self, cl: &Client) -> bool {
        match cl.provider {
            Provider::ClaudeCli | Provider::CodexCli => cli_path(cl.provider).is_some() && self.agent_ui.logged_in != Some(false),
            Provider::Local => !cl.model.is_empty(),
            _ => self.agent_ui.has_key && !cl.model.is_empty(),
        }
    }

    fn connection(&mut self, ui: &mut egui::Ui, cl: &Client) {
        let c = pal(ui.ctx());
        let p = cl.provider;
        egui::ComboBox::from_id_salt("penyedia").width(ui.available_width() - 10.0).selected_text(p.label()).show_ui(ui, |ui| {
            // Program langganan (Claude Code, Codex) hanya ada di komputer.
            for x in Provider::ALL.into_iter().filter(|x| !crate::sistem::PONSEL || !x.is_cli()) {
                if ui.selectable_label(p == x, x.label()).clicked() {
                    self.settings.provider = x.id().into();
                    self.save_settings();
                }
            }
        });
        if p.is_cli() {
            let name = if p == Provider::ClaudeCli { "Claude Code" } else { "Codex" };
            let (t, col) = match (cli_path(p).is_some(), self.agent_ui.logged_in) {
                (false, _) => (format!("{name} belum terpasang di komputer ini."), c.danger),
                (_, None) => (format!("Memeriksa {name}…"), c.dim),
                (_, Some(true)) => (format!("{} {name} siap dan sudah login.", ic::CHECK), c.ok),
                (_, Some(false)) => (format!("{name} belum login. Buka {name}, login, lalu pilih lagi di sini."), c.danger),
            };
            ui.label(RichText::new(t).color(col));
            ui.label(RichText::new("CanCut menjalankan program resminya. Data login tidak dibaca atau disalin.").color(c.dim).small());
            return;
        }
        if p == Provider::Local {
            ui.label("Alamat server");
            let r = ui.add(egui::TextEdit::singleline(&mut self.settings.local_url).desired_width(f32::INFINITY));
            if r.lost_focus() {
                self.save_settings();
                // Kunci yang tersimpan hanya berlaku untuk server yang sama.
                self.agent_ui.has_key = self.client().key().is_some();
            }
            ui.label(RichText::new("Ollama, LM Studio, atau server lain yang kompatibel dengan OpenAI.").color(c.dim).small());
        }
        if self.agent_ui.has_key {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} API key tersimpan", ic::CHECK)).color(c.ok));
                if ui.button("Hapus").clicked() {
                    match secrets::delete(p.id()) {
                        Ok(()) => self.agent_ui.has_key = false,
                        Err(e) => self.fail(format!("{e:#}")),
                    }
                }
            });
        } else {
            ui.label(if p == Provider::Local { "API key (boleh kosong)" } else { "API key" });
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.agent_ui.key).password(true).desired_width(ui.available_width() - 90.0));
                if ui.add_enabled(!self.agent_ui.key.trim().is_empty(), egui::Button::new("Simpan")).clicked() {
                    match self.client().save_key(&self.agent_ui.key) {
                        Ok(()) => {
                            self.agent_ui.has_key = true;
                            self.agent_ui.key.clear();
                        }
                        Err(e) => self.fail(format!("{e:#}")),
                    }
                }
            });
            ui.label(RichText::new(if crate::sistem::PONSEL { "Disimpan terenkripsi oleh Android, bukan di file proyek." } else { "Disimpan di Windows Credential Manager, bukan di file proyek." }).color(c.dim).small());
        }
        ui.label("Model");
        let mut m = cl.model.clone();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut m).desired_width(ui.available_width() - 110.0));
            if ui.button("Muat daftar").clicked() {
                let (cl, tx, lib) = (cl.clone(), self.tx.clone(), self.lib.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(Msg::Models(cl.models().map_err(|e| format!("{e:#}"))));
                    lib.ping();
                });
            }
        });
        if !self.agent_ui.models.is_empty() {
            egui::ComboBox::from_id_salt("daftar-model").width(ui.available_width() - 10.0).selected_text("Pilih dari daftar").show_ui(ui, |ui| {
                for x in &self.agent_ui.models {
                    ui.selectable_value(&mut m, x.clone(), x);
                }
            });
        }
        if m != cl.model {
            self.settings.models.insert(p.id().into(), m);
            self.save_settings();
        }
    }

    pub(crate) fn agent_tab(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let cl = self.client();
        self.check_provider();
        let mut phase = self.agent.phase();
        let sibuk = self.agent.busy() || matches!(phase, Phase::Review(_));
        let mut langsung = if sibuk { self.agent_ui.tadi_langsung } else { self.agent_ui.langsung.unwrap_or(self.p.clips().next().is_some()) };
        if !sibuk {
            if segments(ui, &[(true, "Perintah langsung"), (false, "Video utuh")], &mut langsung) {
                self.agent_ui.langsung = Some(langsung);
            }
            ui.add_space(2.0);
        }
        if langsung {
            self.perintah_tab(ui, &cl, &phase);
            self.consent_dialog(ui.ctx());
            return;
        }
        if self.agent_ui.tadi_langsung && !sibuk {
            // Hasil perintah langsung ditampilkan di bagiannya sendiri.
            phase = Phase::Idle;
        }
        if matches!(phase, Phase::Review(_)) {
            // Selalu terlihat, sepanjang apa pun naskahnya.
            egui::Panel::bottom("setuju").frame(egui::Frame::new().inner_margin(egui::Margin { top: 8, ..Default::default() })).show(ui, |ui| self.decide(ui, &cl));
        } else if matches!(phase, Phase::Idle | Phase::Failed(_)) {
            egui::Panel::bottom("mulai-video").show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { top: 6, ..Default::default() })).show(ui, |ui| {
                let go = self.ready(&cl) && !self.p.media.is_empty() && !self.agent_ui.idea.trim().is_empty();
                if wide(ui, go, "Buat naskah dan rencana") {
                    self.minta_izin(false);
                }
            });
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 6.0);
            self.sambungan(ui, &cl);
            self.mcp_bagian(ui);
            match &phase {
                Phase::Idle | Phase::Failed(_) => {
                    if let Phase::Failed(e) = &phase {
                        ui.label(RichText::new(format!("{} {e}", ic::WARNING)).color(c.danger));
                        self.undo_button(ui);
                    }
                    self.idea(ui, &cl);
                }
                Phase::Planning => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Agent sedang membuat naskah dan rencana…");
                    });
                    self.log(ui);
                    self.stop(ui);
                }
                Phase::Review(p) => {
                    if self.agent_ui.plan.is_none() {
                        self.agent_ui.plan = Some(p.clone());
                    }
                    self.review(ui);
                }
                Phase::Working => {
                    self.langkah_agent(ui);
                    self.log(ui);
                }
                Phase::Done(s) => {
                    ui.label(bold(format!("{} Selesai", ic::CHECK_CIRCLE)).color(c.ok).size(16.0));
                    ui.label(s);
                    let u = self.agent.state.lock().unwrap().usage;
                    ui.label(RichText::new(format!("Pemakaian: {}", if u == llm::Usage::default() { "tidak dilaporkan oleh program ini".into() } else { cl.cost_text(u) })).color(c.dim).small());
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(bold("Ekspor").color(c.on_accent)).fill(c.accent)).clicked() {
                            self.open_export();
                        }
                        self.undo_button(ui);
                    });
                    if ui.button("Ide baru").clicked() {
                        self.agent.reset();
                    }
                    self.log(ui);
                }
            }
        });
        self.consent_dialog(ui.ctx());
    }
    /// Penyedia AI yang dipakai, atau cara menghubungkannya. Benar bila sudah siap dipakai.
    fn sambungan(&mut self, ui: &mut egui::Ui, cl: &Client) -> bool {
        let c = pal(ui.ctx());
        let ok = self.ready(cl);
        if ok && !self.agent_ui.edit_connection {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} {}", ic::PLUGS_CONNECTED, cl.provider.label())).color(c.dim));
                if !self.agent.busy() && ui.button("Ubah").clicked() {
                    self.agent_ui.edit_connection = true;
                }
            });
        } else {
            ui.label(bold("Hubungkan AI"));
            self.connection(ui, cl);
            if ok && ui.button("Selesai").clicked() {
                self.agent_ui.edit_connection = false;
            }
            ui.separator();
        }
        ok
    }

    // ---------- Perintah langsung ----------

    fn perintah_tab(&mut self, ui: &mut egui::Ui, cl: &Client, phase: &Phase) {
        let c = pal(ui.ctx());
        let sibuk = self.agent.busy();
        egui::Panel::bottom("perintah-agent").show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { top: 6, ..Default::default() })).show(ui, |ui| {
            if sibuk {
                self.langkah_agent(ui);
                return;
            }
            let r = ui.add(egui::TextEdit::multiline(&mut self.agent_ui.pesan).desired_rows(2).desired_width(f32::INFINITY).return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter)).hint_text("Contoh: perkecil teks kedua"));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Perintah untuk agent"));
            let enter = !crate::sistem::PONSEL && r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.is_none());
            let boleh = self.ready(cl) && !self.agent_ui.pesan.trim().is_empty();
            ui.horizontal(|ui| {
                if ui.button(format!("{} Periksa proyek", ic::STETHOSCOPE)).on_hover_text("Cari media hilang, suara mati, klip tertutup, celah, dan teks keluar layar. Dihitung CanCut sendiri, tanpa AI.").bernama("Periksa proyek").clicked() {
                    self.periksa_proyek();
                }
                if wide(ui, boleh, "Kerjakan") || enter && boleh {
                    self.minta_izin(true);
                }
            });
        });
        egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            super::theme::reveal(ui);
            ui.set_max_width(ui.available_width() - 6.0);
            let ok = self.sambungan(ui, cl);
            ui.collapsing(bold("Data yang boleh dikirim").size(13.0), |ui| {
                self.izin(ui, cl, "perintah, percakapan ini");
                let u = estimate_perintah(&self.p, &self.lib, &self.agent_ui.pesan, self.agent_ui.consent);
                ui.label(RichText::new(format!("Perkiraan sekali perintah: {}", cl.cost_text(u))).color(c.dim).small());
            });
            self.mcp_bagian(ui);
            ui.horizontal(|ui| {
                ui.label("Kecepatan");
                let mut l = Laju::from_id(&self.settings.agent_laju);
                let v = Laju::ALL.map(|l| (l, l.label()));
                if segments(ui, &v, &mut l) {
                    self.settings.agent_laju = l.id().into();
                    self.agent.atur_laju(l);
                    self.save_settings();
                }
            });
            ui.separator();
            let obrolan: Vec<Ucapan> = self.agent.state.lock().unwrap().obrolan.clone();
            if obrolan.is_empty() && self.agent_ui.masalah.is_none() {
                ui.label(RichText::new("Tulis satu permintaan, lalu lihat agent mengerjakannya di timeline. Hasilnya bisa dilanjutkan atau diurungkan.").color(c.dim));
                for x in ["Perkecil teks kedua", "Hapus jeda di detik 10", "Kenapa videonya tidak ada suara?"] {
                    if ui.button(x).clicked() {
                        self.agent_ui.pesan = x.into();
                    }
                }
            }
            let akhir = obrolan.len();
            for (i, u) in obrolan.iter().enumerate() {
                let (fill, tepi) = if u.pengguna { (c.raised, 28) } else { (c.panel, 0) };
                // Langkah permintaan terakhir berada di antara permintaan dan jawabannya.
                if !u.pengguna && i + 1 == akhir {
                    self.log(ui);
                }
                egui::Frame::new().fill(fill).corner_radius(8).inner_margin(egui::Margin::symmetric(10, 6)).outer_margin(egui::Margin { left: tepi, ..Default::default() }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let gagal = i + 1 == akhir && matches!(phase, Phase::Failed(_));
                    ui.add(egui::Label::new(RichText::new(&u.teks).color(if gagal { c.danger } else { c.text })).wrap());
                });
            }
            if sibuk {
                self.log(ui);
            } else if akhir > 0 {
                let u = self.agent.state.lock().unwrap().usage;
                if u != llm::Usage::default() {
                    ui.label(RichText::new(format!("Pemakaian: {}", cl.cost_text(u))).color(c.dim).small());
                }
                if self.agent.bisa_urung() {
                    let campur = self.agent.campur();
                    if ui.button(format!("{} Urungkan permintaan terakhir", ic::ARROW_U_UP_LEFT)).clicked() {
                        self.agent.undo_all();
                        self.agent.state.lock().unwrap().obrolan.push(Ucapan { pengguna: true, teks: "(Permintaan tadi diurungkan)".into() });
                    }
                    if campur {
                        ui.label(RichText::new("Perubahan Anda sesudahnya ikut diurungkan. Pakai tombol urungkan biasa untuk mundur satu langkah saja.").color(c.dim).small());
                    }
                }
            }
            if !sibuk {
                self.daftar_masalah(ui, ok);
            }
        });
    }
    /// Keadaan layar yang perlu diketahui agent dan pemeriksa proyek.
    pub(super) fn keadaan(&self) -> Keadaan {
        Keadaan { dipilih: self.selection.clone(), garis_putar: self.playhead, galat_ekspor: self.agent_ui.galat_ekspor.clone(), efek_mati: self.preview.as_ref().and_then(|p| p.dimatikan()) }
    }
    fn periksa_proyek(&mut self) {
        let (a, k, tx, at) = (self.agent.clone(), self.keadaan(), self.tx.clone(), self.opened);
        let rev = self.editor.lock().unwrap().revision;
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Masalah(at, rev, a.periksa(&k)));
            a.lib.ping();
        });
    }
    fn daftar_masalah(&mut self, ui: &mut egui::Ui, ok: bool) {
        let c = pal(ui.ctx());
        let Some((rev, v)) = self.agent_ui.masalah.clone() else { return };
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (i, col, t) = if v.is_empty() { (ic::CHECK_CIRCLE, c.ok, "Tidak ada masalah yang ditemukan".into()) } else { (ic::WARNING, c.danger, format!("{} hal perlu dilihat", v.len())) };
            ui.label(RichText::new(i).color(col));
            ui.label(bold(t));
            if ui.button("Tutup").clicked() {
                self.agent_ui.masalah = None;
            }
        });
        if rev != self.editor.lock().unwrap().revision {
            ui.label(RichText::new("Timeline sudah berubah sejak diperiksa. Tekan Periksa proyek lagi.").color(c.dim).small());
        }
        for (i, m) in v.iter().enumerate().take(40) {
            ui.horizontal_top(|ui| {
                ui.label(format!("{}.", i + 1));
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(&m.pesan).wrap());
                    ui.add(egui::Label::new(RichText::new(&m.saran).color(c.dim).small()).wrap());
                    if (m.klip.is_some() || m.di.is_some()) && ui.button("Lihat").bernama(&format!("Lihat masalah {}", i + 1)).clicked() {
                        if let Some(t) = m.di {
                            self.seek(t);
                        }
                        self.selection = m.klip.filter(|k| self.p.clip(*k).is_some()).into_iter().collect();
                        if self.small {
                            self.sheet = None;
                        }
                    }
                });
            });
        }
        if v.iter().any(|m| m.bisa) && wide(ui, ok, "Minta agent memperbaiki") {
            self.agent_ui.pesan = "Perbaiki masalah yang ditemukan di proyek ini, lalu jelaskan sebabnya.".into();
            self.minta_izin(true);
        }
    }

    fn undo_button(&mut self, ui: &mut egui::Ui) {
        if self.agent.bisa_urung() && ui.button(format!("{} Urungkan semua hasil agent", ic::ARROW_U_UP_LEFT)).clicked() {
            self.agent.undo_all();
            self.agent.reset();
        }
    }
    fn stop(&mut self, ui: &mut egui::Ui) {
        if ui.button(format!("{} Hentikan", ic::STOP)).clicked() {
            self.agent.cancel.store(true, Relaxed);
        }
    }
    fn log(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        // Langkah sejenis yang berurutan ditulis sekali dengan jumlahnya.
        for v in self.agent.state.lock().unwrap().log.chunk_by(|a, b| (a.ok, &a.text) == (b.ok, &b.text)) {
            let (i, col) = if v[0].ok { (ic::CHECK, c.dim) } else { (ic::X, c.danger) };
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(i).color(col));
                let t = if v.len() > 1 { format!("{} ×{}", v[0].text, v.len()) } else { v[0].text.clone() };
                ui.add(egui::Label::new(RichText::new(t).color(col)).wrap());
            });
        }
    }

    fn idea(&mut self, ui: &mut egui::Ui, cl: &Client) {
        let c = pal(ui.ctx());
        ui.label(bold("Ide video"));
        let r = ui.add(egui::TextEdit::multiline(&mut self.agent_ui.idea).desired_rows(5).desired_width(f32::INFINITY).hint_text("Contoh: video 30 detik tentang liburan di pantai, tempo santai, judul di awal, musik pelan"));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Ide video"));
        ui.add_space(4.0);
        ui.label(bold("Data media yang boleh dikirim"));
        self.izin(ui, cl, "ide");
        let u = estimate(&self.p, &self.lib, &self.agent_ui.idea, self.agent_ui.consent);
        ui.label(RichText::new(format!("Perkiraan: {}", cl.cost_text(u))).color(c.dim));
        if self.p.media.is_empty() {
            ui.label(RichText::new("Impor media dulu supaya agent punya bahan.").color(c.danger));
        }
    }
    /// Pilihan data yang ikut dikirim; `selalu` = yang tetap dikirim tanpa centang.
    fn izin(&mut self, ui: &mut egui::Ui, cl: &Client, selalu: &str) {
        let c = pal(ui.ctx());
        ui.checkbox(&mut self.agent_ui.consent.transcript, "Teks ucapan dari video").on_hover_text("Ditranskrip di perangkat ini, lalu teksnya dikirim ke AI");
        ui.add_enabled_ui(!cl.provider.is_cli(), |ui| {
            if cl.provider.is_cli() {
                self.agent_ui.consent.frames = false;
            }
            ui.checkbox(&mut self.agent_ui.consent.frames, "Cuplikan gambar kecil").on_hover_text("Dua gambar kecil per video, supaya AI bisa melihat isinya").on_disabled_hover_text("Tidak tersedia lewat langganan");
        });
        ui.label(RichText::new(format!("Tanpa centang, {} hanya menerima {selalu}, nama file, durasi, dan isi timeline selain teks subtitle. File video dan suara tidak pernah diunggah.", cl.receiver())).color(c.dim).small());
    }
    /// Tanyakan izin bila ada isi media yang akan dikirim, lalu mulai.
    fn minta_izin(&mut self, langsung: bool) {
        let k = self.agent_ui.consent;
        // Perintah langsung cukup diizinkan sekali, selama data, penerima, dan proyeknya sama.
        let sudah = langsung && self.agent_ui.setuju.as_ref() == Some(&(k, self.penerima(), self.p.id.clone()));
        if !k.transcript && !k.frames || sudah {
            return self.begin(langsung);
        }
        let mut v = vec![];
        if k.transcript {
            v.extend(self.p.media.iter().filter(|m| m.kind == MediaKind::Video && m.has_audio).map(|m| format!("Teks ucapan dari {}", m.name)));
        }
        if k.frames {
            let f = frames(&self.p, &self.lib);
            let kb: usize = f.iter().map(|x| x.1.len()).sum::<usize>() / 1024;
            v.push(format!("{} cuplikan gambar kecil ({kb} KB)", f.len()));
        }
        self.agent_ui.ask = Some((v, langsung));
    }
    /// Penerima data: penyedia dan alamatnya.
    fn penerima(&self) -> String {
        let cl = self.client();
        format!("{} {}", cl.provider.id(), if cl.provider == Provider::Local { &cl.local_url } else { "" })
    }
    fn begin(&mut self, langsung: bool) {
        self.agent_ui.plan = None;
        (self.agent_ui.tadi_langsung, self.agent_ui.langsung) = (langsung, Some(langsung));
        self.agent.atur_laju(Laju::from_id(&self.settings.agent_laju));
        let idea = if langsung { std::mem::take(&mut self.agent_ui.pesan) } else { self.agent_ui.idea.clone() };
        let t = Arc::new(Task { client: self.client(), idea: idea.trim().into(), consent: self.agent_ui.consent, speech_model: self.settings.whisper_model.clone(), language: self.settings.language.clone() });
        if langsung {
            self.agent_ui.masalah = None;
            self.agent.perintah(t, self.keadaan());
            self.agent_mulai();
            return;
        }
        self.agent_ui.task = Some(t.clone());
        self.agent.start_plan(t);
    }
    fn consent_dialog(&mut self, ctx: &egui::Context) {
        let Some((v, langsung)) = self.agent_ui.ask.clone() else { return };
        let who = self.client().receiver();
        modal(ctx, "izin").show(ctx, |ui| {
            super::theme::fit(ui, 420.0);
            ui.heading("Izinkan pengiriman?");
            ui.label(format!("Yang akan dikirim ke {who}:"));
            for x in &v {
                ui.label(format!("• {x}"));
            }
            ui.label(if self.agent_ui.consent.transcript { "• Ide, nama file, durasi, dan isi timeline" } else { "• Ide, nama file, durasi, dan isi timeline selain teks subtitle" });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let c = pal(ui.ctx());
                if ui.add(egui::Button::new(bold("Izinkan dan lanjut").color(c.on_accent)).fill(c.accent)).clicked() {
                    self.agent_ui.ask = None;
                    if langsung {
                        self.agent_ui.setuju = Some((self.agent_ui.consent, self.penerima(), self.p.id.clone()));
                    }
                    self.begin(langsung);
                }
                if ui.button("Batal").clicked() {
                    self.agent_ui.ask = None;
                }
            });
        });
    }

    fn review(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        let Some(p) = &mut self.agent_ui.plan else { return };
        ui.label(bold("Periksa rencana").size(16.0));
        ui.label(RichText::new("Belum ada yang diubah. Anda bisa menyunting naskah dan langkahnya.").color(c.dim));
        ui.label("Judul");
        ui.add(egui::TextEdit::singleline(&mut p.title).desired_width(f32::INFINITY));
        ui.label("Naskah");
        ui.add(egui::TextEdit::multiline(&mut p.script).desired_rows(6).desired_width(f32::INFINITY));
        ui.label("Langkah");
        let mut del = None;
        for (i, s) in p.steps.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}.", i + 1));
                ui.add(egui::TextEdit::multiline(s).desired_rows(1).desired_width(ui.available_width() - 40.0));
                if ui.button(ic::X).on_hover_text("Buang langkah ini").clicked() {
                    del = Some(i);
                }
            });
        }
        if let Some(i) = del {
            p.steps.remove(i);
        }
        if ui.button(format!("{} Tambah langkah", ic::PLUS)).clicked() {
            p.steps.push(String::new());
        }
        if p.duration > 0.0 {
            ui.label(format!("Perkiraan durasi video: {:.0} detik", p.duration));
        }
        if !p.notes.trim().is_empty() {
            ui.label(RichText::new(&p.notes).color(c.dim));
        }
    }
    fn decide(&mut self, ui: &mut egui::Ui, cl: &Client) {
        let c = pal(ui.ctx());
        let Some(plan) = self.agent_ui.plan.clone() else { return };
        let u = estimate(&self.p, &self.lib, &self.agent_ui.idea, self.agent_ui.consent);
        ui.label(RichText::new(format!("Perkiraan pengerjaan: {}", cl.cost_text(u))).color(c.dim).small());
        if wide(ui, !plan.steps.iter().all(|s| s.trim().is_empty()), "Setujui dan kerjakan")
            && let Some(t) = self.agent_ui.task.clone()
        {
            self.agent.approve(t, plan);
            self.agent_mulai();
        }
        if ui.button("Batalkan").clicked() {
            self.agent_ui.plan = None;
            self.agent.reset();
        }
    }
}
