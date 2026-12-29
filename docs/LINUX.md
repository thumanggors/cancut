# CanCut untuk Linux (port kontribusi komunitas)

Port Linux CanCut v0.5.2 untuk Debian/Ubuntu/Zorin x86_64. Ini kontribusi komunitas dari fork, belum rilis resmi upstream sampai maintainer menerimanya.

## Pasang paket .deb

```bash
sudo apt install ./cancut_0.5.2-9_amd64.deb
```

Lalu buka **CanCut** dari menu aplikasi, atau jalankan `cancut` di terminal.

## Dependensi

Paket menarik dependensi Debian/Ubuntu ini lewat apt: `ffmpeg`, `libasound2t64 | libasound2`, `libxkbcommon0`, `libxkbcommon-x11-0`, `libwayland-client0`, `libx11-6`, `libxcb1`, `libgl1`, `libegl1`, `xdg-utils`, `fonts-noto-core | fonts-dejavu-core`.

Opsional: `libsecret-tools` untuk GNOME Keyring, `espeak-ng` untuk suara pembaca, `xdg-desktop-portal` + portal GNOME untuk dialog file.

FFmpeg yang dipakai adalah FFmpeg sistem (`/usr/bin/ffmpeg` dan `/usr/bin/ffprobe`), bukan bundel Windows.

## Data

- Data proyek/setelan: `~/.local/share/cancut`
- Cache: `~/.cache/cancut`
- Hasil ekspor bawaan: `~/Videos`
- API key: GNOME Keyring lewat `secret-tool` bila tersedia; bila tidak, file mode 0600 di `~/.local/share/cancut/secrets/`.

## Catatan port

- Target Linux memakai eframe X11 + Wayland, dialog file rfd lewat xdg-desktop-portal.
- Drag-and-drop file media dari file manager didukung. Di sesi Wayland, CanCut memakai XWayland bila `DISPLAY` tersedia karena backend Wayland winit 0.30 belum mengirim event file yang dijatuhkan.
- Tombol jendela minimize/maximize/close digambar sendiri bergaya minimalis garis tipis di kanan agar konsisten di GNOME/Zorin; Di layar proyek tombol jendela menyatu dalam satu bar dengan logo, Menu, nama proyek, tema, pengaturan, dan Ekspor; bar bisa diseret dan diklik dua kali untuk maximize/restore.
- Pembaruan otomatis upstream dimatikan di Linux; pasang `.deb` baru secara manual.
- Warna aksen bisa dipilih di Pengaturan (cyan, biru, ungu, pink, merah, oranye, kuning, hijau) dan tersimpan; tema gelap/terang/sistem tetap terpisah.
- Pengaturan shortcut bisa diganti di Pengaturan; default C untuk cut, D untuk hapus, S dan Delete/Backspace tetap alias. Shortcut CapCut yang aksinya ada juga masuk: Ctrl+B potong, Ctrl+Shift+B potong semua track, B mode pisau, A mode pilih, Ctrl+Shift+D hapus rapatkan, I/O awal/akhir blok, T teks, Ctrl+S simpan, Ctrl+=/- zoom timeline.
- Seleksi marquee seperti Photoshop/desktop: seret cursor di timeline membentuk kotak, klip/sequence yang kena kotak terpilih dan highlight-nya menetap setelah mouse dilepas, sedangkan kotaknya hilang; blok berikutnya mengganti pilihan. D menghapus klip terpilih, Ctrl+Shift+D atau Shift+Delete menghapus dan merapatkan, Esc membatalkan, klik biasa memilih satu klip. Rentang I/O tetap ada (I awal, O akhir, Shift+B alias akhir) untuk menghapus isi rentang waktu. Alt+seret atau seret bilah nama klip untuk memindahkan klip.
- Suara pembaca memakai `espeak-ng` bila terpasang.
- Model whisper/subtitle dan model AI lain mengikuti mekanisme unduh upstream bila fitur itu dipakai.
- Terverifikasi build + GUI + impor + ekspor video pendek di VM Ubuntu 24.04; pengujian di Zorin pengguna masih berjalan.

## Kredit dan lisensi

CanCut © 2026 Vexana Digital, lisensi MIT. Lihat `LICENSE` dan `LISENSI.md`. FFmpeg adalah program terpisah dari paket sistem; lisensinya mengikuti paket FFmpeg distribusi.

## Warna per klip

Klik kanan klip video, audio, atau grup di timeline, lalu pilih **Ganti warna**. Warna tersimpan per klip di proyek, jadi tiap potongan bisa dibedain. Tidak ada pilihan warna audio/grup di Pengaturan.
