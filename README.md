# OpenKlip

Aplikasi desktop untuk mencari satu momen live yang lengkap, mengeditnya jadi klip vertikal, lalu mempostingnya. Dibuat dengan Rust dan QML. Semua proses berjalan di komputermu.

## Mulai

1. Buka OpenKlip. Panduan empat langkah muncul sekali: pasang alat, hubungkan medsos, pilih kanal, atur jadwal.
2. Tekan **Jalankan sekarang** di Ringkasan. Satu kali jalan menghasilkan paling banyak satu klip.
3. Lihat hasilnya di **Klip**. Ubah di editor kalau perlu, lalu tekan **Posting**.

Posting mati secara bawaan. Nyalakan di Pengaturan › Posting setelah kamu puas dengan hasilnya.

## Yang bisa dilakukan

| Layar | Isi |
| --- | --- |
| Kandidat | Live yang diperiksa, yang dipilih, dan alasan yang ditolak |
| Klip | Pratinjau, judul, teks, saran supaya mudah ditemukan, klip manual dari berkasmu |
| Publikasi | Status tiap platform, coba lagi, waktu tunggu kuota |
| Editor video | Potong, belah, geser, lapisan, teks, subtitle, efek, warna, LUT, transisi, layar hijau, kecepatan, gelombang suara, rekam suara, kamera, dan layar, ekspor MP4, GIF, MP3, SRT |
| Editor foto | Lapisan, teks, bentuk, kuas, hapus objek kecil, hapus latar polos, penyesuaian warna, templat, banyak halaman, ekspor PNG, JPG, WebP, PDF, GIF, MP4 |
| Animasi | Ide jadi naskah, kamu rapikan, lalu jadi video dengan 13 gaya |
| Medsos | Tulis post, kalender, jadwal rutin, inbox, analitik, ide, pustaka media, tautan pendek |

Klip otomatis disunting begini: momen dipilih AI (atau cara bawaan kalau AI tidak ada), jeda kosong dibuang, zoom berganti di tiap potongan, subtitle muncul per beberapa kata, dan bagian reaksi diperbesar. Isi **Pengaturan › Kanal › Kamera wajah** supaya perbesarannya tepat ke wajah.

Pintasan editor video: Spasi putar, S belah, Delete hapus, M penanda, T teks, Ctrl+Z urungkan, panah maju mundur satu gambar.

## Media sumber

OpenKlip hanya memakai video yang kamu taruh di folder media, atau kanal yang kamu tandai sudah memberi izin. Pastikan kamu memang boleh memakai videonya.

## Biaya posting

Posting memakai [OpenPost](https://github.com/getopenpost/openpost).

- **Gratis:** OpenPost dijalankan di komputermu lewat Docker. Komputer harus menyala saat post terbit.
- **Facebook dan Instagram:** sambungkan lewat Zernio di OpenPost. Dua akun medsos pertama gratis dan tidak perlu aplikasi pengembang. Sambungan langsung ke Meta butuh OpenPost di alamat internet publik, karena Meta mengambil videonya dari sana.
- **YouTube:** lewat Zernio juga, atau lewat aplikasi Google buatanmu sendiri. Dengan aplikasi sendiri, YouTube mengunci unggahan sebagai pribadi sampai aplikasi itu lolos audit Google.
- Versi hosted OpenPost berbayar.

Naskah animasi dan pemilihan momen dengan AI memakai kuota akun Claude atau Codex milikmu.

## Fitur OpenPost yang belum ada di sini

Agen AI di editor, tema merek, meme, foto stok, gambar buatan AI, templat tangkapan layar aplikasi, alur kerja otomatis, persetujuan klien lewat tautan, daftar orang, repost otomatis, profil gaya tulisan, serta pengelolaan organisasi dan tagihan. Semuanya tetap bisa dibuka lewat **Pustaka › Buka OpenPost**.

Penghapus latar bekerja untuk latar polos. Latar ramai belum bisa.

## Batasan

- Saran SEO dihitung dari judul, hook, durasi, dan performa klipmu sendiri. Bukan jaminan ramai.
- Kredensial disimpan di Windows Credential Manager, tidak di berkas atau log.
- Klip yang sudah terkirim tidak dikirim ulang. Kalau statusnya meragukan, OpenKlip meminta kamu memeriksanya.

## Membangun dari kode

Butuh Rust, Qt 6.8 atau lebih baru (dengan Qt Multimedia), dan FFmpeg.

```bash
cargo run --release -p openklip
```

```bash
cargo test
```

Data aplikasi bisa dipindah dengan variabel `OPENKLIP_HOME`. Alur GitHub Actions `Windows` membuat folder siap pakai untuk Windows.

## Komponen pihak ketiga

Font Inter memakai lisensi OFL ([teks lisensi](crates/core/assets/OFL-Inter.txt)). Gaya animasi diunduh dari [claude-animation-skills](https://github.com/artemnovitckii/claude-animation-skills) (MIT) saat kamu memasangnya. OpenPost dijalankan sebagai program terpisah dan kodenya tidak disalin ke sini.
