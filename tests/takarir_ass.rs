//! Pengujian empiris impor subtitle `.ass` dan `.ssa` (issue #41):
//! parsing waktu/teks, gaya ASS/SSA, skala PlayResX/Y, jangkar \pos+\an, tag tengah baris,
//! BorderStyle=3, \r, tumpukan dialog bersamaan, urutan Layer, batas clamp saat edit,
//! serta integrasi ke Editor/Project, evaluasi scene (pratinjau & ekspor), dan TextRenderer.
use cancut::commands::{Command, Editor, NoServices, TextPatch};
use cancut::model::{Content, Project, TPS, ticks};
use cancut::scene::evaluate;
use cancut::takarir::{self, is_ass, read, read_ass};
use cancut::text::TextRenderer;

const SAMPLE_ASS: &str = "\
[Script Info]
; Contoh file ASS bergaya fansub
Title: Contoh Anime
ScriptType: v4.00+
PlayResX: 1280
PlayResY: 720

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Noto Sans,36,&H00FFFFFF,&H000000FF,&H00102030,&H80000000,-1,0,0,0,100,100,1.8,0,1,3.6,2,2,20,20,36,1
Style: Sign,MissingCustomFont,48,&H0000FFFF,&H000000FF,&H40332211,&H00998877,0,-1,0,0,100,100,0,0,3,0,0,8,10,10,24,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Comment: 0,0:00:00.00,0:00:05.00,Default,,0,0,0,,Ini komentar dan tidak boleh masuk
Dialogue: 0,0:00:05.50,0:00:08.00,Default,MC,0,0,0,,Baris kedua, tetap utuh meski ada koma!\\NBaris bawah\\hspasi
Dialogue: 1,0:00:01.25,0:00:04.00,Sign,Tanda,0,0,0,,{\\pos(640,180)\\fad(250,400)\\c&H0000FF&}Papan Nama
Dialogue: 0,0:00:01.25,0:00:03.50,Default,MC,0,0,0,,{\\i1\\fs72\\alpha&H80&}Halo dunia!
Dialogue: 0,0:00:09.00,0:00:11.00,Default,,0,0,0,,{\\p1}m 0 0 l 100 0 100 100 0 100{\\p0}
Dialogue: 0,0:00:10.00,0:00:12.00,Default,,0,0,0,,{\\k50}Ka{\\kf60}ra{\\frz30\\t(0,500,\\fs60)\\clip(0,0,100,100)\\move(10,10,20,20)}oke
";

#[test]
fn ass_teks_waktu_urutan_dan_komentar() {
    assert!(is_ass(SAMPLE_ASS));
    let plain = read(SAMPLE_ASS).expect("read() harus menerima format ASS");
    // Baris Comment dan baris vektor murni ({\p1}...{\p0}) tidak ikut masuk.
    assert_eq!(plain.len(), 4);
    assert_eq!(plain[0], (ticks(1.25), ticks(3.50), "Halo dunia!".into()));
    assert_eq!(plain[1], (ticks(1.25), ticks(4.00), "Papan Nama".into()));
    assert_eq!(
        plain[2],
        (ticks(5.50), ticks(8.00), "Baris kedua, tetap utuh meski ada koma!\nBaris bawah\u{00A0}spasi".into())
    );
    assert_eq!(plain[3], (ticks(10.00), ticks(12.00), "Karaoke".into()));
}

#[test]
fn srt_non_ascii_dan_dialogue_tidak_panik_atau_salah_deteksi() {
    // Regresi Aruh1: byte ke-9 jatuh di tengah karakter UTF-8 '…' (3 byte).
    let srt_utf8 = "1\n00:00:01,000 --> 00:00:03,000\nYa ampun…\n";
    assert!(!is_ass(srt_utf8));
    let lines = read(srt_utf8).expect("SRT dengan karakter UTF-8 tidak boleh panik");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].2, "Ya ampun…");

    // Regresi zuraruldev: SRT berisi baris teks "Dialogue: Halo" harus tetap terbaca sebagai SRT.
    let srt_dialogue = "1\n00:00:01,000 --> 00:00:02,000\nDialogue: Halo\n";
    assert!(!is_ass(srt_dialogue));
    let lines = read(srt_dialogue).expect("SRT dengan teks 'Dialogue: Halo' harus tetap terbaca sebagai SRT");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0], (ticks(1.0), ticks(2.0), "Dialogue: Halo".into()));
}

