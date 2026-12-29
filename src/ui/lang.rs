//! Tabel string chrome UI. Teks tampil diambil lewat `App::t`, yang memilih
//! `id` atau `en` dari `Settings.ui_language`. Nama data (grup, efek, bahasa
//! Whisper) tidak masuk ke sini — tetap Indonesia.

use super::App;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum S {
    UiLanguage,
    Indonesian,
    English,
    // panels.rs
    NotFoundName,
    SearchHint,
    SearchA11y,
    PreparingPreviews,
    EffectHintBody,
    AttachedSelected,
    NoSelectionFxLayer,
    NoSelectionFilterLayer,
    Strength,
    LutFromCamera,
    LutAttached,
    ChooseCubeFile,
    AdjustSelectedClipColor,
    AdjustLayerDesc,
    AddAdjustmentLayer,
    SpokenBy,
    WriteSpokenSentence,
    SpokenSentence,
    MakeVoice,
    SpeakAllSubtitles,
    BeatDesc,
    FindBeats,
    CutToBeats,
    CutsOnBeats,
    ClearAllMarkers,
    MarkersOnTimeline,
    Import,
    ImportHover,
    NoMediaYet,
    FileMissing,
    AddWithName,
    AddToTimeline,
    RelinkFile,
    RemoveFromProject,
    OriginalNotDeleted,
    TapPlaceText,
    ClickPlaceText,
    Duration,
    Delete,
    DeleteThisTransition,
    TransitionAttached,
    PickSecondClipTap,
    PickSecondClipDrag,
    VoiceModel,
    SpeechLanguage,
    ModelNotDownloaded,
    StyleAllSubtitles,
    WordByWordHint,
    SubtitleOnDevice,
    MakeSubtitlesAll,
    MakeSubtitlesSelected,
    Listening,
    TranslateByAgent,
    ToLanguage,
    ShowTwoLanguages,
    TranslateSubtitles,
    NoSubtitlesToTranslate,
    ConnectAi,
    TranscriptDesc,
    NoVoicedClipSelected,
    WriteSpeechInClip,
    DiscardStruck,
    StruckDiscarded,
    UseAgain,
    StrikeOut,
    NoSubtitlesYet,
    LinesCount,
    Speak,
    SpeakAllSubtitlesHint,
    NoVoicedClipTimeline,
    NoClearSpeech,
    SubtitlesAdded,
    TapSticker,
    ClickDragSticker,
    SectionWithName,
    TabWithName,
    SecondsSuffix,
    MediaWithName,
    BeatsFound,
}

impl S {
    pub const ALL: &[S] = &[
        S::UiLanguage, S::Indonesian, S::English, S::NotFoundName, S::SearchHint, S::SearchA11y, S::PreparingPreviews, S::EffectHintBody,
        S::AttachedSelected, S::NoSelectionFxLayer, S::NoSelectionFilterLayer, S::Strength, S::LutFromCamera, S::LutAttached,
        S::ChooseCubeFile, S::AdjustSelectedClipColor, S::AdjustLayerDesc, S::AddAdjustmentLayer, S::SpokenBy, S::WriteSpokenSentence,
        S::SpokenSentence, S::MakeVoice, S::SpeakAllSubtitles, S::BeatDesc, S::FindBeats, S::CutToBeats, S::CutsOnBeats,
        S::ClearAllMarkers, S::MarkersOnTimeline, S::Import, S::ImportHover, S::NoMediaYet, S::FileMissing, S::AddWithName,
        S::AddToTimeline, S::RelinkFile, S::RemoveFromProject, S::OriginalNotDeleted, S::TapPlaceText, S::ClickPlaceText, S::Duration,
        S::Delete, S::DeleteThisTransition, S::TransitionAttached, S::PickSecondClipTap, S::PickSecondClipDrag, S::VoiceModel,
        S::SpeechLanguage, S::ModelNotDownloaded, S::StyleAllSubtitles, S::WordByWordHint, S::SubtitleOnDevice, S::MakeSubtitlesAll,
        S::MakeSubtitlesSelected, S::Listening, S::TranslateByAgent, S::ToLanguage, S::ShowTwoLanguages, S::TranslateSubtitles,
        S::NoSubtitlesToTranslate, S::ConnectAi, S::TranscriptDesc, S::NoVoicedClipSelected, S::WriteSpeechInClip, S::DiscardStruck,
        S::StruckDiscarded, S::UseAgain, S::StrikeOut, S::NoSubtitlesYet, S::LinesCount, S::Speak, S::SpeakAllSubtitlesHint,
        S::NoVoicedClipTimeline, S::NoClearSpeech, S::SubtitlesAdded,         S::TapSticker, S::ClickDragSticker, S::SectionWithName,
        S::TabWithName, S::SecondsSuffix, S::MediaWithName, S::BeatsFound,
    ];

