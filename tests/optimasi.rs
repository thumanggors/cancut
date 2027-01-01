//! Tes verifikasi optimasi eval_keys dan sintesis musik.
use cancut::model::*;
use std::time::Instant;

#[test]
fn optimasi_eval_keys_binary_search_dan_musik_cepat() {
    let keys: Vec<Key> = (0..1000).map(|i| Key { t: i * 1000, v: i as f32, ease: Ease::Linear }).collect();
    let t0 = Instant::now();
    let mut acc = 0.0f32;
    for i in 0..50_000 {
        acc += eval_keys(&keys, (i * 19) % 1_000_000).unwrap();
    }
    assert!(acc > 0.0);
    assert!(t0.elapsed().as_secs_f64() < 1.0, "eval_keys terlalu lambat");

    let song = cancut::musik::Song::all()[0];
    let samples = song.render();
    assert!(!samples.is_empty());
    assert!(samples.iter().all(|s| s[0].is_finite() && s[1].is_finite()));
}
