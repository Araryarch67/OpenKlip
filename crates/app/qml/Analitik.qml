import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Analitik"
    info: "Pola dari klipmu sendiri, bukan tebakan soal algoritma"
    property int hari: 30
    property var a: null
    readonly property bool siap: Store.medsosSiap
    function muat() { if (siap) Store.ask("analytics.get", {days: hari, sort: "visibility", limit: 20}, r => a = r) }
    onHariChanged: muat()
    onVisibleChanged: if (visible) muat()
    Component.onCompleted: muat()
    aksi: [
        Pilih { value: root.hari; opsi: [{id: 7, name: "7 hari"}, {id: 30, name: "30 hari"}, {id: 90, name: "90 hari"}, {id: 365, name: "1 tahun"}]; onDipilih: i => root.hari = i },
        Btn { text: "Perbarui"; ikon: "segar"; enabled: root.siap; onClicked: Store.ask("analytics.refresh", {}, r => { Store.toast = {kind: "ok", text: Store.sendiri ? "Angka diperbarui" : "Angka terbaru sedang diambil"}; root.muat() }) }
    ]
    Kartu {
        judul: "Yang terbukti bekerja di klipmu"
        info: "Dihitung dari klip yang sudah terbit, dibandingkan pada umur yang sama"
        readonly property var pola: Store.analytics.patterns || []
        Txt { visible: !parent.parent.pola.length; dim: true; Layout.fillWidth: true; text: "Datanya belum cukup. Pola muncul setelah minimal " + (Store.analytics.min_sample || 5) + " klip terbit di satu platform dan umurnya lewat 24 jam." }
        Repeater {
            model: (parent.parent.pola || []).slice(0, 12)
            delegate: RowLayout {
                required property var modelData
                Layout.fillWidth: true; spacing: 12
                Txt { text: Theme.nama(modelData.platform); font.pixelSize: 13; dim: true; Layout.preferredWidth: 90 }
                Txt { text: modelData.label; font.pixelSize: 13; Layout.fillWidth: true }
                Txt { text: modelData.samples + " klip"; font.pixelSize: 13; dim: true }
                Txt { readonly property real x2: modelData.ratio; text: (x2 >= 1 ? "+" : "") + Math.round((x2 - 1) * 100) + "%"; bold: true; font.pixelSize: 13; color: x2 >= 1 ? Theme.ok : Theme.warn; Layout.preferredWidth: 60; horizontalAlignment: Text.AlignRight }
            }
        }
    }
    Terkunci {}
    Kartu {
        visible: root.siap && !Store.sendiri
        judul: "Pengikut semua akun"
        Batang { visible: !!root.a && (root.a.follower_series || []).length > 1; Layout.fillWidth: true; data2: root.a && root.a.follower_series || [] }
        Txt { visible: !root.a || (root.a.follower_series || []).length <= 1; dim: true; text: "Grafik muncul setelah ada data dari beberapa hari" }
    }
    Kartu {
        visible: root.siap
        judul: "Akun"
        Repeater {
            model: root.a && root.a.accounts || []
            delegate: RowLayout {
                required property var modelData
                Layout.fillWidth: true; spacing: 12
                Txt { text: Theme.nama(modelData.platform); Layout.preferredWidth: 100 }
                Txt { text: (Store.sendiri ? "" : "@") + modelData.username; dim: true; Layout.fillWidth: true }
                Txt { text: { const s = modelData.follower_series || []; return s.length ? Theme.angka(s[s.length - 1].value) + " pengikut" : "" } }
                Txt { visible: !!modelData.follower_delta; color: modelData.follower_delta > 0 ? Theme.ok : Theme.bad; text: (modelData.follower_delta > 0 ? "+" : "") + (modelData.follower_delta || 0) }
                Txt { visible: !!modelData.error_message; text: modelData.error_message || ""; color: Theme.warn; font.pixelSize: 12; Layout.maximumWidth: 260 }
            }
        }
    }
    Kartu {
        visible: root.siap
        judul: "Post teratas"
        Txt { visible: !root.a || !(root.a.content || []).length; dim: true; text: "Belum ada post dalam rentang ini" }
        Repeater {
            model: root.a && root.a.content || []
            delegate: RowLayout {
                required property var modelData
                Layout.fillWidth: true; spacing: 12
                Txt { text: Theme.nama(modelData.platform); dim: true; font.pixelSize: 13; Layout.preferredWidth: 90 }
                Txt { text: modelData.title || modelData.excerpt; Layout.fillWidth: true; elide: Text.ElideRight; wrapMode: Text.NoWrap }
                Txt { visible: !!modelData.visibility; text: modelData.visibility ? Theme.angka(modelData.visibility.value) + " tayangan" : ""; font.pixelSize: 13 }
                Txt { text: Theme.angka(modelData.engagement) + " interaksi"; dim: true; font.pixelSize: 13 }
                Btn { ikon: "tautan"; tip: "Buka post"; visible: /^https:\/\//.test(modelData.external_url || ""); onClicked: Qt.openUrlExternally(modelData.external_url) }
            }
        }
    }
}
