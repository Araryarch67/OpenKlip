<div align="center">

<img src="packaging/openklip.svg" width="96" alt="Logo OpenKlip">

# OpenKlip

**Cari momen seru dari live, sunting jadi klip, lalu posting. Gratis, dan berjalan di komputermu sendiri.**

[![Rilis](https://img.shields.io/github/v/release/Araryarch67/OpenKlip?label=rilis)](https://github.com/Araryarch67/OpenKlip/releases/latest)
[![Tes](https://github.com/Araryarch67/OpenKlip/actions/workflows/rilis.yml/badge.svg?branch=master)](https://github.com/Araryarch67/OpenKlip/actions/workflows/rilis.yml)
[![Lisensi GPL-3.0](https://img.shields.io/badge/lisensi-GPL--3.0-blue)](LICENSE)

[Unduh](#pasang) · [Mulai](#mulai) · [Fitur](#fitur) · [Pertanyaan umum](#pertanyaan-umum) · [Ikut membangun](CONTRIBUTING.md)

</div>

<img src="docs/gambar/beranda.png" alt="Beranda OpenKlip dengan tiga pilihan: Aku punya videonya, Carikan untukku, dan Unggah video">

*English: OpenKlip is a free, local desktop app for Windows and Linux that finds one complete moment in a livestream, edits it into a vertical clip, and publishes it to YouTube, Facebook, and Instagram. The interface is in Indonesian.*

## Pasang

Unduh dari [rilis terbaru](https://github.com/Araryarch67/OpenKlip/releases/latest).

| Sistem | Berkas | Cara |
| --- | --- | --- |
| Windows 10 dan 11 | `OpenKlip-Setup.exe` | Buka, lalu ikuti pemasangannya |
| Windows, tanpa memasang | `OpenKlip-Windows-portable.zip` | Ekstrak, buka `openklip.exe` |
| Ubuntu 22.04+, Debian 12+ | `OpenKlip-amd64.deb` | Buka dengan pemasang aplikasi |
| Linux lain | `OpenKlip-x86_64.AppImage` | Klik kanan › Properti › izinkan dijalankan, lalu buka |

Aplikasinya belum bertanda tangan, jadi Windows mungkin menampilkan peringatan SmartScreen. Untuk memastikan berkasnya asli, cocokkan dengan `SHA256SUMS.txt` di halaman rilis.

OpenKlip memakai FFmpeg dan yt-dlp. Yang sudah ada di komputermu langsung terdeteksi. Di Windows, yang belum ada bisa dipasang dari dalam aplikasi. Di Linux, pasang FFmpeg dulu lewat pengelola paketmu:

```bash
sudo apt install ffmpeg
```

## Mulai

1. **Ikuti panduannya.** Saat pertama dibuka, OpenKlip menuntun satu per satu: pasang alat, sambungkan AI (atau pilih tanpa AI), pilih channel, sambungkan akun.
2. **Buat klip.** Pilih **Aku punya videonya** untuk satu alamat YouTube, atau **Carikan untukku** untuk mencari dari channel pilihanmu. Dari satu video kamu bisa membuat satu klip terbaik, atau memilih dari sampai 15 momen. Untuk kampanye clipper, masukkan brief-nya di **Buat → Klip sesuai brief**.
3. **Lihat hasilnya di halaman Klip.** Revisi atau edit kalau perlu, lalu tekan **Posting**.

> [!IMPORTANT]
> Setelah ada akun yang tersambung, klip dari automation **langsung diposting** begitu selesai. Mau menontonnya dulu? Matikan **Lewati revisi** di Pengaturan › Posting.

## Fitur

<img src="docs/gambar/automation.png" alt="Halaman Automation yang menampilkan tiap langkah dari memeriksa channel sampai posting">

**Klip otomatis**
- Memeriksa live terbaru dari channel atau topik pilihanmu, lalu memilih satu momen yang utuh.
- **AI-mu yang jadi editornya.** OpenKlip menyiapkan draf dari template, lalu AI melihat gambar dan transkripnya, memoles potongan, zoom, dan efek lewat alat edit OpenKlip, dan menulis hook, judul, serta caption.
- Skor SEO diperiksa sebelum render. Kalimat umum dan judul yang mirip klip sebelumnya ditolak dan ditulis ulang.
- Beberapa automation bisa berjalan bersamaan tanpa memakai live yang sama.
- **Jadwal per hari.** Misalnya Senin Windah, Selasa DEANKT, paling banyak dua klip sehari. Atur di halaman Automation, atau minta ke AI-mu: "susun jadwal seminggu".
- Wajah di atas, gameplay di bawah, subtitle kinetik, efek suara, dan animasi penutup.
- Tiap langkahnya terlihat, termasuk alasan sebuah live ditolak.
- Menggabungkan beberapa klip jadi video panjang landscape.

**Revisi**
- Tulis maumu, misalnya "buang 5 detik awal", dan agent AI yang mengubah klipnya. Versi lama bisa dikembalikan.

**Editor video**
- Potong, trim, keyframe, speed ramp, mask, transisi, efek, green screen, dan 13 template teks.
- Color grading: highlight, shadow, kurva RGB, HSL per warna, color wheels, LUT, koreksi per warna atau area, samakan warna antarklip, adjustment layer, dan scope.
- Audio: mixer, equalizer, compressor, reverb, voice changer, normalisasi LUFS, potong mengikuti beat, dan text to speech.
- Edit lewat transkrip, subtitle dua bahasa, impor SRT, serta ekspor MP4, GIF, MP3, dan SRT.

**Posting**
- Langsung dari komputermu ke YouTube, Facebook, dan Instagram, dengan beberapa akun dan automation.
- Batas posting per jam dan per hari, kalender, jadwal rutin, dan analitik.
- Mempelajari judul dan hook video yang ramai untuk klip berikutnya.
- Mengevaluasi hasil video tiap hari dengan AI, mempelajari yang sepi, dan menyimpan pelajarannya di `saran.md` untuk klip berikutnya.
- Memilih jam posting dari views klipmu sendiri, dan menunjukkan progres menuju monetisasi YouTube.

**Lainnya**
- Menghapus banyak klip sekaligus, dan pembaruan aplikasi otomatis.
- Thumbnail otomatis untuk Shorts dan video panjang: wajah paling ekspresif dipotong dari latarnya di komputermu, lalu diberi teks pendek.
- Editor foto, pembuat animasi dari ide, remote dari HP, dan kendali lewat MCP.

## Menyambungkan akun

OpenKlip mengunggah tanpa server perantara, jadi kamu mendaftarkan aplikasimu sendiri, cukup sekali per akun Google. Buka **Pengaturan › Posting › Pandu aku** dan ikuti langkahnya.

- **YouTube:** OpenKlip membuka halaman Google yang tepat dan menemukan sendiri berkas yang kamu unduh.
- **Akun tambahan:** pencet **Tambah akun**, nanti dipandu lagi. Akun Google yang berbeda butuh kuncinya sendiri, karena kunci dari Google hanya berlaku untuk akun pembuatnya.
- **Facebook dan Instagram:** disambungkan terpisah, masing-masing dengan tombolnya sendiri. Keduanya butuh aplikasi di Meta for Developers, Halaman Facebook, dan untuk Instagram akun profesional. Selama aplikasinya masih mode Development, postingannya hanya terlihat oleh orang yang punya peran di sana.

Video tegak atau kotak sampai 3 menit masuk ke Shorts. Reels di Facebook paling lama 90 detik. Pengguna [OpenPost](https://github.com/getopenpost/openpost) juga bisa menyambungkannya.

## Remote dari HP

Nyalakan di **Pengaturan › Alat › Remote dari HP**, lalu scan kode QR-nya di WiFi yang sama. Dari HP kamu bisa menonton klip, minta revisi, memposting, dan mengatur jalannya automation. Komputernya harus tetap menyala dengan OpenKlip terbuka.

> [!WARNING]
> Sambungannya HTTP tanpa enkripsi. Pakai di WiFi rumah, jangan di WiFi umum. Dari luar rumah, pakai [Tailscale](https://tailscale.com).

## ChatGPT, Claude, dan Antigravity

OpenKlip menemukan sendiri ChatGPT atau Codex, Claude desktop atau Claude Code, dan Antigravity yang terpasang, lalu memakainya untuk mengedit klip. Kalau kuotanya habis, OpenKlip pindah ke AI lain yang terpasang. Kalau tidak ada, klipnya menunggu dan dilanjutkan sendiri setelah kuotanya terisi.

### Dijalankan oleh agent

OpenKlip dirancang supaya agent AI bisa mengerjakan semuanya, sementara kamu mengawasi. Agent-nya sendiri yang memilih momen dan menulis teksnya; OpenKlip tidak memanggil AI kedua.

| Langkah | Alat MCP |
| --- | --- |
| Cari live yang belum dipakai | `openklip_footage` |
| Baca ucapan dan tempat yang ramai | `openklip_transkrip` |
| Buat klip dari potongan pilihan agent | `openklip_buat_klip` |
| Tunggu hasil satu klip | `openklip_tunggu` |
| Lihat gambarnya | `openklip_lihat` |
| Sunting banyak langkah sekaligus | `openklip_edit` |
| Semua perintah lain | `openklip_perintah`, `openklip_jalankan` |

Ada tiga alur siap pakai: `buat_klip`, `poles_klip`, dan `evaluasi`. Yang dikerjakan agent tercatat di Beranda.

Untuk menyambungkannya, buka **Pengaturan › AI**, lalu tekan **Sambungkan** di sebelah nama aplikasinya. Untuk agent lain, tekan **Salin prompt**. Setelah itu cukup minta, misalnya "buatkan satu klip dengan OpenKlip".

Memposting, mengirim pesan, menghapus, dan mengubah akun memakai alat terpisah yang ditandai butuh izinmu.

## Privasi dan keamanan

- Video disunting di komputermu. Isinya keluar hanya saat kamu memposting.
- Kalau fitur AI dipakai, transkrip, judul, dan beberapa cuplikan gambar klip dikirim ke AI milikmu, seperti Claude atau ChatGPT, dan memakai kuotamu.
- Saat dibuka dan tiap 6 jam, OpenKlip memeriksa versi baru di GitHub. Bisa dimatikan di Pengaturan.
- Kredensial disimpan di Windows Credential Manager atau Secret Service di Linux.
- Di Linux tanpa Secret Service, kredensial ada di `rahasia.json` yang hanya bisa dibaca akunmu tapi **tidak dienkripsi**. Pasang GNOME Keyring atau KWallet untuk memindahkannya otomatis.

Menemukan celah? Baca [SECURITY.md](SECURITY.md).

## Pertanyaan umum

<details>
<summary><b>Video siapa yang boleh dipakai?</b></summary>

Hanya video yang memang boleh kamu pakai: milikmu sendiri, atau yang pemiliknya memberi izin. OpenKlip hanya mengambil dari folder mediamu, channel yang kamu tandai berizin, atau alamat yang kamu nyatakan boleh. Tanggung jawab izinnya ada padamu.
</details>

<details>
<summary><b>Apakah harus punya langganan AI?</b></summary>

Tidak. Tanpa AI, momen dipilih dengan perhitungan bawaan, lalu klipnya dibuat dengan template dan subtitle, tanpa teks judul di video. Dengan AI hasilnya jauh lebih rapi, karena AI yang mengedit dan menulis semua teksnya. AI juga diperlukan untuk revisi lewat agent serta naskah animasi.
</details>

<details>
<summary><b>Kenapa masih berjalan setelah jendelanya kututup?</b></summary>

Supaya jadwal dan posting tetap jalan. Klik kanan ikonnya di system tray, lalu pilih **Keluar**. Bisa juga diubah di Pengaturan › Alat.
</details>

<details>
<summary><b>Apakah klipnya pasti ramai?</b></summary>

Tidak ada yang bisa menjamin. Saran SEO dan hook berasal dari pola video lain dan performa klipmu sendiri.
</details>

<details>
<summary><b>Wajahnya terpotong atau salah letak</b></summary>

Letaknya dicari otomatis. Kalau meleset, atur sendiri di Pengaturan › Channel.
</details>

## Membangun dari kode

Butuh [Rust](https://rustup.rs) terbaru, Qt 6.8+ dengan Qt Multimedia, dan FFmpeg.

```bash
git clone https://github.com/Araryarch67/OpenKlip.git
```

```bash
cargo run --release -p openklip
```

| Folder | Isi |
| --- | --- |
| `crates/core` | Mesin: pencarian momen, editor, render, posting, MCP |
| `crates/app` | Tampilan QML |
| `crates/cli` | Perintah `openklip-cli` untuk terminal dan server MCP |
| `packaging` | Installer, ikon, dan catatan rilis |

Cara menjalankan tes dan mengirim perubahan ada di [CONTRIBUTING.md](CONTRIBUTING.md).

## Status

OpenKlip masih versi awal. Upload YouTube sudah dicoba ke akun asli, sedangkan Facebook dan Instagram baru diuji dengan server tiruan. Paket Windows dan Linux diuji otomatis di setiap perubahan. Menemukan masalah? [Buat laporan](https://github.com/Araryarch67/OpenKlip/issues/new/choose).

## Lisensi

[GPL-3.0](LICENSE). Kamu boleh memakai, mengubah, dan membagikannya. Versi yang kamu sebarkan harus tetap open source dengan lisensi yang sama.

Komponen pihak ketiga:

- Font [Inter](crates/core/assets/OFL-Inter.txt), [Space Grotesk](crates/core/assets/OFL-SpaceGrotesk.txt), dan [Bangers](crates/core/assets/OFL-Bangers.txt): OFL
- Model pemotong orang [MODNet](https://github.com/ZHKKKe/MODNet), diunduh saat thumbnail pertama dibuat: Apache 2.0
- Model wajah [YuNet](crates/core/assets/wajah/LICENSE): MIT
- [Material Symbols](crates/core/assets/LICENSE-MaterialSymbols.txt): Apache 2.0
- Qt dan pustaka FFmpeg-nya di paket siap pakai: LGPL
- [claude-animation-skills](https://github.com/artemnovitckii/claude-animation-skills), diunduh saat kamu memasangnya: MIT