    pub fn id(&self) -> &'static str {
        match self {
            S::UiLanguage => "Bahasa antarmuka",
            S::Indonesian => "Indonesia",
            S::English => "Inggris",
            S::NotFoundName => "Tidak ada yang bernama \"{}\".",
            S::SearchHint => "Cari",
            S::SearchA11y => "Cari",
            S::PreparingPreviews => "Menyiapkan contoh efek…",
            S::EffectHintBody => "Mengikuti siluet orang di klip video yang dipilih. Siluetnya dicari dulu di perangkat ini.",
            S::AttachedSelected => "Dipasang ke klip terpilih. Klik lagi untuk melepas.",
            S::NoSelectionFxLayer => "Tanpa klip terpilih, efek menjadi lapisan di garis putar.",
            S::NoSelectionFilterLayer => "Tanpa klip terpilih, filter menjadi lapisan di garis putar.",
            S::Strength => "Kekuatan",
            S::LutFromCamera => "File .cube dari kamera atau koreksi warna Anda sendiri.",
            S::LutAttached => "Dipasang ke klip terpilih. Tanpa pilihan, menjadi lapisan penyesuaian.",
            S::ChooseCubeFile => "Pilih file .cube",
            S::AdjustSelectedClipColor => "Atur warna klip terpilih",
            S::AdjustLayerDesc => "Lapisan penyesuaian mengubah warna semua gambar di bawahnya, selama lapisan itu terlihat di timeline.",
            S::AddAdjustmentLayer => "Tambah lapisan penyesuaian",
            S::SpokenBy => "Dibacakan oleh suara {} di {} ini.",
            S::WriteSpokenSentence => "Tulis kalimat yang dibacakan",
            S::SpokenSentence => "Kalimat yang dibacakan",
            S::MakeVoice => "Buat suara",
            S::SpeakAllSubtitles => "Bacakan semua subtitle",
            S::BeatDesc => "Cari ketukan musik, lalu potong video mengikuti ketukannya. Penanda juga bisa dipasang sendiri dengan tombol M.",
            S::FindBeats => "Cari ketukan",
            S::CutToBeats => "Potong video mengikuti ketukan",
            S::CutsOnBeats => "{} pergantian klip pas di ketukan",
            S::ClearAllMarkers => "Hapus semua penanda",
            S::MarkersOnTimeline => "{} penanda di timeline",
            S::Import => "Impor",
            S::ImportHover => "Ctrl+I, atau tarik file ke jendela",
            S::NoMediaYet => "Belum ada media.\nVideo, foto, dan musik yang diimpor muncul di sini.\nFile asli tidak pernah diubah.",
            S::FileMissing => "File hilang",
            S::AddWithName => "Tambahkan {}",
            S::AddToTimeline => "Tambahkan ke timeline",
            S::RelinkFile => "Hubungkan ulang file…",
            S::RemoveFromProject => "Keluarkan dari proyek",
            S::OriginalNotDeleted => "File aslinya tidak dihapus",
            S::TapPlaceText => "Ketuk untuk menaruh teks di garis putar.",
            S::ClickPlaceText => "Klik untuk menaruh teks di garis putar, atau tarik ke timeline.",
            S::Duration => "Lama",
            S::Delete => "Hapus",
            S::DeleteThisTransition => "Hapus transisi ini",
            S::TransitionAttached => "Dipasang di awal klip terpilih.",
            S::PickSecondClipTap => "Pilih klip kedua dari sambungan, lalu ketuk transisi.",
            S::PickSecondClipDrag => "Pilih klip kedua dari sambungan, atau tarik transisi ke klip itu.",
            S::VoiceModel => "Model suara",
            S::SpeechLanguage => "Bahasa ucapan",
            S::ModelNotDownloaded => "Model ini belum ada. Sekali unduh {} dari Hugging Face saat pertama dipakai.",
            S::StyleAllSubtitles => "Gaya dipasang ke semua subtitle sekaligus.",
            S::WordByWordHint => "Kata menyala satu per satu mengikuti ucapan. Dipasang ke semua subtitle.",
            S::SubtitleOnDevice => "Subtitle dibuat di perangkat ini. Suara tidak diunggah ke mana pun.",
            S::MakeSubtitlesAll => "Buat subtitle untuk semua video",
            S::MakeSubtitlesSelected => "Buat subtitle untuk {} klip terpilih",
            S::Listening => "Mendengarkan ucapan…",
            S::TranslateByAgent => "Diterjemahkan oleh AI yang Anda hubungkan di tab Agent AI. Hanya teks subtitle yang dikirim, setelah Anda izinkan.",
            S::ToLanguage => "Ke bahasa",
            S::ShowTwoLanguages => "Tampilkan dua bahasa",
            S::TranslateSubtitles => "Terjemahkan subtitle",
            S::NoSubtitlesToTranslate => "Belum ada subtitle untuk diterjemahkan.",
            S::ConnectAi => "Hubungkan AI",
            S::TranscriptDesc => "Pilih klip yang ada ucapannya. Coret kalimat yang tidak dipakai, lalu videonya ikut terpotong.",
            S::NoVoicedClipSelected => "Belum ada klip bersuara yang dipilih.",
            S::WriteSpeechInClip => "Tulis ucapan di klip ini",
            S::DiscardStruck => "Buang {} bagian yang dicoret",
            S::StruckDiscarded => "Bagian yang dicoret sudah dibuang",
            S::UseAgain => "Pakai lagi",
            S::StrikeOut => "Coret",
            S::NoSubtitlesYet => "Belum ada subtitle. Buat di bagian Otomatis, atau impor filenya.",
            S::LinesCount => "{} baris",
            S::Speak => "Bacakan",
            S::SpeakAllSubtitlesHint => "Ubah semua subtitle menjadi suara",
            S::NoVoicedClipTimeline => "Tidak ada klip bersuara di timeline",
            S::NoClearSpeech => "Tidak ada ucapan yang terdengar jelas",
            S::SubtitlesAdded => "{} baris subtitle ditambahkan",
            S::TapSticker => "Ketuk stiker untuk menaruhnya di garis putar.",
            S::ClickDragSticker => "Klik atau tarik stiker ke timeline.",
            S::SectionWithName => "Bagian {}",
            S::TabWithName => "Tab {}",
            S::SecondsSuffix => " dtk",
            S::MediaWithName => "Media {}",
            S::BeatsFound => "{} ketukan ditemukan",
        }
    }

    pub fn en(&self) -> &'static str {
        match self {
            S::UiLanguage => "Interface language",
            S::Indonesian => "Indonesian",
            S::English => "English",
            S::NotFoundName => "Nothing named \"{}\" here.",
            S::SearchHint => "Search",
            S::SearchA11y => "Search",
            S::PreparingPreviews => "Preparing effect previews…",
            S::EffectHintBody => "Follows the person silhouette in the selected video clip. The silhouette is found on this device first.",
            S::AttachedSelected => "Attached to the selected clip. Click again to detach.",
            S::NoSelectionFxLayer => "With no clip selected, the effect becomes a layer on the timeline.",
            S::NoSelectionFilterLayer => "With no clip selected, the filter becomes a layer on the timeline.",
            S::Strength => "Strength",
            S::LutFromCamera => "A .cube file from your camera or your own color correction.",
            S::LutAttached => "Attached to the selected clip. Without a selection, it becomes an adjustment layer.",
            S::ChooseCubeFile => "Choose a .cube file",
            S::AdjustSelectedClipColor => "Adjust selected clip's color",
            S::AdjustLayerDesc => "An adjustment layer changes the color of all images below it, while the layer is visible on the timeline.",
            S::AddAdjustmentLayer => "Add adjustment layer",
            S::SpokenBy => "Spoken by the {} voice on this {}.",
            S::WriteSpokenSentence => "Type the sentence to be spoken",
            S::SpokenSentence => "Sentence to be spoken",
            S::MakeVoice => "Make voice",
            S::SpeakAllSubtitles => "Speak all subtitles",
            S::BeatDesc => "Find music beats, then cut the video to follow them. You can also place markers yourself with the M key.",
            S::FindBeats => "Find beats",
            S::CutToBeats => "Cut video to the beats",
            S::CutsOnBeats => "{} clip cuts land exactly on beats",
            S::ClearAllMarkers => "Clear all markers",
            S::MarkersOnTimeline => "{} markers on the timeline",
            S::Import => "Import",
            S::ImportHover => "Ctrl+I, or drag files into the window",
            S::NoMediaYet => "No media yet.\nImported video, photos, and music will appear here.\nOriginal files are never modified.",
            S::FileMissing => "File missing",
            S::AddWithName => "Add {}",
            S::AddToTimeline => "Add to timeline",
            S::RelinkFile => "Relink file…",
            S::RemoveFromProject => "Remove from project",
            S::OriginalNotDeleted => "The original file is not deleted",
            S::TapPlaceText => "Tap to place text on the timeline.",
            S::ClickPlaceText => "Click to place text on the timeline, or drag it to the timeline.",
            S::Duration => "Duration",
            S::Delete => "Delete",
            S::DeleteThisTransition => "Delete this transition",
            S::TransitionAttached => "Placed at the start of the selected clip.",
            S::PickSecondClipTap => "Pick the second clip of the join, then tap a transition.",
            S::PickSecondClipDrag => "Pick the second clip of the join, or drag a transition onto it.",
            S::VoiceModel => "Voice model",
            S::SpeechLanguage => "Speech language",
            S::ModelNotDownloaded => "This model is not here yet. It is downloaded once from Hugging Face when first used: {}.",
            S::StyleAllSubtitles => "The style is applied to all subtitles at once.",
            S::WordByWordHint => "Words light up one by one as spoken. Applied to all subtitles.",
            S::SubtitleOnDevice => "Subtitles are made on this device. Audio is never uploaded anywhere.",
            S::MakeSubtitlesAll => "Make subtitles for all videos",
            S::MakeSubtitlesSelected => "Make subtitles for {} selected clips",
            S::Listening => "Listening to speech…",
            S::TranslateByAgent => "Translated by the AI you connect in the Agent AI tab. Only subtitle text is sent, after you allow it.",
            S::ToLanguage => "To language",
            S::ShowTwoLanguages => "Show two languages",
            S::TranslateSubtitles => "Translate subtitles",
            S::NoSubtitlesToTranslate => "No subtitles to translate yet.",
            S::ConnectAi => "Connect AI",
            S::TranscriptDesc => "Pick a clip with speech. Strike out the sentences you don't use, and the video is cut accordingly.",
            S::NoVoicedClipSelected => "No voiced clip selected yet.",
            S::WriteSpeechInClip => "Write this clip's speech",
            S::DiscardStruck => "Discard {} struck-out parts",
            S::StruckDiscarded => "The struck-out parts were discarded",
            S::UseAgain => "Use again",
            S::StrikeOut => "Strike out",
            S::NoSubtitlesYet => "No subtitles yet. Make them in the Automatic section, or import the file.",
            S::LinesCount => "{} lines",
            S::Speak => "Speak",
            S::SpeakAllSubtitlesHint => "Turn all subtitles into voice",
            S::NoVoicedClipTimeline => "No voiced clips on the timeline",
            S::NoClearSpeech => "No clearly audible speech",
            S::SubtitlesAdded => "{} subtitle lines added",
            S::TapSticker => "Tap a sticker to place it on the timeline.",
            S::ClickDragSticker => "Click or drag a sticker to the timeline.",
            S::SectionWithName => "Section {}",
            S::TabWithName => "Tab {}",
            S::SecondsSuffix => " sec",
            S::MediaWithName => "Media {}",
            S::BeatsFound => "{} beats found",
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
    /// Isi satu placeholder `{}` pada template `s` dengan `a`.
    pub(crate) fn tf1(&self, s: S, a: impl std::fmt::Display) -> String {
        self.t(s).replacen("{}", &a.to_string(), 1)
    }
    /// Isi dua placeholder `{}` pada template `s`, berurutan.
    pub(crate) fn tf2(&self, s: S, a: impl std::fmt::Display, b: impl std::fmt::Display) -> String {
        self.t(s).replacen("{}", &a.to_string(), 1).replacen("{}", &b.to_string(), 1)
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
