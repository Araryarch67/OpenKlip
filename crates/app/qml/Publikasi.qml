import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Terkirim"
    info: "Tiap tujuan berjalan sendiri. Yang gagal tidak menahan yang lain."
    readonly property var daftar: Store.clips.concat(Store.posts).filter(c => c.publications.length).sort((a, b) => a.created_at < b.created_at ? 1 : -1)
    Kosong { visible: !root.daftar.length; ikon: "kirim"; judul: "Belum ada yang diposting"; isi: "Tekan Posting pada klip yang siap, atau nyalakan posting otomatis di Pengaturan."; tombol: "Lihat klip"; onKlik: Store.page = "Klip" }
    Repeater {
        model: root.daftar
        delegate: Kartu {
            required property var modelData
            judul: modelData.title || "Tanpa judul"
            info: Theme.waktu(modelData.created_at)
            Repeater {
                model: modelData.publications
                delegate: BarisTerbit {}
            }
        }
    }
}
