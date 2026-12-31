import QtQuick
import QtQuick.Layouts
import openklip

// Pintu ke semua alat buatan sendiri.
Laman {
    judul: "Mau buat apa?"
    lebar: 860
    PilihBesar { judul: "Klip sesuai brief"; ket: "Untuk kampanye clipper: aturan dari foto, PDF, atau teks diikuti dan diperiksa"; ikon: "cek"; onDipilih: Store.page = "Brief" }
    PilihBesar { judul: "Edit video"; ket: "Potong, gabung, beri teks, efek, dan suara"; ikon: "gunting"; onDipilih: Store.page = "Editor" }
    PilihBesar { judul: "Edit foto"; ket: "Thumbnail, poster, dan gambar untuk post"; ikon: "gambar"; onDipilih: Store.page = "Foto" }
    PilihBesar { judul: "Animasi dari ide"; ket: "Tulis idenya, periksa naskahnya, lalu jadi video"; ikon: "kilau"; onDipilih: Store.page = "Animasi" }
    PilihBesar { judul: "Gabungkan klip jadi video panjang"; ket: "Beberapa klip jadi satu video landscape untuk YouTube"; ikon: "klip"; onDipilih: { Store.draft = {panjang: true}; Store.page = "Klip" } }
}
