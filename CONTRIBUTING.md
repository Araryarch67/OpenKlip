# Ikut membangun OpenKlip

Terima kasih sudah mau membantu. Laporan bug, ide, perbaikan teks, dan kode semuanya berguna.

## Melapor

Pakai [formulir laporan](https://github.com/Araryarch67/OpenKlip/issues/new/choose). Jangan sertakan kunci, token, atau isi `rahasia.json`. Untuk celah keamanan, ikuti [SECURITY.md](SECURITY.md).

## Menyiapkan

Kamu butuh Rust terbaru, Qt 6.8+ (dengan Qt Multimedia), dan FFmpeg.

Pakai folder data terpisah supaya klip dan akunmu tidak tersentuh saat mencoba:

```bash
OPENKLIP_HOME=/tmp/openklip-coba cargo run -p openklip
```

Matikan **Lewati revisi** di Pengaturan › Posting sebelum mencoba automation dengan akun sungguhan.

## Sebelum mengirim

```bash
cargo clippy --workspace
```

```bash
cargo test --workspace
```

Tes lengkap memakan beberapa menit karena merender video sungguhan dengan FFmpeg. Tidak ada tes yang memposting ke akun asli.

## Merilis (untuk pengelola)

Naikkan versi di `Cargo.toml`, tulis `packaging/catatan/vX.Y.Z.md`, lalu push ke `master`. GitHub menguji, membuat paket, memberi tag, dan menerbitkannya dalam satu putaran. Kalau ada tes yang gagal, tidak ada yang terbit.

## Aturan kode

- Harus jalan di Windows dan Linux.
- Fitur editor baru harus ada di tampilan, pratinjau, hasil render, undo, dan MCP. Pratinjau harus sama dengan hasil render.
- Teks penjelasan memakai bahasa Indonesia yang sederhana. Istilah editor yang umum, seperti mask, overlay, dan keyframe, tidak diterjemahkan.
- Jangan menyalin kode berlisensi AGPL atau aset yang lisensinya tidak jelas.
- Satu pull request untuk satu perubahan. Jelaskan alasannya, dan sertakan gambar kalau tampilannya berubah.

Dengan mengirim perubahan, kamu setuju kodenya dilisensikan dengan [GPL-3.0](LICENSE).
