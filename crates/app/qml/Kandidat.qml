import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Kandidat"
    info: "Live yang diperiksa pada jalan terakhir dan alasannya"
    readonly property var nama: Store.settings.channels.reduce((o, c) => { o[c.id] = c.name; return o }, {})
    aksi: [ Btn { text: "Jalankan sekarang"; primary: true; ikon: "main"; enabled: { Store.jobs; return Store.bisaJalan("") } onClicked: Store.call("run.now") } ]
    Kartu {
        Kosong { visible: !Store.candidates.length; ikon: "daftar"; judul: "Belum ada kandidat"; isi: "Jalankan sekali untuk melihat live mana yang dipilih dan kenapa yang lain dilewati." }
        Repeater {
            model: Store.candidates
            delegate: ColumnLayout {
                required property var modelData
                required property int index
                Layout.fillWidth: true
                spacing: 4
                Rectangle { visible: index > 0; Layout.fillWidth: true; height: 1; color: Theme.line; Layout.bottomMargin: 8 }
                RowLayout {
                    Layout.fillWidth: true
                    Txt { text: modelData.title || modelData.source_id; bold: modelData.decision === "selected"; Layout.fillWidth: true }
                    Pill { text: ({selected: "Dipilih", rejected: "Ditolak", not_tried: "Belum dicoba"})[modelData.decision] || "Dilewati"; kind: modelData.decision === "selected" ? "ok" : modelData.decision === "rejected" ? "bad" : "" }
                }
                Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13
                    text: [root.nama[modelData.channel_id] || modelData.channel_id, modelData.pool === "recent" ? "live baru" : "arsip", modelData.views !== null ? Theme.angka(modelData.views) + " tayangan" : "", modelData.ended_at ? "selesai " + Theme.waktu(modelData.ended_at) : ""].filter(x => x).join(", ") }
                Txt { visible: !!modelData.reason; text: modelData.reason || ""; font.pixelSize: 13; Layout.fillWidth: true; color: modelData.decision === "rejected" ? Theme.warn : Theme.dim }
            }
        }
    }
}
