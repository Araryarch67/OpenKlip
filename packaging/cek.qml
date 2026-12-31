import QtQuick
import openklip

// Pemeriksaan paket di CI: buka semua halaman dan pakai editor sebentar, lalu keluar. Dijalankan dengan `--uji`.
Item {
    id: u
    property var jendela
    property int n: 0
    property var e
    readonly property var laman: ["Ringkasan", "Momen", "Buat", "Brief", "Alur", "Kandidat", "Klip", "Publikasi", "Foto", "Animasi", "Unggah", "Tulis", "Kalender", "Inbox", "Analitik", "Ide", "Pustaka", "Pengaturan", "Editor"]
    function cari(o, nama) { if (o[nama] !== undefined) return o; for (const c of o.children || []) { const r = cari(c, nama); if (r) return r } return null }
    Timer {
        interval: 900; running: true; repeat: true
        onTriggered: {
            const i = u.n++
            if (i < u.laman.length) Store.page = u.laman[i]
            else if (i === u.laman.length) {
                u.e = u.cari(u.jendela.akar, "gunting"); u.e.aksi("editor.new")
                u.e.aksi("editor.overlay", {shape: "bintang", t: 0}); u.e.teksBaru({text: "Cek"})
            } else if (i === u.laman.length + 2) {
                const o = u.e.doc.overlay[0]; u.e.set(o.id, {blend: "screen", anims: {enter: "pop"}}); u.e.sel = o.id
                u.e.aksi("editor.key", {id: o.id, t: 0, action: "add"}); u.e.aksi("editor.key", {id: o.id, t: 1, action: "add"})
            } else if (i === u.laman.length + 4) { console.log("CEK SELESAI " + u.e.doc.overlay.length + " " + u.e.doc.text.length); Qt.quit() }
        }
    }
}
