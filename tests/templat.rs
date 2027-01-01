//! Tes fitur Templat gaya CapCut: templat bawaan, isi slot, dan simpan/muat templat kustom.
use cancut::model::*;
use cancut::store;
use cancut::templat::*;
use std::collections::HashMap;

fn fake_media(path: &str, kind: MediaKind, secs: f64) -> Media {
    Media {
        id: 0,
        path: path.into(),
        name: path.into(),
        kind,
        duration: ticks(secs),
        width: 1080,
        height: 1920,
        fps: 30.0,
        has_audio: kind != MediaKind::Image,
        hdr: false,
        size: 1024,
        mtime: 1,
        credit: String::new(),
    }
}

#[test]
fn templat_bawaan_valid_dan_siap_pakai() {
    let all = builtins();
    assert!(all.len() >= 6);
    for tpl in &all {
        assert!(valid_template_id(&tpl.id));
        assert!(tpl.builtin);
        assert!(!tpl.slots.is_empty());
        assert!(tpl.total_duration() > 0);

        let files = vec![
            fake_media("/tmp/video_a.mp4", MediaKind::Video, 5.0),
            fake_media("/tmp/video_b.mp4", MediaKind::Video, 0.8),
        ];
        let mut overrides = HashMap::new();
        for ts in &tpl.texts {
            overrides.insert(ts.clip_id, format!("Judul Uji {}", tpl.id));
        }
        let proj = tpl.instantiate("proyek-uji", "Hasil Templat", &files, &overrides).unwrap();
        assert_eq!(proj.id, "proyek-uji");
        assert_eq!(proj.name, "Hasil Templat");
        assert!(proj.media.iter().all(|m| !m.path.starts_with("slot://")));
        assert!(proj.media.len() <= 2);

        let main = proj.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap();
        assert_eq!(main.clips.len(), tpl.slots.len());
        let mut cursor = 0;
        for c in &main.clips {
            assert_eq!(c.start, cursor);
            let dur = c.duration();
            assert!(c.fade_in <= dur && c.fade_out <= dur);
            if let Some(tr) = c.transition {
                assert!(tr.duration <= dur);
            }
            cursor = c.end();
        }
        for ts in &tpl.texts {
            assert_eq!(proj.clip(ts.clip_id).unwrap().text().unwrap().text, format!("Judul Uji {}", tpl.id));
        }
    }
}

#[test]
fn templat_dari_proyek_simpan_muat_hapus() {
    let dir = std::env::temp_dir().join(format!("cancut-tpl-test-{}", store::new_id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ts = TemplateStore::new(&dir);

    let mut p = Project::new("proj-asal", "Proyek Asal");
    p.ratio = Ratio::Tall;
    let m1 = p.new_id();
    p.media.push(Media { id: m1, ..fake_media("/rahasia/lokal/a.mp4", MediaKind::Video, 6.0) });
    let m2 = p.new_id();
    p.media.push(Media { id: m2, ..fake_media("/rahasia/lokal/b.jpg", MediaKind::Image, 5.0) });
    let vt = p.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().id;
    let c1 = p.new_id();
    let mut clip1 = Clip::new(c1, Content::Media(m1), 0, 0, ticks(2.0));
    clip1.filter = Some(Filter { name: "sinema".into(), amount: 0.9 });
    let c2 = p.new_id();
    let mut clip2 = Clip::new(c2, Content::Media(m2), ticks(2.0), 0, ticks(3.0));
    clip2.transition = Some(Transition { kind: TransitionKind::Dissolve, duration: ticks(0.5) });
    p.track_mut(vt).unwrap().clips.extend([clip1, clip2]);
    let tt = p.add_track(TrackKind::Text);
    let tc = p.new_id();
    p.track_mut(tt).unwrap().clips.push(Clip::new(tc, Content::Text(TextStyle { text: "Halo".into(), ..Default::default() }), 0, 0, ticks(2.0)));

    let tpl = Template::from_project(&p, "Gaya Kustom", TemplateCategory::Kustom, "Templat uji").unwrap();
    assert_eq!(tpl.slots.len(), 2);
    assert_eq!(tpl.texts.len(), 1);
    assert!(tpl.project.media.iter().all(|m| !m.path.contains("rahasia")));

    ts.save(&tpl).unwrap();
    let loaded = ts.load(&tpl.id).unwrap();
    assert_eq!(loaded.name, "Gaya Kustom");
    assert!(ts.list_all().iter().any(|t| t.id == tpl.id));
    assert!(ts.load("../../etc/passwd").is_err());
    assert!(ts.delete("../bahaya").is_err());

    ts.delete(&tpl.id).unwrap();
    assert!(ts.load(&tpl.id).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
