<div align="center">

<a href="https://github.com/thumanggors/cancut/releases/latest"><img src="docs/gambar/logo-cancut.png" width="200" alt="Logo CanCut"></a>

# CanCut

**Editor video gratis dan open source untuk Windows dan Android, ditulis dengan Rust.**<br>
Tanpa watermark. Tanpa wajib punya akun. File Anda tetap di perangkat.

[📦 Unduh](#-unduh) • [⚡ Sorotan](#-sorotan) • [✨ Galeri](#-galeri) • [📋 Fitur](#-fitur) • [🧵 Cara kerja](#-cara-kerja) • [❓ Tanya jawab](#-tanya-jawab) • [💬 Discord](https://discord.gg/YfVKhVfu3c) • [💖 Donasi](https://thumanggors.github.io/cancut/donate/)

<a href="https://github.com/search?q=topic%3Aindonesia+language%3ARust&amp;type=repositories&amp;s=stars&amp;o=desc"><img src="https://raw.githubusercontent.com/thumanggors/cancut/lencana/indonesia.svg" height="60" alt="Peringkat bintang di antara proyek Rust pada topik GitHub indonesia"></a> <a href="https://github.com/search?q=topic%3Avideo-editor+language%3ARust&amp;type=repositories&amp;s=stars&amp;o=desc"><img src="https://raw.githubusercontent.com/thumanggors/cancut/lencana/video-editor.svg" height="60" alt="Peringkat bintang di antara proyek Rust pada topik GitHub video-editor"></a> <a href="https://github.com/thumanggors?tab=achievements"><img src="docs/gambar/starstruck.svg" height="60" alt="Prestasi GitHub: Starstruck x3"></a>

<a href="https://github.com/thumanggors/cancut/releases/latest"><img src="https://img.shields.io/github/v/release/thumanggors/cancut?label=release&color=5865F2" alt="release"></a> <a href="https://github.com/thumanggors/cancut/releases"><img src="https://img.shields.io/github/downloads/thumanggors/cancut/total?label=downloads&color=2EA44F" alt="downloads"></a> <a href="https://github.com/thumanggors/cancut/stargazers"><img src="https://img.shields.io/github/stars/thumanggors/cancut?label=stars&style=flat&color=E3B341&logo=github&logoColor=white" alt="stars"></a> <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/rust-2024_edition-F46623?&logo=rust&logoColor=white" alt="rust"></a> <a href="https://github.com/emilk/egui"><img src="https://img.shields.io/badge/ui-egui_%2F_wgpu-E83E8C?" alt="egui and wgpu"></a> <a href="https://github.com/thumanggors/cancut/releases/latest"><img src="https://img.shields.io/badge/platform-Windows_%7C_Android-0969DA?" alt="Windows and Android"></a> <a href="LICENSE"><img src="https://img.shields.io/github/license/thumanggors/cancut?label=license&color=D73A49" alt="license"></a> <a href="https://github.com/thumanggors/cancut/forks"><img src="https://img.shields.io/github/forks/thumanggors/cancut?label=forks&style=flat&color=8250DF&logo=github&logoColor=white" alt="forks"></a> <a href="https://github.com/thumanggors/cancut/issues"><img src="https://img.shields.io/github/issues/thumanggors/cancut?label=issues&color=BF8700" alt="issues"></a> <a href="https://github.com/thumanggors/cancut/pulls"><img src="https://img.shields.io/github/issues-pr/thumanggors/cancut?label=pull%20requests&color=1F883D" alt="pull requests"></a> <a href="https://github.com/thumanggors/cancut/commits/main"><img src="https://img.shields.io/github/last-commit/thumanggors/cancut?label=updated&color=0E8A9A" alt="last update"></a> <a href="https://ffmpeg.org"><img src="https://img.shields.io/badge/media-FFmpeg-007808?&logo=ffmpeg&logoColor=white" alt="FFmpeg"></a> <a href="https://github.com/ggml-org/whisper.cpp"><img src="https://img.shields.io/badge/speech-whisper.cpp-6E40C9?" alt="whisper.cpp"></a> <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/PRs-welcome-FF6B4A?" alt="PRs welcome"></a> <a href="https://discord.gg/YfVKhVfu3c"><img src="https://img.shields.io/badge/discord-join-5865F2?&logo=discord&logoColor=white" alt="discord"></a> <a href="https://github.com/thumanggors/cancut/actions/workflows/rilis.yml"><img src="https://img.shields.io/github/actions/workflow/status/thumanggors/cancut/rilis.yml?branch=main&label=build" alt="build"></a>

<a href="https://github.com/thumanggors/cancut/releases/latest"><img src="docs/gambar/unduh-windows.png" width="300" alt="Unduh untuk Windows"></a>&nbsp;&nbsp;<a href="https://github.com/thumanggors/cancut/releases/latest"><img src="docs/gambar/unduh-android.png" width="300" alt="Unduh untuk Android"></a>

<a href="https://discord.gg/YfVKhVfu3c"><img src="docs/gambar/gabung-discord.png" width="300" alt="Gabung di Discord"></a>&nbsp;&nbsp;<a href="https://thumanggors.github.io/cancut/donate/"><img src="docs/gambar/donasi.png" width="300" alt="Donasi untuk CanCut"></a>

[English](README.md) • Bahasa Indonesia

</div>

<img src="docs/gambar/pita.png" width="100%" alt="">

## ⚡ Sorotan

<img src="docs/gambar/demo-agent.gif" width="100%" alt="Agent AI CanCut memasang keyframe, transisi, dan teks di timeline dengan kursornya sendiri">

Tulis keinginan Anda, lalu lihat Agent AI mengedit. Di proyek sungguhan ini, ia menyusun 58 foto menjadi video 3 menit, lalu menambahkan 116 keyframe, 11 transisi, dan 63 teks.

<sub>Kursor yang terlihat ada sejak [0.5.4](https://github.com/thumanggors/cancut/releases/latest). Rekaman dipercepat, dan foto serta nama disamarkan demi privasi.</sub>

<img src="docs/gambar/demo-filter.gif" width="100%" alt="Mengganti filter di CanCut saat video sedang diputar">

Ganti filter sambil videonya jalan. Pratinjau dan hasil ekspor digambar oleh mesin yang sama, jadi yang Anda lihat adalah yang Anda dapat.

<div align="center">

<img src="docs/gambar/fitur-1.png" width="49%" alt="Panel efek CanCut: 120 efek, 118 filter, dan 106 transisi">&nbsp;<img src="docs/gambar/fitur-2.png" width="49%" alt="Panel gaya subtitle: subtitle dibuat dari ucapan di perangkat Anda, dengan 52 gaya">
<img src="docs/gambar/fitur-3.png" width="49%" alt="Panel Agent AI: tulis ide video, lalu AI menyusunnya">&nbsp;<img src="docs/gambar/fitur-4.png" width="49%" alt="Panel musik: 72 musik dan 71 efek suara buatan sendiri">

</div>

- 🔒 **File Anda tetap di perangkat.** Subtitle otomatis, hapus latar, dan bingkai otomatis diproses di komputer atau HP Anda sendiri.
- 🚫 **Tidak ada watermark, tidak wajib masuk.** Semua fitur edit bisa dipakai tanpa akun.
- 🤖 **AI pilihan Anda sendiri.** Claude, OpenAI, Gemini, OpenRouter, atau server lokal. Anda menentukan data apa yang boleh dikirim.
- 🦀 **Satu basis kode Rust** untuk Windows dan Android.

## ✨ Galeri

| Beranda | Teks dan caption bergerak |
|:---:|:---:|
| <img src="docs/gambar/layar-beranda.png" width="100%" alt="Beranda"> | <img src="docs/gambar/layar-teks.png" width="100%" alt="Teks dan caption bergerak"> |
| **Roda warna** | **Agent AI** |
| <img src="docs/gambar/layar-warna.png" width="100%" alt="Roda warna"> | <img src="docs/gambar/layar-agent.png" width="100%" alt="Agent AI"> |

| Beranda | Timeline | Efek | Lab AI |
|:---:|:---:|:---:|:---:|
| <img src="docs/gambar/hp-beranda.png" width="100%" alt="Beranda"> | <img src="docs/gambar/hp-timeline.png" width="100%" alt="Timeline"> | <img src="docs/gambar/hp-efek.png" width="100%" alt="Efek"> | <img src="docs/gambar/lab-ai-android.png" width="100%" alt="Lab AI"> |

<img src="docs/gambar/pita.png" width="100%" alt="">

## 📦 Unduh

| Perangkat | File | Kebutuhan |
|---|---|---|
| 🪟 Windows | [Installer `.exe`](https://github.com/thumanggors/cancut/releases/latest) | Windows 64-bit |
| 🤖 Android | [`.apk`](https://github.com/thumanggors/cancut/releases/latest) | Android 10 ke atas, 64-bit (arm64). HP 32-bit belum didukung |

1. Pasang, lalu buka CanCut.
2. Tekan **Buat proyek** (di HP: **Video baru**), lalu masukkan video.
3. Potong di timeline, lalu tekan **Ekspor**.

**Tidak bisa dibuka?** Buka sekali lagi: CanCut akan mencoba jalur grafis lain. Kalau masih tertutup, [buat laporan](https://github.com/thumanggors/cancut/issues) dengan tipe perangkat dan versi Windows atau Android Anda, atau tanya di [Discord](https://discord.gg/YfVKhVfu3c).

## 📋 Fitur

| | |
|---|---|
| ✂️ **Edit** | Timeline banyak trek, kurva kecepatan, keyframe dengan kurva gerak bebas, lacak objek, edit video lewat teks, warna aksen pilihan sendiri |
| 🎨 **Tampilan** | 120 efek, 118 filter, 106 transisi, roda warna, HSL, kurva, LUT `.cube`, serta mode lanjutan dengan roda Lift, Gamma, Gain, dan Offset, node, histogram, waveform, vectorscope, dan parade |
| 💬 **Subtitle** | Ucapan jadi teks di perangkat Anda, 52 gaya, impor dan simpan SRT, ambil subtitle teks dari file MKV |
| 🧍 **Orang** | Hapus latar tanpa layar hijau, retouch wajah, bingkai otomatis |
| 🎵 **Suara** | 72 musik, 71 efek suara, rekam suara, teks jadi suara dengan suara perangkat atau Gemini (API key Anda sendiri) |
| 🤖 **Agent AI** | Tulis ide videonya, lalu AI pilihan Anda menyusun potongan awal, atau beri perintah langsung dan lihat agent mengerjakannya di timeline |
| 🔌 **Server MCP** | AI di luar CanCut, misalnya Claude Code, bisa mengedit proyek yang terbuka lewat jaringan lokal. [Cara memakai](docs/MCP.md) |
| 📤 **Ekspor** | 480p sampai 8K, MP4 atau MOV, H.264 atau HEVC. Tanpa watermark, dan outro CanCut hanya muncul bila Anda menyalakannya |

**Yang belum ada:** versi resmi macOS, Linux, dan iOS (usulan untuk [macOS](https://github.com/thumanggors/cancut/pull/6) dan [Linux](https://github.com/thumanggors/cancut/pull/23) sudah masuk), tampilan dalam bahasa lain, login Google dan sinkronisasi cloud di rilis resmi, kerja tim, serta pembuatan gambar atau video dengan AI.

## 🧵 Cara kerja

Antarmukanya memakai [egui](https://github.com/emilk/egui). Efek, filter, dan transisi digambar GPU lewat [wgpu](https://wgpu.rs), dengan compositor yang sama untuk pratinjau dan ekspor. FFmpeg membaca dan menulis video sebagai program terpisah, dan whisper.cpp mengubah ucapan menjadi teks. Rinciannya ada di [catatan pengembangan](docs/PENGEMBANGAN.md).

## ❓ Tanya jawab

<details>
<summary><b>Benar-benar gratis?</b></summary>

<br>

Ya. Kodenya open source dengan lisensi GPL-3.0, dan hasil ekspor tidak diberi watermark.

</details>

<details>
<summary><b>Apakah video saya diunggah?</b></summary>

<br>

Tidak. Edit dan ekspor berjalan di perangkat Anda. Agent AI tidak wajib dipakai, dan hanya mengirim data yang Anda izinkan ke layanan pilihan Anda. Bila Anda memilih suara Gemini di Teks jadi suara, teks yang dibacakan dikirim ke Google.

</details>

<details>
<summary><b>Kenapa muncul peringatan saat memasang?</b></summary>

<br>

Installer Windows belum memakai sertifikat penerbit, jadi SmartScreen bisa menampilkan peringatan. Android meminta izin karena aplikasinya dipasang dari luar Play Store. Unduh CanCut hanya dari halaman ini.

</details>

<details>
<summary><b>Apakah terkait dengan CapCut?</b></summary>

<br>

Tidak. CanCut adalah proyek independen dan tidak terkait dengan CapCut atau ByteDance.

</details>

## 💬 Komunitas

Tanya, usul fitur, dan pamer hasil edit di [Discord](https://discord.gg/YfVKhVfu3c). Laporan bug dan pull request diterima di GitHub; mulai dari [CONTRIBUTING.md](CONTRIBUTING.md).

## 💖 Dukung CanCut

CanCut gratis, tanpa iklan dan tanpa versi berbayar. Kalau membantu Anda, donasi ikut membiayai pengembangannya, dan bintang membantu orang lain menemukannya.

<a href="https://thumanggors.github.io/cancut/donate/"><img src="docs/gambar/donasi.png" width="300" alt="Donasi untuk CanCut"></a>

<a href="https://star-history.com/#thumanggors/cancut&Date"><img src="https://api.star-history.com/svg?repos=thumanggors/cancut&type=Date" width="620" alt="Riwayat bintang CanCut"></a>

<img src="docs/gambar/pita.png" width="100%" alt="">

Kode CanCut berlisensi [GPL-3.0](LICENSE), © 2026 Vexana Digital. Anda boleh memakai, mengubah, dan membagikannya; versi ubahan yang dibagikan harus tetap open source dengan lisensi yang sama. Versi 0.5.2 dan sebelumnya dirilis dengan lisensi MIT. Komponen lain memakai lisensinya masing-masing, termasuk FFmpeg (GPL); daftarnya ada di [LISENSI.md](LISENSI.md).
