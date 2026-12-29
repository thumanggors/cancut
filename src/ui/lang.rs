//! Tabel string chrome UI. Teks tampil diambil lewat `App::t`, yang memilih
//! `id` atau `en` dari `Settings.ui_language`. Nama data (grup, efek, bahasa
//! Whisper) tidak masuk ke sini — tetap Indonesia.

use super::App;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum S {
    UiLanguage,
    Indonesian,
    English,
}

impl S {
    pub const ALL: &[S] = &[S::UiLanguage, S::Indonesian, S::English];

    pub fn id(&self) -> &'static str {
        match self {
            S::UiLanguage => "Bahasa antarmuka",
            S::Indonesian => "Indonesia",
            S::English => "Inggris",
        }
    }

    pub fn en(&self) -> &'static str {
        match self {
            S::UiLanguage => "Interface language",
            S::Indonesian => "Indonesian",
            S::English => "English",
        }
    }

    pub fn pick(&self, lang: &str) -> &'static str {
        if lang == "en" { self.en() } else { self.id() }
    }
}

impl App {
    pub(crate) fn t(&self, s: S) -> &'static str {
        s.pick(&self.settings.ui_language)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semua_kunci_punya_dua_bahasa() {
        for s in S::ALL {
            assert!(!s.id().is_empty(), "{s:?}");
            assert!(!s.en().is_empty(), "{s:?}");
        }
    }

    #[test]
    fn pick_jatuh_ke_indonesia() {
        assert_eq!(S::UiLanguage.pick("en"), S::UiLanguage.en());
        assert_eq!(S::UiLanguage.pick("id"), S::UiLanguage.id());
        assert_eq!(S::UiLanguage.pick("xx"), S::UiLanguage.id());
    }

    #[test]
    fn settings_lama_tanpa_ui_language() {
        // JSON settings sebelum field ini ada.
        let s: crate::store::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.ui_language, "id");
    }
}
