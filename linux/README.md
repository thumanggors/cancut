# Paket Linux CanCut (AppImage & AUR)

Folder ini berisi berkas integrasi desktop Linux dan resep paket untuk:

- **AppImage** (`linux/buat_appimage.py`) — paket lintas distro
- **Arch Linux / AUR** (`linux/aur/PKGBUILD` dan `linux/aur/.SRCINFO`)
- **Integrasi desktop** (`linux/cancut.desktop` dan `linux/io.github.thumanggors.cancut.metainfo.xml`)

## Prasyarat runtime

CanCut menjalankan `ffmpeg` dan `ffprobe` dari `PATH` sistem (atau dari folder di samping biner bila dibundel).
Pastikan paket `ffmpeg` serta driver GPU (Vulkan/OpenGL) sudah terpasang.

## Membuat AppImage

Susun `AppDir` dan bungkus menjadi `.AppImage` (membutuhkan `appimagetool` di `PATH`):

```bash
python3 linux/buat_appimage.py
```

Untuk menyusun `target/paket/CanCut.AppDir/` saja tanpa `appimagetool`:

```bash
python3 linux/buat_appimage.py --appdir-only
```

Bila ingin membundel biner `ffmpeg` dan `ffprobe` ke dalam AppImage (pastikan tetap mematuhi lisensi GPL FFmpeg):

```bash
python3 linux/buat_appimage.py --dengan-ffmpeg /jalur/folder/ffmpeg
```

## Membangun paket Arch Linux (AUR)

```bash
cd linux/aur
makepkg -si
```

Untuk memperbarui `.SRCINFO` setelah mengubah `PKGBUILD`:

```bash
cd linux/aur
makepkg --printsrcinfo > .SRCINFO
```
