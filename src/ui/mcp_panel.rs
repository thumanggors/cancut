//! Bagian "Hubungkan AI luar (MCP)" di panel Agent AI: menyalakan server, izinnya, dan cara menyambungkannya.
use super::App;
use super::theme::{bold, pal, segments};
use crate::agent::{Consent, Laju};
use crate::mcp::{Layar, PORT, Pelayan, alamat_wifi, kunci_baru};
use crate::secrets;
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ic;
use std::time::{Duration, Instant};

/// Nama kuncinya di brankas sistem.
const KUNCI: &str = "mcp";

#[derive(Default)]
pub struct McpUi {
    pub(crate) pelayan: Option<Pelayan>,
    pub(crate) izin: Consent,
    kunci: String,
    /// Alamat Wi-Fi dan kapan terakhir dibaca; bisa berubah saat pindah jaringan.
    wifi: Option<(Instant, Option<std::net::Ipv4Addr>)>,
    /// Jumlah perintah yang sudah dikabarkan ke pengguna.
    dikabari: usize,
}
impl Drop for McpUi {
    fn drop(&mut self) {
        if self.pelayan.take().is_some() {
            crate::sistem::busy(false);
        }
    }
}

impl App {
    fn mcp_layar(&self) -> Layar {
        Layar {
            terbuka: self.in_project,
            keadaan: self.keadaan(),
            mengekspor: self.export.running(),
            izin: self.mcp.izin,
            model_suara: self.settings.whisper_model.clone(),
            bahasa: self.settings.language.clone(),
            folder: if self.settings.export_dir.is_empty() { crate::sistem::video_dir() } else { self.settings.export_dir.clone().into() },
        }
    }
    /// Kabari server tentang keadaan layar, dan pengguna tentang pekerjaan AI luar.
    pub(super) fn mcp_tick(&mut self) {
        let Some(p) = &self.mcp.pelayan else { return };
        p.perbarui(self.mcp_layar());
        let Some(t) = p.tamu().filter(|_| !p.mengedit()) else { return };
        if t.perintah > self.mcp.dikabari {
            let n = t.perintah - self.mcp.dikabari;
            self.mcp.dikabari = t.perintah;
            self.say(format!("{} mengerjakan {n} perintah edit", t.nama));
        }
    }
    pub fn mcp_nyala(&self) -> bool {
        self.mcp.pelayan.is_some()
    }
    fn mcp_hidupkan(&mut self) {
        if self.mcp.kunci.is_empty() {
            self.mcp.kunci = secrets::load(KUNCI).unwrap_or_default();
        }
        if self.mcp.kunci.is_empty() && !self.mcp_ganti_kunci() {
            return;
        }
        self.agent.atur_laju(Laju::from_id(&self.settings.agent_laju));
        match Pelayan::mulai(self.agent.clone(), &self.mcp.kunci, self.settings.mcp_wifi, PORT, self.mcp_layar(), self.store.penyimpan()) {
            Ok(p) => {
                self.mcp.pelayan = Some(p);
                self.mcp.dikabari = 0;
                // Android menghentikan aplikasi di belakang; selama server menyala CanCut ditandai sedang bekerja.
                crate::sistem::busy(true);
            }
            Err(e) => self.fail(format!("{e:#}")),
        }
    }
    pub(super) fn mcp_matikan(&mut self) {
        if self.mcp.pelayan.take().is_some() {
            crate::sistem::busy(false);
        }
    }
    fn mcp_ganti_kunci(&mut self) -> bool {
        match kunci_baru() {
            Ok(k) => {
                // Bila brankasnya gagal, kuncinya tetap berlaku sampai CanCut ditutup.
                if let Err(e) = secrets::save(KUNCI, &k) {
                    self.fail(format!("Kunci MCP tidak tersimpan, jadi akan berganti lagi nanti: {e:#}"));
                }
                self.mcp.kunci = k;
                true
            }
            Err(e) => {
                self.fail(format!("{e:#}"));
                false
            }
        }
    }

