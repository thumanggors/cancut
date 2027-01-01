//! Tes regresi untuk perbaikan bug inti, store, keyframe, dan GPU compositor.
use cancut::commands::*;
use cancut::model::*;
use cancut::store::{self, Store};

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
fn regresi_bug_speed_kosong_dan_nan() {
    let empty_ramp = Speed::Ramp(vec![]);
    assert!(empty_ramp.time_at(1000.0, 2000.0).is_finite());
    assert!(empty_ramp.src_at(1000.0, 2000.0).is_finite());

    let zero = Speed::Constant(0.0);
    assert!(zero.time_at(1000.0, 2000.0).is_finite());
    assert!(zero.src_at(1000.0, 2000.0).is_finite());

    let nan = Speed::Constant(f64::NAN);
    assert!(nan.time_at(1000.0, 2000.0).is_finite());
    assert!(nan.src_at(1000.0, 2000.0).is_finite());
}

#[test]
fn regresi_bug_path_traversal_store() {
    assert!(!store::valid_id("../../etc/passwd"));
    assert!(!store::valid_id("a/b"));
    assert!(!store::valid_id(""));
    assert!(store::valid_id("proyek-123_abc"));

    let dir = std::env::temp_dir().join(format!("cancut-store-test-{}", store::new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bad = Project::new("../../bahaya", "Bahaya");
    let bad_path = dir.join("bad.json");
    std::fs::write(&bad_path, serde_json::to_vec(&bad).unwrap()).unwrap();
    assert!(store::load_file(&bad_path).is_err());

    let lock_count = || std::fs::read_dir(dir.join("sessions")).unwrap().flatten().count();
    {
        let mut s = Store::new(dir.clone()).unwrap();
        s.begin_session("proyek-aman").unwrap();
        assert_eq!(lock_count(), 1);
        s.end_session();
    }
    assert_eq!(lock_count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn regresi_bug_merge_clips_keyframe_tetap_terurut() {
    let mut e = Editor::new(Project::new("uji-kf", "Uji KF"));
    let m = e.apply(&Command::AddMedia { media: fake_media("v.mp4", MediaKind::Video, 10.0) }, &NoServices).unwrap()["media"].as_u64().unwrap();
    let c = e.apply(&Command::AddClip { media: m, track: None, start: Some(0.0), src_in: Some(0.0), src_out: Some(10.0) }, &NoServices).unwrap()["clip"].as_u64().unwrap();

    e.apply(
        &Command::SetKeys { clip: c, prop: Prop::Scale, keys: vec![(0.0, 1.0), (3.0, 1.5), (8.0, 2.0)], ease: Ease::Linear },
        &NoServices,
    )
    .unwrap();
    let split = e.apply(&Command::SplitClip { clip: Some(c), at: 5.0 }, &NoServices).unwrap();
    let right = split["new_clips"][0].as_u64().unwrap();
    e.apply(&Command::MergeClips { clips: vec![c, right] }, &NoServices).unwrap();

    let merged = e.project().clip(c).unwrap();
    let keys = &merged.keys[&Prop::Scale];
    assert!(keys.windows(2).all(|w| w[0].t < w[1].t), "Keyframe tidak terurut atau duplikat: {keys:?}");
    let v8 = eval_keys(keys, ticks(8.0)).unwrap();
    assert!((v8 - 2.0).abs() < 1e-4, "Nilai keyframe di 8s rusak: {v8}");
}
