<div align="center">

<img src="assets/logo.png" width="96" alt="Logo CanCut">

# CanCut

**Editor video gratis dan open source untuk Windows, Android, dan Linux (port komunitas di fork ini), berbahasa Indonesia. Ekspor tanpa watermark, tanpa wajib punya akun.**

[![Rilis](https://img.shields.io/github/v/release/thumanggors/cancut?label=rilis)](https://github.com/thumanggors/cancut/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/thumanggors/cancut/rilis.yml?branch=main&label=build)](https://github.com/thumanggors/cancut/actions/workflows/rilis.yml)
[![Lisensi MIT](https://img.shields.io/github/license/thumanggors/cancut?label=lisensi)](LICENSE)

[**Website download**](https://dimashieron.github.io/cancut/) · [**Unduh Linux .deb 0.5.2-9**](https://github.com/dimashieron/cancut/releases/download/v0.5.2-9/cancut_0.5.2-9_amd64.deb) · [Unduh Windows dan Android](https://github.com/thumanggors/cancut/releases/latest) · [Panduan Linux](docs/LINUX.md) · [English](README.en.md)

<img src="docs/gambar/demo-filter.gif" width="860" alt="Mengganti filter di CanCut saat video sedang diputar">

</div>

Ya, namanya memang cancut. Logonya juga.

## Fork Linux

Port komunitas buat Debian, Ubuntu, dan Zorin. Download paling enak lewat [website](https://dimashieron.github.io/cancut/), atau langsung [CanCut Linux 0.5.2-9 (.deb)](https://github.com/dimashieron/cancut/releases/download/v0.5.2-9/cancut_0.5.2-9_amd64.deb). Pasang dengan `sudo apt install ./cancut_0.5.2-9_amd64.deb`, lalu buka CanCut dari menu aplikasi. Update tinggal pasang `.deb` terbaru menimpa versi lama.

Fitur yang ditambah di fork Linux:

- Drag n drop file media langsung ke timeline.
- Pengaturan shortcut yang bisa diganti, dengan default ala CapCut: **C** cut, **D** hapus, **B** mode pisau, **A** mode pilih, **I/O** awal/akhir blok.
- Satu bar atas: menu, proyek, tema, pengaturan, Ekspor, dan tombol jendela jadi satu.
- Tema gelap/terang/ikuti sistem plus 8 warna aksen.
- Blok sequence langsung seret cursor di timeline, kotak hilang setelah mouse dilepas, klik area kosong langsung deselect.
- Warna tiap klip video, audio, dan grup bisa diganti lewat **klik kanan → Ganti warna**, jadi tiap potongan gampang dibedain.

![Editor CanCut Linux dengan timeline](docs/gambar/linux-editor.svg)

![Warna per klip di timeline CanCut Linux](docs/gambar/linux-warna-per-klip.svg)

| Pengaturan shortcut | Tema aksen pink |
|---|---|
| ![Pengaturan shortcut CanCut Linux](docs/gambar/linux-shortcut.svg) | ![Pengaturan tema aksen pink CanCut Linux](docs/gambar/linux-tema-pink.svg) |

## Kenapa CanCut

- **File Anda tetap di perangkat.** Subtitle otomatis, hapus latar, dan bingkai otomatis diproses di komputer atau HP Anda sendiri.
- **Tidak ada watermark dan tidak wajib masuk.** Semua fitur edit bisa dipakai tanpa akun.
- **AI pilihan Anda sendiri.** Agent AI bisa memakai Claude, OpenAI, Gemini, OpenRouter, atau server lokal. Anda menentukan data apa yang boleh dikirim.
- **Kodenya terbuka.** Ditulis dengan Rust, dan satu basis kode dipakai untuk Windows dan Android.

## Isinya

<img src="docs/gambar/pustaka.png" alt="Panel efek, transisi, filter, dan gaya subtitle">

| | |
|---|---|
| **Pustaka** | 120 efek, 118 filter, 106 transisi, 52 gaya caption |
| **Suara** | 72 musik dan 71 efek suara yang dibuat dari kode, rekam suara, teks jadi suara |
| **Subtitle** | Otomatis dari ucapan, impor dan simpan SRT, edit video lewat teks |
| **Gambar** | Hapus latar, retouch wajah, lacak objek, kurva kecepatan, keyframe |
| **Ekspor** | 480p sampai 8K, MP4 atau MOV, H.264 atau HEVC |

<table>
<tr>
<td width="74%"><img src="docs/gambar/beranda-windows.png" alt="Beranda CanCut di Windows"></td>
<td width="26%"><img src="docs/gambar/lab-ai-android.png" alt="Lab AI di CanCut Android"></td>
</tr>
</table>

## Mulai dalam 60 detik

1. Unduh dari [halaman rilis](https://github.com/thumanggors/cancut/releases/latest): file `.exe` untuk Windows, atau `.apk` untuk HP Android 10 ke atas (arm64).
2. Pasang, buka, lalu tekan **Buat proyek** (di HP: **Video baru**).
3. Masukkan video, potong di timeline, lalu tekan **Ekspor**.

Installer Windows belum memakai sertifikat penerbit, jadi SmartScreen bisa menampilkan peringatan. Android akan meminta izin memasang aplikasi dari luar Play Store. Subtitle otomatis mengunduh model suara saat pertama kali dipakai.

## Yang belum ada

- Versi macOS dan iOS. Linux tersedia sebagai port komunitas di fork ini; lihat [docs/LINUX.md](docs/LINUX.md).
- Tampilan dalam bahasa selain Indonesia.
- Login Google dan sinkronisasi cloud belum aktif di rilis resmi.
- Kerja tim dalam satu proyek, pustaka templat online, dan pembuatan gambar atau video dengan AI.

## Cara kerjanya

Antarmukanya memakai [egui](https://github.com/emilk/egui). Efek, filter, dan transisi digambar GPU lewat wgpu, dengan compositor yang sama untuk pratinjau dan ekspor. FFmpeg membaca dan menulis video sebagai program terpisah, dan whisper.cpp mengubah ucapan menjadi teks.

Rincian kode, tes, dan cara membuat rilis ada di [catatan pengembangan](docs/PENGEMBANGAN.md).

## Ikut membantu

Laporan bug, ide, dan pull request diterima. Mulai dari [CONTRIBUTING.md](CONTRIBUTING.md).

## Lisensi

Kode CanCut berlisensi [MIT](LICENSE), © 2026 Vexana Digital. Komponen lain memakai lisensinya masing-masing, termasuk FFmpeg (GPL); daftarnya ada di [LISENSI.md](LISENSI.md).

CanCut adalah proyek independen dan tidak terkait dengan CapCut atau ByteDance.