    pub(super) fn mcp_bagian(&mut self, ui: &mut egui::Ui) {
        let judul = if self.mcp_nyala() { "Hubungkan AI luar (MCP): menyala" } else { "Hubungkan AI luar (MCP)" };
        // Id tetap, supaya bagian ini tidak menutup saat judulnya berganti.
        egui::CollapsingHeader::new(bold(judul).size(13.0)).id_salt("mcp").show(ui, |ui| self.mcp_isi(ui));
    }
    fn mcp_isi(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label(RichText::new("AI di luar CanCut, misalnya Claude Code, bisa mengedit proyek yang sedang terbuka lewat protokol MCP. Tidak perlu API key di CanCut.").color(c.dim).small());
        let mut nyala = self.mcp_nyala();
        if ui.checkbox(&mut nyala, "Izinkan AI luar mengedit").changed() {
            if nyala { self.mcp_hidupkan() } else { self.mcp_matikan() }
        }
        let mut wifi = self.settings.mcp_wifi;
        let ini = if crate::sistem::PONSEL { "HP ini saja" } else { "Komputer ini saja" };
        if segments(ui, &[(false, ini), (true, "Satu Wi-Fi")], &mut wifi) {
            self.settings.mcp_wifi = wifi;
            self.save_settings();
            if self.mcp_nyala() {
                self.mcp_matikan();
                self.mcp_hidupkan();
            }
        }
        if wifi {
            ui.label(RichText::new(format!("{} Sambungannya tidak dienkripsi. Pakai hanya di Wi-Fi yang Anda percaya, bukan Wi-Fi umum.", ic::WARNING)).color(c.danger).small());
        }
        ui.checkbox(&mut self.mcp.izin.transcript, "Teks ucapan dan subtitle");
        ui.checkbox(&mut self.mcp.izin.frames, "Gambar dari timeline").on_hover_text("AI bisa meminta gambar kecil dari hasil editnya");
        ui.label(RichText::new("Tanpa centang, AI luar hanya menerima nama file, durasi, dan isi timeline selain teks subtitle. Data itu diteruskan ke layanan AI yang Anda pakai. AI luar juga bisa mengekspor video di perangkat ini.").color(c.dim).small());
        let Some(p) = &self.mcp.pelayan else { return };
        let (port, tamu) = (p.port, p.tamu());
        ui.separator();
        let host = if wifi {
            if self.mcp.wifi.is_none_or(|w| w.0.elapsed() > Duration::from_secs(3)) {
                self.mcp.wifi = Some((Instant::now(), alamat_wifi()));
            }
            let Some(i) = self.mcp.wifi.and_then(|w| w.1) else {
                ui.label(RichText::new("Perangkat ini belum tersambung ke Wi-Fi.").color(c.danger));
                return;
            };
            i.to_string()
        } else {
            "127.0.0.1".into()
        };
        let url = format!("http://{host}:{port}/mcp");
        let kunci = self.mcp.kunci.clone();
        ui.label(RichText::new(format!("Alamat: {url}")));
        ui.label(RichText::new(format!("Kunci: {kunci}")));
        let mut salin = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button(format!("{} Perintah Claude Code", ic::COPY)).clicked() {
                salin = Some(format!("claude mcp add --transport http cancut {url} --header \"Authorization: Bearer {kunci}\""));
            }
            if ui.button(format!("{} Konfigurasi JSON", ic::COPY)).clicked() {
                let j = serde_json::json!({"mcpServers": {"cancut": {"type": "http", "url": url, "headers": {"Authorization": format!("Bearer {kunci}")}}}});
                salin = serde_json::to_string_pretty(&j).ok();
            }
            if ui.button("Ganti kunci").on_hover_text("AI yang memakai kunci lama tidak bisa masuk lagi").clicked() && self.mcp_ganti_kunci() {
                self.mcp_matikan();
                self.mcp_hidupkan();
            }
        });
        if let Some(t) = salin {
            ui.ctx().copy_text(t);
            self.say("Disalin. Tempel di AI Anda, dan jangan bagikan: isinya memuat kunci.");
        }
        let (i, t, col) = match tamu {
            Some(t) => (ic::PLUGS_CONNECTED, format!("{} tersambung · {} perintah edit", t.nama, t.perintah), c.ok),
            None => (ic::PLUGS, "Menunggu AI menyambung…".into(), c.dim),
        };
        ui.label(RichText::new(format!("{i} {t}")).color(col));
        if crate::sistem::PONSEL {
            ui.label(RichText::new("Selama menyala, layar HP tidak mati sendiri dan CanCut tetap berjalan di belakang. Matikan setelah selesai.").color(c.dim).small());
        }
    }
}
