# OpenKlip

Aplikasi desktop untuk mencari satu momen live yang lengkap, mengeditnya jadi klip vertikal, lalu mempostingnya. Dibuat dengan Rust dan QML. Semua proses berjalan di komputermu.

## Pasang

Unduh dari [halaman rilis](https://github.com/Araryarch67/OpenKlip/releases):

- **Windows 10 atau 11:** unduh dan buka `OpenKlip-Setup.exe`. Kalau tidak mau memasang, ekstrak `OpenKlip-Windows-portable.zip` lalu buka `openklip.exe`. Aplikasinya belum bertanda tangan, jadi Windows mungkin menampilkan peringatan SmartScreen.
- **Ubuntu 22.04, Debian 12, atau yang lebih baru:** pasang `OpenKlip-amd64.deb`.
- **Linux lain:** izinkan `OpenKlip-x86_64.AppImage` dijalankan (klik kanan › Properti), lalu buka.

FFmpeg dan yt-dlp yang sudah ada di komputermu langsung dipakai. Kalau tidak ketemu, tekan **Pilih lokasi** di **Pengaturan › Alat**. Di Windows, alat yang belum ada bisa dipasang dari dalam aplikasi. Di Linux, pasang FFmpeg lewat pengelola paketmu dulu, misalnya `sudo apt install ffmpeg`; yt-dlp tetap bisa dipasang dari aplikasi.

## Mulai

1. Buka OpenKlip. Panduannya menuntun satu per satu: pasang alat, pilih channel, sambungkan akun, lalu buat klip pertama. Bisa dibuka lagi dari **Pengaturan › Buka panduan**.
2. Di Beranda pilih **Aku punya videonya** (tempel satu alamat YouTube) atau **Carikan untukku** (dari channel pilihanmu), lalu ikuti langkah 1-2-3.
3. Lihat hasilnya di **Klip**. Ubah di editor kalau perlu, lalu tekan **Posting**.

Setelah ada akun yang tersambung, klip dari automation langsung diposting begitu selesai. Mau menonton atau merevisinya dulu? Matikan **Lewati revisi** di Pengaturan › Posting.

## Yang bisa dilakukan

| Layar | Isi |
| --- | --- |
| Beranda | Klip dari satu alamat YouTube atau dari channel pilihanmu, ucapan selamat saat views atau SEO naik, peringatan dan saran saat turun |
| Automation › Kandidat | Live yang diperiksa, yang dipilih, dan alasan yang ditolak |
| Klip | Kolom revisi: tulis maumu dan agent AI yang mengubah klipnya, atau edit sendiri, dengan versi lama tetap bisa dikembalikan. Juga pratinjau, judul, teks, saran supaya mudah ditemukan, klip manual dari berkasmu |
| Posting › Terkirim | Status tiap platform, coba lagi, waktu tunggu kuota |
| Editor video | Split, trim, slip, slide, roll, J-cut dan L-cut, copy-paste klip dan style, grup, lock, hide, mute, dan solo per track, guide dan safe area, keyframe dengan grafik dan bezier, jalur gerak, speed ramp, animasi masuk, keluar, dan loop, blend mode, mask, overlay, emoji, GIF, teks (13 template, outline, gradasi, shadow, glow, jarak huruf, teks melengkung), subtitle dua bahasa, impor SRT, edit lewat transkrip, efek, warna, LUT, transisi, green screen, audio (mixer, keyframe volume, equalizer, compressor, reverb, voice changer, normalisasi LUFS, potong mengikuti beat, text to speech), voice over, rekam kamera dan layar, ekspor MP4, GIF, MP3, SRT |
| Automation | Semua langkah dari mencari live sampai posting, apa yang sedang dikerjakan, dan kapan putaran berikutnya |
| Editor foto | Layer, teks, bentuk, kuas, hapus objek kecil, hapus latar polos, penyesuaian warna, templat, banyak halaman, ekspor PNG, JPG, WebP, PDF, GIF, MP4 |
| Animasi | Ide jadi naskah, kamu rapikan, lalu jadi video dengan 13 gaya |
| Posting › Unggah video | Unggah satu atau beberapa videomu sendiri: pilih, beri judul, pilih akun, pencet Unggah. Persentasenya terlihat, dan tiap video diberi tanda akan masuk ke Shorts dan Reels atau ke Video YouTube |
| Posting | Tulis post, kalender, jadwal rutin, inbox, analitik, ide, pustaka media, link pendek |

Klip otomatis disunting begini: momen dipilih AI (atau cara bawaan kalau AI tidak ada), jeda kosong dibuang, zoom berganti di tiap potongan, wajah ditaruh di atas dan gameplay di bawah, judul menetap di atas, subtitle kinetik muncul mengikuti ucapan, lalu ditutup efek suara dan animasi penutup. Letak wajah dicari otomatis; kalau meleset, atur di **Pengaturan › Channel**.

Tiga detik pertama dipilih khusus. Selama jeda, OpenKlip membaca teks otomatis lima detik pertama video pendek di sekitar channel pantauanmu, membandingkan yang ramai dengan yang sepi, lalu memilih satu dari empat gaya pembuka untuk tiap klip. Gaya itu dicocokkan dengan views klipmu sendiri setelah terbit. Hasilnya ada di **Posting › Analitik**.

Penutup diatur di **Pengaturan › Klip**: ajakan, nama di label, tujuh gaya animasi (atau acak), atau gambar dan video buatanmu. Efek suara bisa ditambah dari berkasmu sendiri; pastikan kamu boleh memakainya.

Beberapa klip bisa digabung jadi satu video panjang landscape: tekan **Video panjang** di Klip, atau nyalakan pembuatan otomatis di **Pengaturan › Klip**. Targetnya 10 menit lebih: tiap momen diambil lebih panjang dari live aslinya, paling lama 3 menit, jadi butuh sekitar 4 klip. Tidak ada musik latar kecuali kamu memilih berkasmu sendiri.

Potongannya mengikuti cerita: AI (atau perhitungan dari transkrip kalau AI tidak ada) mencari awal dan akhir kejadiannya, lalu setiap potongan digeser ke akhir kalimat. Transisinya dipilih dari isi adegan, dan lompatan waktu yang jauh diberi keterangan.

Tekan F1 di editor video untuk melihat semua shortcut.

Kalau jendela ditutup, OpenKlip tetap jalan di system tray. Pilih **Keluar** di menu tray untuk menghentikannya.

## Remote dari HP

Nyalakan di **Pengaturan › Alat › Remote dari HP**, lalu scan kode QR-nya dengan kamera HP di WiFi yang sama. Dari HP kamu bisa menonton klip, minta revisi, memposting, dan menjalankan automation. Komputernya harus menyala.

Fitur ini mati secara bawaan. PIN-nya sekali pakai, hanya perangkat di jaringan pribadi yang dilayani, dan akun, pengaturan, serta berkas tidak bisa diubah dari HP. Sambungannya HTTP biasa tanpa enkripsi, jadi jangan dipakai di WiFi umum. Untuk membukanya dari luar rumah, pasang [Tailscale](https://tailscale.com) di komputer dan HP.

## Jalankan lewat Claude, Codex, atau Antigravity (MCP)

Buka **Pengaturan › Alat**, lalu tekan **Sambungkan** di sebelah nama agent-nya. Untuk agent lain, tekan **Salin prompt** lalu kirim ke agent itu. Setelah itu cukup minta, misalnya "buatkan satu klip dengan OpenKlip".

Semua perintah aplikasi tersedia lewat MCP. Kalau OpenKlip terbuka, AI mengendalikan jendela itu. Kalau tertutup, mesinnya berjalan di latar dan berhenti sendiri. Memposting, mengirim pesan, menghapus, dan mengubah akun dipisah ke alat khusus yang harus menunggu izinmu.

Sambungannya hanya menerima permintaan dari komputer ini dan memakai kunci acak yang diganti setiap kali dibuka.

## Media sumber

OpenKlip hanya memakai video yang kamu taruh di folder media, channel yang kamu tandai sudah memberi izin, atau alamat video yang kamu nyatakan boleh dipakai. Pastikan kamu memang boleh memakai videonya.

## Posting

OpenKlip mengunggah langsung dari komputermu ke YouTube, Facebook, dan Instagram. Gratis, tanpa Docker dan tanpa layanan berbayar. Komputer harus menyala dan OpenKlip harus jalan saat post terbit.

YouTube sendiri yang menentukan tempat tayangnya dari bentuk dan panjang video: tegak atau kotak sampai 3 menit masuk Shorts, sisanya jadi video biasa. Facebook dan Instagram hanya menerima Reels, paling lama 90 detik di Facebook. Format yang tidak cocok dirapikan otomatis sebelum dikirim.

Kamu perlu mendaftarkan aplikasimu sendiri sekali di awal:

- **YouTube:** buka **Pengaturan › Posting › Pandu aku**. OpenKlip membuka halaman Google yang benar dan menemukan sendiri berkas yang kamu unduh. Mode Personal dari Google tidak butuh verifikasi, dan sambungannya tidak putus tiap 7 hari. Kalau halamannya tidak tersedia untukmu, panduannya punya cara lain.
- **Facebook dan Instagram:** buat aplikasi di Meta for Developers, lalu isi App ID dan App Secret di layar yang sama. Selama aplikasinya masih mode Development, post hanya terlihat oleh orang yang punya peran di aplikasi itu.

Yang sudah memakai [OpenPost](https://github.com/getopenpost/openpost) tetap bisa menyambungkannya, misalnya untuk inbox dan link pendek.

Naskah animasi dan pemilihan momen dengan AI memakai kuota akun Claude atau Codex milikmu.

Penghapus latar bekerja untuk latar polos. Latar ramai belum bisa.

## Batasan

- Saran SEO dihitung dari judul, hook, durasi, dan performa klipmu sendiri. Bukan jaminan ramai.
- Kredensial disimpan di Windows Credential Manager, atau di penyimpanan kunci desktop (Secret Service) di Linux, tidak di berkas atau log. Linux yang tidak punya Secret Service memakai berkas `rahasia.json` di folder data OpenKlip, yang hanya bisa dibaca akunmu sendiri tapi tidak dienkripsi. Pasang GNOME Keyring atau KWallet kalau ingin yang terenkripsi; isinya dipindahkan otomatis.
- Klip yang sudah terkirim tidak dikirim ulang. Kalau statusnya meragukan, OpenKlip meminta kamu memeriksanya.

## Membangun dari kode

Butuh Rust, Qt 6.8 atau lebih baru (dengan Qt Multimedia), dan FFmpeg.

```bash
cargo run --release -p openklip
```

```bash
cargo test
```

Data aplikasi bisa dipindah dengan variabel `OPENKLIP_HOME`. Alur GitHub Actions membuat folder siap pakai untuk Windows dan AppImage untuk Linux.

## Komponen pihak ketiga

Font Inter, Space Grotesk, dan Bangers memakai lisensi OFL ([Inter](crates/core/assets/OFL-Inter.txt), [Space Grotesk](crates/core/assets/OFL-SpaceGrotesk.txt), [Bangers](crates/core/assets/OFL-Bangers.txt)). Ikonnya dari Material Symbols ([Apache 2.0](crates/core/assets/LICENSE-MaterialSymbols.txt)). Gaya animasi diunduh dari [claude-animation-skills](https://github.com/artemnovitckii/claude-animation-skills) (MIT) saat kamu memasangnya. Paket siap pakai menyertakan Qt dan pustaka FFmpeg-nya (LGPL). OpenPost dijalankan sebagai program terpisah dan kodenya tidak disalin ke sini.
