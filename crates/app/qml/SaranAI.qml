import QtQuick
import QtQuick.Layouts
import openklip

// Progres monetisasi, jam upload, dan saran.md yang selalu dibaca AI.
ColumnLayout {
    id: root
    property var d: null
    property bool isiPenuh: false
    spacing: 16
    Layout.fillWidth: true
    function muat() { Store.ask("saran.get", {}, r => { d = r; if (!catatan.diubah) catatan.text = r.note }) }
    readonly property var mengevaluasi: Store.reviewing
    onMengevaluasiChanged: if (visible) muat()
    onVisibleChanged: if (visible) muat()
    Component.onCompleted: muat()

    component Progres: ColumnLayout {
        id: pg
        property string label
        property var kini: null
        property int tujuan: 1
        property var naik: null
        spacing: 5; Layout.fillWidth: true
        RowLayout { spacing: 8; Layout.fillWidth: true
            Txt { text: pg.label; font.pixelSize: 13; Layout.fillWidth: true }
            Txt { visible: !!pg.naik; text: (pg.naik > 0 ? "+" : "") + Theme.angka(pg.naik) + " seminggu"; font.pixelSize: 13; color: pg.naik > 0 ? Theme.ok : Theme.warn }
            Txt { text: Theme.angka(pg.kini) + " dari " + Theme.angka(pg.tujuan); font.pixelSize: 13; bold: true }
        }
        Rectangle { Layout.fillWidth: true; implicitHeight: 8; radius: 4; color: Theme.bg
            Rectangle { height: parent.height; radius: 4; color: Theme.accent; width: pg.kini ? Math.max(8, parent.width * Math.min(1, pg.kini / pg.tujuan)) : 0 } }
    }

    Kartu {
        id: tj
        judul: "Menuju monetisasi"
        info: "1.000 subscriber, ditambah 10 juta views Shorts dalam 90 hari atau 4.000 jam tonton video panjang dalam setahun"
        readonly property var t: root.d && root.d.target
        Txt { visible: !tj.t || !tj.t.channels.length; dim: true; Layout.fillWidth: true; text: "Angkanya diambil sekali sehari setelah akun YouTube tersambung" }
        Repeater {
            model: tj.t ? tj.t.channels.length : 0
            delegate: ColumnLayout {
                id: ch
                required property int index
                readonly property var m: tj.t.channels[index] || ({now: {}})
                spacing: 10; Layout.fillWidth: true
                Txt { text: ch.m.name || ""; bold: true }
                Progres { label: "Subscriber"; kini: ch.m.now.subscribers; tujuan: tj.t.subscribers; naik: ch.m.week && ch.m.week.subscribers }
                Progres { label: "Views Shorts, 90 hari"; kini: ch.m.now.shorts_views; tujuan: tj.t.shorts_views; naik: ch.m.week && ch.m.week.shorts_views }
            }
        }
        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: "Views di sini perkiraan, karena YouTube hanya menghitung penonton dari feed Shorts. Jam tonton dan angka resminya ada di YouTube Studio, menu Penghasilan." }
        RowLayout { spacing: 10; Layout.fillWidth: true
            Ikon { name: "kurang"; color: Theme.warn; size: 18 }
            Txt { Layout.fillWidth: true; font.pixelSize: 13; text: "Klip orang lain yang hanya dipotong bisa ditolak YouTube, walau pemiliknya mengizinkan. Tambahkan komentar, suara, atau cerita sendiri." }
            Btn { text: "Baca aturannya"; flat2: true; onClicked: Store.web("https://support.google.com/youtube/answer/1311392") }
        }
    }

    Kartu {
        id: jm
        judul: "Jam upload"
        readonly property var h: root.d && root.d.hours
        info: !h || !h.ready ? "Jam posting sedang disebar untuk mencari yang paling ramai" : "Antrean posting mengikuti jam yang paling ramai"
        Repeater {
            model: jm.h ? jm.h.windows.filter(w => w.videos > 0) : []
            delegate: RowLayout {
                id: jb
                required property var modelData
                Layout.fillWidth: true; spacing: 12
                Txt { text: jb.modelData.label; font.pixelSize: 13; Layout.preferredWidth: 110 }
                Txt { text: jb.modelData.best ? "Paling ramai" : jb.modelData.quiet ? "Dihindari" : ""; font.pixelSize: 13; dim: true; Layout.fillWidth: true }
                Txt { text: jb.modelData.enough ? jb.modelData.videos + " video" : jb.modelData.videos + " dari 3 video"; font.pixelSize: 13; dim: true }
                Txt { text: jb.modelData.enough ? jb.modelData.ratio.toFixed(1).replace(".", ",") + "×" : "Belum cukup"; bold: jb.modelData.enough; dim: !jb.modelData.enough; font.pixelSize: 13; Layout.preferredWidth: 90; horizontalAlignment: Text.AlignRight }
            }
        }
        Txt { visible: !jm.h || !jm.h.ready; Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Hasilnya dipakai setelah 3 rentang jam masing-masing punya 3 video yang umurnya lewat 24 jam" }
    }

    Kartu {
        judul: "Saran untuk AI"
        info: root.d && root.d.daily ? "Terakhir dievaluasi " + Theme.waktu(root.d.daily) : "Isi saran.md, dibaca AI setiap membuat klip"
        aksi: Btn { ikon: "kilau"; enabled: !Store.reviewing && !Store.job && !!Store.settings.ai_planner; text: Store.reviewing ? "AI sedang belajar" : "Evaluasi sekarang"; tip: Store.reviewing || ""; onClicked: Store.call("saran.now") }
        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Tiap hari AI membandingkan videomu yang ramai dan yang sepi. Video dengan kurang dari 100 views setelah 24 jam, atau jauh di bawah biasanya, dipelajari satu per satu." }
        Txt { text: "Pelajaran yang sedang dipakai"; bold: true; Layout.topMargin: 4 }
        Txt { visible: !root.d || !root.d.lessons.length; dim: true; font.pixelSize: 13; text: "Belum ada. Muncul setelah evaluasi pertama." }
        Repeater {
            model: root.d ? root.d.lessons : []
            delegate: RowLayout {
                id: pj
                required property var modelData
                Layout.fillWidth: true; spacing: 12
                ColumnLayout { spacing: 2; Layout.fillWidth: true
                    Txt { text: pj.modelData.text; font.pixelSize: 14; Layout.fillWidth: true }
                    Txt { text: "Dari: " + pj.modelData.from; dim: true; font.pixelSize: 12; Layout.fillWidth: true } }
                Btn { flat2: true; ikon: "hapus"; tip: "Buang pelajaran ini"; onClicked: { Store.call("saran.forget", {id: pj.modelData.id}); root.muat() } }
            }
        }
        Txt { visible: !!root.d && root.d.reviews.length > 0; text: "Hasil evaluasi"; bold: true; Layout.topMargin: 4 }
        Repeater {
            model: root.d ? root.d.reviews.slice(0, 5) : []
            delegate: ColumnLayout {
                id: ev
                required property var modelData
                spacing: 2; Layout.fillWidth: true
                Txt { text: ev.modelData.title + (ev.modelData.views !== null ? ": " + Theme.angka(ev.modelData.views) + " views" + (ev.modelData.usual ? ", biasanya " + Theme.angka(ev.modelData.usual) : "") : ""); font.pixelSize: 14; Layout.fillWidth: true }
                Txt { text: ev.modelData.reason; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
            }
        }
        Isian { id: catatan; property bool diubah: false; Layout.topMargin: 4; label: "Catatanmu untuk AI. Selalu diikuti dan tidak pernah ditimpa"; multi: true; placeholder: "Misalnya: jangan pakai kata viral, sebut nama gamenya di judul"; onUbah: diubah = true }
        RowLayout { spacing: 8
            Btn { text: "Simpan catatan"; enabled: catatan.diubah; onClicked: if (Store.call("saran.save", {note: catatan.text}) !== undefined) { catatan.diubah = false; Store.toast = {kind: "ok", text: "Catatan disimpan di saran.md"}; root.muat() } }
            Btn { text: root.isiPenuh ? "Tutup saran.md" : "Lihat saran.md"; flat2: true; onClicked: root.isiPenuh = !root.isiPenuh }
            Btn { text: "Buka foldernya"; flat2: true; enabled: !!root.d; onClicked: Store.ask("link.open", {target: root.d.folder}, () => {}, e => Store.gagal(e)) }
        }
        Txt { visible: root.isiPenuh && !!root.d; Layout.fillWidth: true; font.pixelSize: 13; dim: true; textFormat: Text.PlainText; text: root.d ? root.d.text : "" }
    }
}
