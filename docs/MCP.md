# Mengedit CanCut dari AI lain (MCP)

CanCut punya server [MCP](https://modelcontextprotocol.io) di dalam aplikasinya, di Android dan Windows. Dengan itu AI di luar CanCut, misalnya Claude Code, bisa membaca dan mengedit proyek yang sedang terbuka. Hasilnya langsung terlihat di timeline, dan bisa dijeda, dihentikan, atau diurungkan seperti pekerjaan Agent AI. Tidak perlu API key di CanCut.

## 1. Nyalakan di CanCut

1. Buka proyek dan impor videonya.
2. Buka tab **Agent AI** (di HP: **Asisten AI**), lalu bagian **Hubungkan AI luar (MCP)**.
3. Pilih siapa yang boleh menyambung:
   - **HP ini saja**: AI berjalan di HP yang sama, misalnya Claude Code di Termux, atau di komputer lewat kabel USB (lihat di bawah).
   - **Satu Wi-Fi**: AI berjalan di komputer yang satu jaringan dengan HP.
4. Centang **Izinkan AI luar mengedit**.

Server selalu mati saat CanCut baru dibuka. Kuncinya tetap sama, jadi AI cukup disambungkan sekali. Alamat HP bisa berganti saat pindah jaringan.

## 2. Sambungkan AI

**Claude Code:** tekan **Perintah Claude Code** di CanCut, lalu tempel di terminal:

```bash
claude mcp add --transport http cancut http://192.168.1.10:8765/mcp --header "Authorization: Bearer KUNCI"
```

**AI lain yang mendukung MCP lewat HTTP:** tekan **Konfigurasi JSON**:

```json
{
  "mcpServers": {
    "cancut": {
      "type": "http",
      "url": "http://192.168.1.10:8765/mcp",
      "headers": { "Authorization": "Bearer KUNCI" }
    }
  }
}
```

**Lewat kabel USB**, tanpa Wi-Fi: pilih **HP ini saja**, jalankan `adb forward tcp:8765 tcp:8765` di komputer, lalu pakai alamat `http://127.0.0.1:8765/mcp`.

Aplikasi dan situs claude.ai atau ChatGPT menyambung dari internet, sedangkan server ini hanya melayani jaringan lokal. Jadi keduanya tidak bisa menyambung langsung.

Setelah tersambung, tulis permintaan seperti biasa: "Lihat proyek CanCut saya, buang bagian heningnya, tambah judul di awal, lalu beri transisi halus."

## 3. Alat yang tersedia

| Alat | Kegunaan |
|---|---|
| `get_project` | Media, timeline, klip yang dipilih, garis putar, dan masalah yang ditemukan CanCut |
| `list_commands` | Semua perintah edit, contohnya, dan nama filter, efek, serta transisi |
| `edit_timeline` | Menjalankan perintah edit; satu panggilan bisa diurungkan sekaligus |
| `undo_last_edit` | Mengurungkan panggilan terakhir. Ditolak bila Anda sudah mengubah timeline sesudahnya |
| `view_frames` | Gambar hasil jadi pada waktu tertentu. Butuh izin **Gambar dari timeline** |
| `export_video`, `export_status` | Mengekspor MP4 di perangkat ini dan memantaunya |

AI luar tidak bisa mengimpor file, membuka proyek lain, menghapus media, membuka file LUT, atau membuka kunci track.

## 4. Keamanan dan data

- Server hanya berjalan setelah Anda menyalakannya, dan setiap permintaan harus membawa kunci. **Ganti kunci** memutus semua AI yang memakai kunci lama.
- Sambungannya HTTP biasa, tidak dienkripsi. Di mode **Satu Wi-Fi**, orang di jaringan yang sama bisa menyadap kuncinya, jadi jangan dipakai di Wi-Fi umum.
- Alamat dari internet dan halaman web di browser ditolak.
- Nama file, durasi, dan isi timeline dikirim ke AI yang Anda pakai. Teks subtitle, transkrip, dan gambar hanya ikut bila dicentang.

## 5. Masalah umum

- **Tidak bisa tersambung:** pastikan servernya menyala, HP dan komputer di Wi-Fi yang sama, dan alamatnya masih sama. Sebagian Wi-Fi tamu melarang perangkat saling terhubung; pakai kabel USB.
- **401:** kuncinya salah atau sudah diganti. Salin ulang dari CanCut.
- **"Belum ada proyek yang terbuka":** CanCut sedang di beranda. Buka proyeknya dulu.
- **Permintaan habis waktu:** perintahnya mungkin sedang dijeda, atau **Kecepatan** di tab Agent AI diatur Pelan. Pilih **Langsung jadi**.

## Untuk pengembang

Servernya `src/mcp.rs` (Streamable HTTP tanpa sesi, satu POST dijawab satu JSON), panelnya `src/ui/mcp_panel.rs`. Perintah edit berasal dari `AGENT_COMMANDS` di `src/commands.rs`: perintah yang ditambahkan di sana otomatis tersedia lewat MCP. Tesnya `cargo test --test tahap27_mcp` dan `cargo test --test ui mcp`.
