"""Membuat bundel CanCut.app dan DMG untuk macOS.
Pemakaian: python3 macos/buat.py [--tanpa-dmg] [--tanpa-build]
Hasil: dist/CanCut.app dan dist/CanCut-<versi>-<arsitektur>.dmg."""
import hashlib
import os
import platform
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parent.parent
versi = re.search(r'^version = "(.+?)"', (root / "Cargo.toml").read_text(encoding="utf8"), re.M)[1]
arch = platform.machine() or "arm64"

if "--tanpa-build" not in sys.argv:
    home = os.environ.get("CARGO_HOME") or str(Path.home() / ".cargo")
    flags = [
        f"--remap-path-prefix={Path.home()}=~",
        f"--remap-path-prefix={home}=cargo",
        f"--remap-path-prefix={root}=cancut",
    ]
    env = {**os.environ, "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags), "CARGO_INCREMENTAL": "0"}
    subprocess.run(["cargo", "build", "--release", "--bin", "cancut"], cwd=root, env=env, check=True)

bin_src = root / "target" / "release" / "cancut"
if not bin_src.is_file():
    sys.exit(f"Binary tidak ditemukan: {bin_src}")

dist = root / "dist"
dist.mkdir(exist_ok=True)
app = dist / "CanCut.app"
if app.exists():
    shutil.rmtree(app)

contents = app / "Contents"
macos_dir = contents / "MacOS"
res_dir = contents / "Resources"
macos_dir.mkdir(parents=True)
res_dir.mkdir(parents=True)

# Salin binary utama.
bin_dst = macos_dir / "cancut"
shutil.copy2(bin_src, bin_dst)
bin_dst.chmod(0o755)

# Buat ikon .icns dari logo menggunakan sips & iconutil bawaan macOS.
logo_src = root / "assets" / "logo-asli.png"
if not logo_src.is_file():
    logo_src = root / "assets" / "logo.png"

if logo_src.is_file() and shutil.which("sips") and shutil.which("iconutil"):
    with tempfile.TemporaryDirectory() as td:
        iconset = Path(td) / "CanCut.iconset"
        iconset.mkdir()
        sizes = [16, 32, 128, 256, 512]
        for sz in sizes:
            subprocess.run(
                ["sips", "-z", str(sz), str(sz), str(logo_src), "--out", str(iconset / f"icon_{sz}x{sz}.png")],
                check=True,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            sz2 = sz * 2
            subprocess.run(
                ["sips", "-z", str(sz2), str(sz2), str(logo_src), "--out", str(iconset / f"icon_{sz}x{sz}@2x.png")],
                check=True,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
        subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(res_dir / "CanCut.icns")], check=True)

# Sertakan model ONNX lintas platform serta binary khusus macOS (jika disediakan di vendor/).
vendor = root / "vendor"
if (vendor / "models").is_dir():
    shutil.copytree(vendor / "models", res_dir / "models")
for sub in ("ffmpeg", "whisper"):
    src_sub = vendor / "macos" / sub
    if src_sub.is_dir():
        shutil.copytree(src_sub, res_dir / sub)

# Tulis Info.plist.
plist = {
    "CFBundleName": "CanCut",
    "CFBundleDisplayName": "CanCut",
    "CFBundleIdentifier": "id.cancut.app",
    "CFBundleVersion": versi,
    "CFBundleShortVersionString": versi,
    "CFBundleExecutable": "cancut",
    "CFBundleIconFile": "CanCut",
    "CFBundlePackageType": "APPL",
    "LSMinimumSystemVersion": "12.0",
    "NSHighResolutionCapable": True,
    "NSSupportsAutomaticGraphicsSwitching": True,
    "NSMicrophoneUsageDescription": "CanCut membutuhkan mikrofon untuk merekam suara ke timeline.",
    "CFBundleDocumentTypes": [
        {
            "CFBundleTypeName": "Proyek CanCut",
            "CFBundleTypeRole": "Editor",
            "LSItemContentTypes": ["id.cancut.project"],
            "CFBundleTypeExtensions": ["cancut"],
        }
    ],
}
with (contents / "Info.plist").open("wb") as f:
    plistlib.dump(plist, f)

# Tanda tangan ad-hoc agar berjalan mulus di Apple Silicon.
if shutil.which("codesign"):
    subprocess.run(["codesign", "--force", "--deep", "--sign", "-", str(app)], check=True)

print(f"Bundel selesai: {app}")

if "--tanpa-dmg" not in sys.argv and shutil.which("hdiutil"):
    dmg = dist / f"CanCut-{versi}-macos-{arch}.dmg"
    if dmg.exists():
        dmg.unlink()
    with tempfile.TemporaryDirectory() as stage:
        stage_dir = Path(stage)
        shutil.copytree(app, stage_dir / "CanCut.app", symlinks=True)
        os.symlink("/Applications", stage_dir / "Applications")
        subprocess.run(
            [
                "hdiutil",
                "create",
                "-volname",
                "CanCut",
                "-srcfolder",
                str(stage_dir),
                "-ov",
                "-format",
                "UDZO",
                str(dmg),
            ],
            check=True,
        )
    sha = hashlib.sha256(dmg.read_bytes()).hexdigest()
    print(f"{dmg.name}: {dmg.stat().st_size / 1e6:.1f} MB, sha256 {sha}")