#[test]
fn ass_gaya_warna_posisi_dan_skala_playres() {
    let imp = read_ass(SAMPLE_ASS, (1920, 1080)).expect("read_ass gagal");
    assert_eq!(imp.cues.len(), 4);

    // Cue 0: Default + inline {\i1\fs72\alpha&H80&}
    let c0 = &imp.cues[0];
    assert_eq!(c0.style.font, "Noto Sans");
    assert!(c0.style.bold);
    assert!(c0.style.italic);
    assert!((c0.style.size - 0.10).abs() < 1e-4, "size={}", c0.style.size);
    assert_eq!(c0.style.outline_color, [0x30, 0x20, 0x10]);
    assert_eq!(c0.style.color, [255, 255, 255]);
    assert!((c0.opacity - (1.0 - 128.0 / 255.0)).abs() < 1e-3);
    assert!(c0.style.shadow);
    assert!(!c0.style.background);

    // Cue 1: Sign (BorderStyle=3 opaque box -> pakai OutlineColour &H40332211 -> RGB [0x11, 0x22, 0x33])
    // Alignment 8 (atas tengah) + \pos(640,180): tepi atas di y=180/720=0.25, sehingga titik tengah y > -0.25.
    let c1 = &imp.cues[1];
    assert_eq!(c1.style.font, "MissingCustomFont");
    assert_eq!(c1.style.color, [255, 0, 0]);
    assert!(c1.style.background);
    assert!(!c1.style.shadow);
    assert_eq!(c1.style.background_color, [0x11, 0x22, 0x33]);
    assert!((c1.x - 0.0).abs() < 1e-4, "x={}", c1.x);
    assert!(c1.y > -0.25 && c1.y < -0.15, "an8 + pos(640,180) harus menggeser titik tengah ke bawah jangkar, y={}", c1.y);
    assert_eq!(c1.fade_in, ticks(0.25));
    assert_eq!(c1.fade_out, ticks(0.40));

    // Cue 2: Default style tanpa inline override: fs=36/720 = 0.05, outline=3.6/36 = 0.10
    let c2 = &imp.cues[2];
    assert!((c2.style.size - 0.05).abs() < 1e-4);
    assert!((c2.style.outline - 0.10).abs() < 1e-4);
    assert!((c2.style.spacing - 0.05).abs() < 1e-4);
    assert!(c2.y > 0.30, "alignment 2 harus di bawah, y={}", c2.y);

    // Proyek vertikal 1080x1920: em = size * min(1080, 1920) = size * 1080 harus tetap 36 * (1920/720) = 96px.
    let imp_vert = read_ass(SAMPLE_ASS, (1080, 1920)).expect("read_ass vertikal gagal");
    let em_vert = imp_vert.cues[2].style.size * 1080.0;
    assert!((em_vert - 96.0).abs() < 0.1, "em_vert={em_vert}");

    assert!(imp.fonts.contains(&"Noto Sans".to_string()));
    assert!(imp.fonts.contains(&"MissingCustomFont".to_string()));
    for expected in ["\\clip", "\\fr", "\\k (karaoke)", "\\move", "\\p (vektor)", "\\t"] {
        assert!(
            imp.unsupported.iter().any(|u| u == expected),
            "tag {expected} harus dilaporkan, dapat: {:?}",
            imp.unsupported
        );
    }
}

