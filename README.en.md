<div align="center">

<img src="assets/logo.png" width="96" alt="CanCut logo">

# CanCut

**A free, open-source video editor for Windows and Android, written in Rust. No watermark, no account required.**

[**Download**](https://github.com/thumanggors/cancut/releases/latest) · [Bahasa Indonesia](README.md)

<img src="docs/gambar/demo-filter.gif" width="860" alt="Switching filters in CanCut while the video plays">

</div>

*Cancut* is an Indonesian word for underwear. Look at the logo again.

> **The interface is available in Indonesian and English.** Pick the language in **Settings** — Indonesian is the default.

## Why it exists

- **Your files stay on your device.** Auto subtitles, background removal and auto-reframing run locally.
- **No watermark, no sign-in.** Every editing feature works without an account.
- **Bring your own AI.** The optional agent works with Claude, OpenAI, Gemini, OpenRouter or a local server, and you choose what it may see.
- **One Rust codebase** for both Windows and Android.

## What's inside

- 120 effects, 118 filters, 106 transitions and 52 caption styles
- 72 music tracks and 71 sound effects, all generated from code
- Auto subtitles, SRT import and export, text-based editing
- Background removal, face retouching, object tracking, speed curves, keyframes
- Export from 480p to 8K, MP4 or MOV, H.264 or HEVC

## Get started

Download the `.exe` (Windows) or `.apk` (Android 10+, arm64) from the [latest release](https://github.com/thumanggors/cancut/releases/latest). The Windows installer has no publisher certificate yet, so SmartScreen may warn you. Auto subtitles download a speech model on first use.

## How it works

The UI uses [egui](https://github.com/emilk/egui). Effects, filters and transitions are rendered on the GPU through wgpu, with the same compositor for preview and export. FFmpeg runs as a separate process for decoding and encoding, and whisper.cpp handles speech recognition.

## Not there yet

macOS, Linux and iOS builds, other interface languages, Google sign-in and cloud sync in the official release, team editing, and online templates.

## License

CanCut's code is [MIT](LICENSE), © 2026 Vexana Digital. Bundled components keep their own licenses, including FFmpeg (GPL); see [LISENSI.md](LISENSI.md).

CanCut is an independent project and is not affiliated with CapCut or ByteDance.
