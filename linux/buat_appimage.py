"""Membuat paket AppImage CanCut untuk Linux.

Pemakaian:
  python3 linux/buat_appimage.py [--appdir-only] [--skip-build]
                                 [--dengan-ffmpeg FOLDER]
                                 [--appimagetool PATH]

Hasil:
  target/paket/CanCut.AppDir/
  dist/CanCut-<versi>-<arch>.AppImage (kecuali --appdir-only)
"""
import argparse
import hashlib
import os
import platform
import re
import shutil
import stat
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP_ID = "io.github.thumanggors.cancut"

APPRUN = """#!/bin/sh
set -eu
HERE="$(dirname "$(readlink -f "$0")")"
export APPDIR="${APPDIR:-$HERE}"
export PATH="$HERE/usr/bin:${PATH:-/usr/bin:/bin}"
export XDG_DATA_DIRS="$HERE/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "$HERE/usr/bin/cancut" "$@"
"""


def baca_versi() -> str:
    teks = (ROOT / "Cargo.toml").read_text(encoding="utf8")
    m = re.search(r'^version = "(.+?)"', teks, re.M)
    if not m:
        raise SystemExit("Versi tidak ditemukan di Cargo.toml")
    return m[1]


def bersihkan_jejak(sumber: Path, tujuan: Path) -> None:
    """Hapus nama akun pembuat dari biner agar tidak bocor ke paket rilis."""
    data = sumber.read_bytes()
    nama = Path.home().name
    if nama:
        lama = f"/home/{nama}".encode("utf-8")
        baru = ("/home/" + "x" * len(nama)).encode("utf-8")
        data = data.replace(lama, baru)
    tujuan.parent.mkdir(parents=True, exist_ok=True)
    tujuan.write_bytes(data)
    tujuan.chmod(0o755)


def bangun_biner() -> Path:
    cargo_home = os.environ.get("CARGO_HOME") or str(Path.home() / ".cargo")
    flags = [
        f"--remap-path-prefix={Path.home()}=~",
        f"--remap-path-prefix={cargo_home}=cargo",
        f"--remap-path-prefix={ROOT}=cancut",
    ]
    env = {**os.environ, "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags)}
    subprocess.run(
        ["cargo", "build", "--release", "--bin", "cancut"],
        cwd=ROOT,
        env=env,
        check=True,
    )
    return ROOT / "target/release/cancut"


def susun_appdir(biner: Path, ffmpeg_dir: Path | None) -> Path:
    appdir = ROOT / "target/paket/CanCut.AppDir"
    if appdir.exists():
        shutil.rmtree(appdir)

    usr_bin = appdir / "usr/bin"
    usr_apps = appdir / "usr/share/applications"
    usr_icons = appdir / "usr/share/icons/hicolor/256x256/apps"
    usr_meta = appdir / "usr/share/metainfo"
    usr_lic = appdir / "usr/share/licenses/cancut"
    for d in (usr_bin, usr_apps, usr_icons, usr_meta, usr_lic):
        d.mkdir(parents=True, exist_ok=True)

    bersihkan_jejak(biner, usr_bin / "cancut")

    if ffmpeg_dir is not None:
        for alat in ("ffmpeg", "ffprobe"):
            src = ffmpeg_dir / alat
            if not src.is_file():
                raise SystemExit(f"Program tidak ditemukan di --dengan-ffmpeg: {src}")
            dst = usr_bin / alat
            shutil.copy2(src, dst)
            dst.chmod(0o755)

    desktop_src = ROOT / "linux/cancut.desktop"
    shutil.copy2(desktop_src, usr_apps / "cancut.desktop")
    shutil.copy2(desktop_src, appdir / "cancut.desktop")

    logo_src = ROOT / "assets/logo.png"
    shutil.copy2(logo_src, usr_icons / "cancut.png")
    shutil.copy2(logo_src, appdir / "cancut.png")
    shutil.copy2(logo_src, appdir / ".DirIcon")

    shutil.copy2(ROOT / f"linux/{APP_ID}.metainfo.xml", usr_meta / f"{APP_ID}.metainfo.xml")

    for berkas in ("LICENSE", "LISENSI.md"):
        p = ROOT / berkas
        if p.is_file():
            shutil.copy2(p, usr_lic / berkas)

    apprun = appdir / "AppRun"
    apprun.write_text(APPRUN, encoding="utf8", newline="\n")
    apprun.chmod(apprun.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return appdir


def cari_appimagetool(pilihan: str | None) -> str | None:
    if pilihan:
        return pilihan if Path(pilihan).is_file() else None
    for kandidat in ("appimagetool", "appimagetool-x86_64.AppImage"):
        ditemukan = shutil.which(kandidat)
        if ditemukan:
            return ditemukan
    return None


def main() -> None:
    parser = argparse.ArgumentParser(description="Buat paket AppImage CanCut untuk Linux.")
    parser.add_argument("--appdir-only", action="store_true", help="Susun CanCut.AppDir saja tanpa menjalankan appimagetool.")
    parser.add_argument("--skip-build", action="store_true", help="Pakai target/release/cancut yang sudah ada.")
    parser.add_argument("--biner", type=Path, default=None, help="Pakai biner cancut tertentu tanpa menjalankan cargo build.")
    parser.add_argument("--dengan-ffmpeg", type=Path, default=None, help="Opsional: folder berisi ffmpeg dan ffprobe untuk ikut dibundel.")
    parser.add_argument("--appimagetool", type=str, default=None, help="Path ke appimagetool jika tidak ada di PATH.")
    args = parser.parse_args()

    versi = baca_versi()
    arch = platform.machine() or "x86_64"
    if args.biner is not None:
        biner = args.biner.resolve()
        if not biner.is_file():
            raise SystemExit(f"Biner tidak ditemukan: {biner}")
    elif not args.skip_build:
        biner = bangun_biner()
    else:
        biner = ROOT / "target/release/cancut"
        if not biner.is_file():
            raise SystemExit(f"Biner tidak ditemukan: {biner} (jalankan tanpa --skip-build)")

    appdir = susun_appdir(biner, args.dengan_ffmpeg)
    print(f"AppDir siap: {appdir}")

    if args.appdir_only:
        return

    tool = cari_appimagetool(args.appimagetool)
    if not tool:
        raise SystemExit(
            "appimagetool tidak ditemukan di PATH. Pasang appimagetool atau gunakan --appdir-only."
        )

    out = ROOT / "dist" / f"CanCut-{versi}-{arch}.AppImage"
    out.parent.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "ARCH": arch}
    subprocess.run([tool, str(appdir), str(out)], cwd=ROOT, env=env, check=True)
    sha = hashlib.sha256(out.read_bytes()).hexdigest()
    print(f"{out.name}: {out.stat().st_size / 1e6:.1f} MB, sha256 {sha}")


if __name__ == "__main__":
    main()