#[test]
fn pos_mengikuti_jangkar_alignment_dan_multibaris() {
    let ass = "\
[Script Info]
PlayResX: 1280
PlayResY: 720
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,36,&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,40,40,36,1
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\\an7\\pos(200,200)}Halo Dunia
Dialogue: 0,0:00:03.00,0:00:04.00,Default,,0,0,0,,{\\an5\\pos(200,200)}Halo Dunia
Dialogue: 0,0:00:05.00,0:00:06.00,Default,,0,0,0,,{\\an3\\pos(200,200)}Halo Dunia
Dialogue: 0,0:00:07.00,0:00:08.00,Default,,0,0,0,,Satu baris
Dialogue: 0,0:00:09.00,0:00:10.00,Default,,0,0,0,,Baris satu\\NBaris dua
";
    let imp = read_ass(ass, (1280, 720)).unwrap();
    let (an7, an5, an3, one, two) = (&imp.cues[0], &imp.cues[1], &imp.cues[2], &imp.cues[3], &imp.cues[4]);
    // Untuk \pos(200,200): \an7 (kiri-atas) punya titik tengah di kanan-bawah jangkar,
    // \an5 tepat di jangkar, \an3 (kanan-bawah) punya titik tengah di kiri-atas jangkar.
    assert!(an7.x > an5.x && an5.x > an3.x, "x: an7={}, an5={}, an3={}", an7.x, an5.x, an3.x);
    assert!(an7.y > an5.y && an5.y > an3.y, "y: an7={}, an5={}, an3={}", an7.y, an5.y, an3.y);
    // Teks dua baris di bawah harus lebih tinggi (y lebih kecil) agar tepi bawah tidak melewati MarginV.
    assert!(two.y < one.y, "dua baris ({}) harus lebih tinggi dari satu baris ({})", two.y, one.y);
}

#[test]
fn tag_tengah_baris_reset_r_dan_peringatan_tag_lain() {
    let ass = "\
[Script Info]
PlayResX: 1280
PlayResY: 720
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,36,&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,20,20,36,1
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Aku {\\i1}sangat{\\i0} lapar
Dialogue: 0,0:00:02.50,0:00:03.50,Default,,0,0,0,,Dia bilang {\\i1}tidak
Dialogue: 0,0:00:04.00,0:00:05.00,Default,,0,0,0,,Ha{\\alpha&HFF&}lo
Dialogue: 0,0:00:05.50,0:00:06.50,Default,,0,0,0,,{\\an8}Atas{\\r}
Dialogue: 0,0:00:07.00,0:00:08.00,Default,,0,0,0,,{\\u1\\s1\\q2\\fax0.2\\2c&H00FF00&\\3a&H80&\\xbord4}Tag lain
";
    let imp = read_ass(ass, (1280, 720)).unwrap();
    assert!(!imp.cues[0].style.italic, "Aku {{\\i1}}sangat{{\\i0}} lapar memakai gaya karakter pertama");
    assert!(!imp.cues[1].style.italic, "Dia bilang {{\\i1}}tidak tidak boleh memiringkan seluruh baris");
    assert!((imp.cues[2].opacity - 1.0).abs() < 1e-4, "Ha{{\\alpha&HFF&}}lo tidak boleh hilang seluruhnya");
    assert!(imp.cues[3].y < -0.2, "{{\\an8}}Atas{{\\r}} harus tetap di atas, y={}", imp.cues[3].y);
    for expected in ["gaya sebagian baris", "\\u", "\\s", "\\q", "\\fax/\\fay", "\\2c", "\\2a/\\3a/\\4a", "\\xbord/\\ybord"] {
        assert!(
            imp.unsupported.iter().any(|u| u == expected),
            "tag/peringatan {expected} harus dilaporkan, dapat: {:?}",
            imp.unsupported
        );
    }
}

