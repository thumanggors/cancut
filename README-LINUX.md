# CanCut Linux (port tidak resmi)

Port Linux tidak resmi dari [CanCut](https://github.com/thumanggors/cancut) v0.5.3,
editor video open source berbahasa Indonesia. Upstream resmi hanya merilis
Windows dan Android; branch `linux-port` ini menambahkan lapisan sistem Linux
supaya CanCut bisa dibuild dan dijalankan di Linux x86_64.

## Yang ditambahkan

- `src/sistem/linux.rs` — implementasi Linux untuk folder data/cache/video,
  dialog file (rfd/XDG portal), font sistem, pipa proses, ruang disk bebas,
  buka browser/folder (`xdg-open`), dan penyimpanan API key di
  `~/.local/share/CanCut/secrets/` dengan izin file `0600`.
- Fitur jendela X11 dan Wayland diaktifkan pada eframe.
- Dependensi Linux: `rfd` dan `libc`.

## Build

Butuh Rust stable, FFmpeg, dan library sistem:

```bash
sudo apt install ffmpeg libasound2-dev libfontconfig1-dev \
  libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libx11-dev
cargo build --release
./target/release/cancut
```

Sudah diuji build dan jalan di Ubuntu 24.04 x86_64 (termasuk di layar
virtual Xvfb; tanpa kartu suara, preview audio tidak bunyi tetapi edit dan
ekspor tetap berjalan).

## Batasan yang diketahui

- Suara pembaca (TTS) Linux belum tersedia; daftar suara kosong.
- Pembaruan otomatis belum tersedia di Linux.
- API key disimpan sebagai file `0600`, belum memakai Secret Service/keyring.
- Dialog file bergantung pada XDG desktop portal.

## Lisensi

GPL-3.0, sama seperti upstream. CanCut adalah proyek independen dan tidak
terkait dengan CapCut atau ByteDance.
