<div align="center">

<a href="https://github.com/thumanggors/cancut/releases/latest"><img src="docs/gambar/logo-cancut.png" width="200" alt="CanCut logo"></a>

# CanCut

**A free, open-source video editor for Windows and Android, written in Rust.**<br>
No watermark. No account needed. Your files stay on your device.

[📦 Download](#-download) • [⚡ Highlights](#-highlights) • [✨ Showcase](#-showcase) • [📋 Features](#-features) • [🧵 How it works](#-how-it-works) • [❓ FAQ](#-faq) • [💬 Discord](https://discord.gg/YfVKhVfu3c) • [💖 Donate](https://thumanggors.github.io/cancut/donate/)

<a href="https://github.com/search?q=topic%3Aindonesia+language%3ARust&amp;type=repositories&amp;s=stars&amp;o=desc"><img src="https://raw.githubusercontent.com/thumanggors/cancut/lencana/indonesia.svg" height="60" alt="Rank by stars among Rust projects in the GitHub topic indonesia"></a> <a href="https://github.com/search?q=topic%3Avideo-editor+language%3ARust&amp;type=repositories&amp;s=stars&amp;o=desc"><img src="https://raw.githubusercontent.com/thumanggors/cancut/lencana/video-editor.svg" height="60" alt="Rank by stars among Rust projects in the GitHub topic video-editor"></a> <a href="https://github.com/thumanggors?tab=achievements"><img src="docs/gambar/starstruck.svg" height="60" alt="GitHub achievement: Starstruck x3"></a>

<a href="https://github.com/thumanggors/cancut/releases/latest"><img src="https://img.shields.io/github/v/release/thumanggors/cancut?label=release&color=5865F2" alt="release"></a> <a href="https://github.com/thumanggors/cancut/releases"><img src="https://img.shields.io/github/downloads/thumanggors/cancut/total?label=downloads&color=2EA44F" alt="downloads"></a> <a href="https://github.com/thumanggors/cancut/stargazers"><img src="https://img.shields.io/github/stars/thumanggors/cancut?label=stars&style=flat&color=E3B341&logo=github&logoColor=white" alt="stars"></a> <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/rust-2024_edition-F46623?&logo=rust&logoColor=white" alt="rust"></a> <a href="https://github.com/emilk/egui"><img src="https://img.shields.io/badge/ui-egui_%2F_wgpu-E83E8C?" alt="egui and wgpu"></a> <a href="https://github.com/thumanggors/cancut/releases/latest"><img src="https://img.shields.io/badge/platform-Windows_%7C_Android-0969DA?" alt="Windows and Android"></a> <a href="LICENSE"><img src="https://img.shields.io/github/license/thumanggors/cancut?label=license&color=D73A49" alt="license"></a> <a href="https://github.com/thumanggors/cancut/forks"><img src="https://img.shields.io/github/forks/thumanggors/cancut?label=forks&style=flat&color=8250DF&logo=github&logoColor=white" alt="forks"></a> <a href="https://github.com/thumanggors/cancut/issues"><img src="https://img.shields.io/github/issues/thumanggors/cancut?label=issues&color=BF8700" alt="issues"></a> <a href="https://github.com/thumanggors/cancut/pulls"><img src="https://img.shields.io/github/issues-pr/thumanggors/cancut?label=pull%20requests&color=1F883D" alt="pull requests"></a> <a href="https://github.com/thumanggors/cancut/commits/main"><img src="https://img.shields.io/github/last-commit/thumanggors/cancut?label=updated&color=0E8A9A" alt="last update"></a> <a href="https://ffmpeg.org"><img src="https://img.shields.io/badge/media-FFmpeg-007808?&logo=ffmpeg&logoColor=white" alt="FFmpeg"></a> <a href="https://github.com/ggml-org/whisper.cpp"><img src="https://img.shields.io/badge/speech-whisper.cpp-6E40C9?" alt="whisper.cpp"></a> <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/PRs-welcome-FF6B4A?" alt="PRs welcome"></a> <a href="https://discord.gg/YfVKhVfu3c"><img src="https://img.shields.io/badge/discord-join-5865F2?&logo=discord&logoColor=white" alt="discord"></a> <a href="https://github.com/thumanggors/cancut/actions/workflows/rilis.yml"><img src="https://img.shields.io/github/actions/workflow/status/thumanggors/cancut/rilis.yml?branch=main&label=build" alt="build"></a>

<a href="https://github.com/thumanggors/cancut/releases/latest"><img src="docs/gambar/download-windows.png" width="300" alt="Download for Windows"></a>&nbsp;&nbsp;<a href="https://github.com/thumanggors/cancut/releases/latest"><img src="docs/gambar/download-android.png" width="300" alt="Download for Android"></a>

<a href="https://discord.gg/YfVKhVfu3c"><img src="docs/gambar/join-discord.png" width="300" alt="Join us on Discord"></a>&nbsp;&nbsp;<a href="https://thumanggors.github.io/cancut/donate/"><img src="docs/gambar/donate.png" width="300" alt="Donate to CanCut"></a>

English • [Bahasa Indonesia](README.id.md)

</div>

<img src="docs/gambar/pita.png" width="100%" alt="">

## ⚡ Highlights

<img src="docs/gambar/demo-agent.gif" width="100%" alt="The CanCut AI agent adding keyframes, transitions and text on the timeline with its own cursor">

Tell the AI agent what you want and watch it edit. In this real project it arranged 58 photos into a 3-minute video, then added 116 keyframes, 11 transitions and 63 text clips.

<sub>The visible cursor is in [0.5.4 and later](https://github.com/thumanggors/cancut/releases/latest). The recording is sped up, and the photos and names are blurred for privacy.</sub>

<img src="docs/gambar/demo-filter.gif" width="100%" alt="Switching filters in CanCut while the video plays">

Swap filters while the video plays. The preview and the export are drawn by the same engine, so what you see is what you get.

<div align="center">

<img src="docs/gambar/feature-1.png" width="49%" alt="Effects panel: 120 effects, 118 filters and 106 transitions">&nbsp;<img src="docs/gambar/feature-2.png" width="49%" alt="Caption styles: subtitles are made from speech on your device, with 52 styles">
<img src="docs/gambar/feature-3.png" width="49%" alt="AI agent panel: write the idea and the AI assembles the video">&nbsp;<img src="docs/gambar/feature-4.png" width="49%" alt="Music panel: 72 tracks and 71 sound effects made from code">

</div>

- 🔒 **Your files stay on your device.** Auto subtitles, background removal and auto-reframing run locally.
- 🚫 **No watermark, no sign-in.** Every editing feature works without an account.
- 🤖 **Bring your own AI.** Claude, OpenAI, Gemini, OpenRouter or a local server, and you choose what it may see.
- 🦀 **One Rust codebase** for both Windows and Android.

> [!IMPORTANT]
> The app's interface is in Indonesian only for now. Help with translation is welcome; please open an issue first.

## ✨ Showcase

| Home | Animated text and captions |
|:---:|:---:|
| <img src="docs/gambar/layar-beranda.png" width="100%" alt="Home"> | <img src="docs/gambar/layar-teks.png" width="100%" alt="Animated text and captions"> |
| **Color wheels** | **AI agent** |
| <img src="docs/gambar/layar-warna.png" width="100%" alt="Color wheels"> | <img src="docs/gambar/layar-agent.png" width="100%" alt="AI agent"> |

| Home | Timeline | Effects | AI lab |
|:---:|:---:|:---:|:---:|
| <img src="docs/gambar/hp-beranda.png" width="100%" alt="Home"> | <img src="docs/gambar/hp-timeline.png" width="100%" alt="Timeline"> | <img src="docs/gambar/hp-efek.png" width="100%" alt="Effects"> | <img src="docs/gambar/lab-ai-android.png" width="100%" alt="AI lab"> |

<img src="docs/gambar/pita.png" width="100%" alt="">

## 📦 Download

| Platform | File | Needs |
|---|---|---|
| 🪟 Windows | [`.exe` installer](https://github.com/thumanggors/cancut/releases/latest) | 64-bit Windows |
| 🤖 Android | [`.apk`](https://github.com/thumanggors/cancut/releases/latest) | Android 10 or newer, 64-bit (arm64). 32-bit phones aren't supported yet |

1. Install it and open CanCut.
2. Press **Buat proyek** (on phones: **Video baru**) and add a video.
3. Cut it on the timeline, then press **Ekspor**.

**Won't open?** Open it once more: CanCut then tries another graphics mode. If it still closes, [file a report](https://github.com/thumanggors/cancut/issues) with your device model and Windows or Android version, or ask on [Discord](https://discord.gg/YfVKhVfu3c).

## 📋 Features

| | |
|---|---|
| ✂️ **Editing** | Multi-track timeline, speed curves, keyframes with custom easing curves, object tracking, text-based editing, your own accent color |
| 🎨 **Look** | 120 effects, 118 filters, 106 transitions, color wheels, HSL, curves, `.cube` LUTs, plus an advanced mode with Lift, Gamma, Gain and Offset wheels, nodes, histogram, waveform, vectorscope and parade |
| 💬 **Subtitles** | Speech to text on your device, 52 styles, SRT import and export, text subtitles from MKV files |
| 🧍 **People** | Background removal without a green screen, face retouching, auto-reframing |
| 🎵 **Sound** | 72 tracks, 71 sound effects, voice recording, text to speech with your device's voices or Gemini (your own API key) |
| 🤖 **AI agent** | Describe the video and let the AI you chose assemble a first cut, or give it direct edits and watch it work on the timeline |
| 🔌 **MCP server** | Let an outside AI such as Claude Code edit the open project over your local network. [Setup (Indonesian)](docs/MCP.md) |
| 📤 **Export** | 480p to 8K, MP4 or MOV, H.264 or HEVC. No watermark, and an optional CanCut end card that stays off unless you turn it on |

**Not there yet:** official macOS, Linux and iOS builds (proposals for [macOS](https://github.com/thumanggors/cancut/pull/6) and [Linux](https://github.com/thumanggors/cancut/pull/23) are open), other interface languages, Google sign-in and cloud sync in the official release, team editing, and AI image or video generation.

## 🧵 How it works

The UI uses [egui](https://github.com/emilk/egui). Effects, filters and transitions are rendered on the GPU through [wgpu](https://wgpu.rs), with the same compositor for preview and export. FFmpeg runs as a separate process for decoding and encoding, and whisper.cpp handles speech recognition.

## ❓ FAQ

<details>
<summary><b>Is it really free?</b></summary>

<br>

Yes. The code is open source under GPL-3.0, and exports have no watermark.

</details>

<details>
<summary><b>Are my videos uploaded?</b></summary>

<br>

No. Editing and export run on your device. The AI agent is optional and only sends what you allow, to the service you chose. If you pick a Gemini voice for text to speech, the text to be read is sent to Google.

</details>

<details>
<summary><b>Why does Windows or Android show a warning?</b></summary>

<br>

The Windows installer has no publisher certificate yet, so SmartScreen may warn you. Android asks for permission because the app is installed from outside the Play Store. Download CanCut only from this page.

</details>

<details>
<summary><b>What does the name mean?</b></summary>

<br>

<i>Cancut</i> is an Indonesian word for underwear. It also happens to end in "cut".

</details>

<details>
<summary><b>Is it related to CapCut?</b></summary>

<br>

No. CanCut is an independent project and is not affiliated with CapCut or ByteDance.

</details>

## 💬 Community

Ask for help, suggest features and show your edits on [Discord](https://discord.gg/YfVKhVfu3c). Bug reports and pull requests are welcome on GitHub; start with [CONTRIBUTING.md](CONTRIBUTING.md).

## 💖 Support CanCut

CanCut is free, with no ads and no paid version. If it saved you some time, a donation helps fund development, and a star helps other people find it.

<a href="https://thumanggors.github.io/cancut/donate/"><img src="docs/gambar/donate.png" width="300" alt="Donate to CanCut"></a>

<a href="https://star-history.com/#thumanggors/cancut&Date"><img src="https://api.star-history.com/svg?repos=thumanggors/cancut&type=Date" width="620" alt="CanCut star history"></a>

<img src="docs/gambar/pita.png" width="100%" alt="">

CanCut's code is licensed under [GPL-3.0](LICENSE), © 2026 Vexana Digital. Versions up to and including 0.5.2 were released under MIT. Bundled components keep their own licenses, including FFmpeg (GPL); see [LISENSI.md](LISENSI.md).