#[test]
fn ssa_v4_format_lama_warna_desimal_dan_perataan() {
    let ssa = "\
[Script Info]
ScriptType: v4.00
PlayResX: 640
PlayResY: 480

[V4 Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, TertiaryColour, BackColour, Bold, Italic, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, AlphaLevel, Encoding
Style: Default,Arial,24,65535,16777215,0,0,0,0,1,2,1,6,10,10,20,0,1

[Events]
Format: Marked, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: Marked=0,0:00:01.00,0:00:03.00,Default,,0,0,0,,Teks atas SSA
Dialogue: Marked=0,0:00:03.50,0:00:05.00,Default,,0,0,0,,{\\a10}Teks tengah SSA
";
    assert!(is_ass(ssa));
    let imp = read_ass(ssa, (1920, 1080)).expect("SSA v4 harus bisa dibaca");
    assert_eq!(imp.cues.len(), 2);
    assert_eq!(imp.cues[0].style.color, [255, 255, 0]);
    assert!(imp.cues[0].y < -0.3, "SSA alignment 6 harus di atas, y={}", imp.cues[0].y);
    assert!((imp.cues[1].y - 0.0).abs() < 1e-4, "SSA \\a10 harus di tengah, y={}", imp.cues[1].y);
    assert_eq!(imp.cues[1].style.text, "Teks tengah SSA");
}

#[test]
fn batas_outline_sama_saat_edit_layer_dan_tumpukan_vertikal() {
    // Regresi zuraruldev: BorderStyle=1, Fontsize=20, Outline=8 -> outline dibatasi 0.3 sama seperti TextPatch::apply.
    // Regresi Aruh1:
    // - Layer 5 selalu di atas Layer 1 walau mulai lebih awal, dan beda Layer tidak saling geser vertikal (tepi ganda).
    // - Dialog bersamaan di Layer yang sama & bertabrakan horizontal disusun vertikal.
    // - \an1 dan \an3 bersamaan di Layer yang sama (kiri & kanan, tidak bertabrakan horizontal) tetap sejajar.
    let ass = "\
[Script Info]
PlayResX: 1280
PlayResY: 720
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Tebal,Arial,20,&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,8,0,2,20,20,36,1
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 5,0:00:01.00,0:00:05.00,Tebal,,0,0,0,,Lapisan atas (Layer 5)
Dialogue: 1,0:00:02.00,0:00:04.00,Tebal,,0,0,0,,Lapisan bawah (Layer 1)
Dialogue: 0,0:00:06.00,0:00:08.00,Tebal,,0,0,0,,Baris sama layer A
Dialogue: 0,0:00:06.00,0:00:08.00,Tebal,,0,0,0,,Baris sama layer B
Dialogue: 0,0:00:09.00,0:00:11.00,Tebal,,0,0,0,,{\\an1}Kiri bawah
Dialogue: 0,0:00:09.00,0:00:11.00,Tebal,,0,0,0,,{\\an3}Kanan bawah
";
    let mut ed = Editor::new(Project::new("uji-clamp", "Uji Clamp & Layer"));
    let imp = read_ass(ass, ed.snapshot().ratio.size(1080)).unwrap();
    // Beda Layer (Layer 5 dan Layer 1) tidak boleh digeser vertikal.
    assert!((imp.cues[0].y - imp.cues[1].y).abs() < 1e-4, "beda Layer tidak boleh saling geser: {:?}", (imp.cues[0].y, imp.cues[1].y));
    // Layer sama & bertabrakan horizontal (t=6..8s) harus disusun vertikal.
    assert!((imp.cues[2].y - imp.cues[3].y).abs() > 0.02, "dialog bersamaan di Layer sama harus disusun vertikal: {:?}", (imp.cues[2].y, imp.cues[3].y));
    // \an1 dan \an3 bersamaan (t=9..11s) tidak bertabrakan horizontal -> tinggi y tetap sama.
    assert!((imp.cues[4].y - imp.cues[5].y).abs() < 1e-4, "\\an1 dan \\an3 tidak bertabrakan horizontal harus sejajar: {:?}", (imp.cues[4].y, imp.cues[5].y));
    assert!((imp.cues[0].style.outline - 0.3).abs() < 1e-6);

    ed.apply(&Command::AddStyledSubtitles { items: imp.to_styled_subtitles() }, &NoServices).unwrap();
    let p = ed.snapshot();
    // Pada t=3s, Layer 1 harus digambar lebih dulu dan Layer 5 belakangan (di atas).
    let layers = evaluate(&p, 3 * TPS, None);
    assert_eq!(layers.len(), 2);
    let texts: Vec<&str> = layers
        .iter()
        .filter_map(|l| match &l.source {
            cancut::scene::Source::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["Lapisan bawah (Layer 1)", "Lapisan atas (Layer 5)"]);

    // Mengubah teks saja via SetText tidak boleh mengubah outline.
    let clip_id = p.clips().next().unwrap().id;
    let before = p.clip(clip_id).unwrap().text().unwrap().outline;
    ed.apply(&Command::SetText { clip: clip_id, set: TextPatch { text: Some("Diubah".into()), ..Default::default() } }, &NoServices).unwrap();
    let after = ed.snapshot().clip(clip_id).unwrap().text().unwrap().outline;
    assert_eq!(before, after, "mengubah teks saja tidak boleh mengubah outline");
}

#[test]
fn integrasi_editor_tumpang_tindih_scene_render_dan_undo() {
    let mut ed = Editor::new(Project::new("uji-ass", "Uji ASS"));
    let p0 = ed.snapshot();
    let imp = read_ass(SAMPLE_ASS, p0.ratio.size(1080)).unwrap();
    let items = imp.to_styled_subtitles();

    ed.apply(&Command::AddStyledSubtitles { items }, &NoServices).expect("AddStyledSubtitles gagal");
    let p1 = ed.snapshot();

    assert_eq!(takarir::count(&p1), 4);
    let layers_at_2s = evaluate(&p1, 2 * TPS, None);
    assert_eq!(layers_at_2s.len(), 2, "Dua baris ASS bersamaan di t=2s harus sama-sama dievaluasi untuk pratinjau & ekspor");

    let mut tr = TextRenderer::new();
    for clip in p1.clips() {
        if let Content::Text(st) = &clip.content {
            let frame = tr.render(st, 640, 360, 1.0, 1.0, 0.5);
            assert!(frame.w > 0 && frame.h > 0 && frame.data.iter().any(|&b| b > 0));
        }
    }

    assert!(ed.undo().is_some());
    assert_eq!(takarir::count(&ed.snapshot()), 0);
}

#[test]
fn fs_relatif_move_awal_1a_normalisasi_font_dan_peringatan_style() {
    // Regresi Aruh1 (cakupan_ass_cancut_vs_libass):
    // 1. \fs+5 / \fs-10 mengubah ukuran secara relatif, bukan menjadi 5px.
    // 2. \move(x1,y1,x2,y2) memakai posisi awal (x1,y1) dan tetap melaporkan \move.
    // 3. \1a&HFF& tidak menghilangkan seluruh baris, dan dilaporkan di unsupported.
    // 4. \4c, WrapStyle, Effect, ScaleX/ScaleY, Angle, Underline, StrikeOut, BorderStyle=4 dilaporkan di unsupported.
    // 5. Nama font beda huruf besar/kecil dinormalisasi ke nama persis dari TextRenderer::families().
    let mut tr = TextRenderer::new();
    let sample_font = tr.families().into_iter().next().unwrap_or_else(|| "DejaVu Sans".into());
    let lower_font = sample_font.to_ascii_lowercase();

    let ass = format!(
        "\
[Script Info]
PlayResX: 1280
PlayResY: 720
WrapStyle: 2
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,{lower_font},48,&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,20,20,36,1
Style: Eksotis,{lower_font},48,&HFFFFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,-1,-1,120,100,0,30,4,2,0,2,20,20,36,1
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:03.00,Default,,0,0,0,fx,{{\\fs+5}}Lebih besar
Dialogue: 0,0:00:04.00,0:00:06.00,Default,,0,0,0,,{{\\fs-8}}Lebih kecil
Dialogue: 0,0:00:06.00,0:00:07.00,Default,,0,0,0,,{{\\fs-10}}Kembali ke style
Dialogue: 0,0:00:07.00,0:00:09.00,Default,,0,0,0,,{{\\an5\\move(256,180,1024,540)}}Bergerak
Dialogue: 0,0:00:10.00,0:00:12.00,Default,,0,0,0,,{{\\1a&HFF&\\4c&H0000FF&}}Alpha isi
Dialogue: 0,0:00:13.00,0:00:15.00,Eksotis,,0,0,0,Banner;10,Gaya tidak didukung
"
    );

    let imp = read_ass(&ass, (1920, 1080)).unwrap();
    assert_eq!(imp.cues.len(), 6);

    // 1. \fs+5 -> 48 * 1.5 = 72; \fs-8 -> 48 * 0.2 = 9.6; \fs-10 -> <= 0 kembali ke 48.
    assert!((imp.cues[0].style.size - 72.0 / 720.0).abs() < 1e-4, "fs+5 harus jadi 72/720, dapat {}", imp.cues[0].style.size);
    assert!((imp.cues[1].style.size - 9.6 / 720.0).abs() < 1e-4, "fs-8 harus jadi 9.6/720, dapat {}", imp.cues[1].style.size);
    assert!((imp.cues[2].style.size - 48.0 / 720.0).abs() < 1e-4, "fs-10 harus kembali ke 48/720, dapat {}", imp.cues[2].style.size);

    // 2. \an5\move(256,180,1024,540) -> titik tengah di (256/1280 - 0.5, 180/720 - 0.5) = (-0.3, -0.25).
    assert!((imp.cues[3].x - (-0.3)).abs() < 1e-3, "\\move harus di x awal -0.3, dapat {}", imp.cues[3].x);
    assert!((imp.cues[3].y - (-0.25)).abs() < 1e-3, "\\move harus di y awal -0.25, dapat {}", imp.cues[3].y);

    // 3. \1a&HFF& dan PrimaryColour &HFFFFFFFF tidak menghilangkan seluruh klip (opacity tetap 1.0) dan dilaporkan.
    assert!((imp.cues[4].opacity - 1.0).abs() < 1e-4, "\\1a tidak boleh menyembunyikan seluruh baris");
    assert!((imp.cues[5].opacity - 1.0).abs() < 1e-4, "PrimaryColour alpha FF tidak boleh menyembunyikan seluruh baris");

    // 4. Semua tag/properti yang diabaikan muncul di unsupported.
    for expected in ["\\move", "\\1a", "\\4c", "WrapStyle", "Effect", "ScaleX/ScaleY", "Angle", "Underline", "StrikeOut", "BorderStyle", "PrimaryColour (alpha)"] {
        assert!(imp.unsupported.iter().any(|u| u == expected), "peringatan {expected} harus ada di {:?}", imp.unsupported);
    }

    // Kolom Effect berisi `fx` (karaoke Aegisub) tidak boleh memicu peringatan Effect.
    let fx_only = "\
[Script Info]
PlayResX: 1280
PlayResY: 720
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,fx,Baris karaoke biasa
";
    let imp_fx = read_ass(fx_only, (1920, 1080)).unwrap();
    assert!(!imp_fx.unsupported.iter().any(|u| u == "Effect"), "Effect=fx tidak boleh memicu peringatan: {:?}", imp_fx.unsupported);

    // 5. Nama font beda huruf besar/kecil dinormalisasi ke nama persis di families().
    assert_eq!(imp.cues[0].style.font, sample_font);
}
