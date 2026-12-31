import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Analitik"
    info: "Pola dari klipmu sendiri dan dari video ramai yang dipelajari selama jeda"
    property int hari: 30
    property var a: null
    property var belajar: null
    readonly property var meriset: Store.learning
    onMerisetChanged: if (visible) Store.muatRiset(r => belajar = r)
    readonly property bool siap: Store.medsosSiap
    function muat() { if (siap) Store.ask("analytics.get", {days: hari, sort: "visibility", limit: 20}, r => a = r) }
    onHariChanged: muat()
    onVisibleChanged: if (visible) { muat(); Store.muatRiset(r => belajar = r) }
    Component.onCompleted: { muat(); Store.muatRiset(r => belajar = r) }
    aksi: [
        Pilih { value: root.hari; opsi: [{id: 7, name: "7 hari"}, {id: 30, name: "30 hari"}, {id: 90, name: "90 hari"}, {id: 365, name: "1 tahun"}]; onDipilih: i => root.hari = i },
        Btn { text: "Perbarui"; ikon: "segar"; enabled: root.siap; onClicked: Store.ask("analytics.refresh", {}, r => { Store.toast = {kind: "ok", text: Store.sendiri ? "Angka diperbarui" : "Angka terbaru sedang diambil"}; root.muat() }) }
    ]
    SaranAI {}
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
    Kartu {
        judul: "Hook tiga detik pertama"
        info: root.belajar && root.belajar.heard ? "Dari pembuka " + root.belajar.heard + " video ramai dan sepi. Dipakai automation untuk memilih awal klip berikutnya" : "Selama jeda, OpenKlip mempelajari lima detik pertama video lain, lalu membandingkan yang ramai dengan yang sepi"
        Repeater { model: root.belajar ? root.belajar.traits.filter(t => t.kind === "hook").slice(0, 6) : []
            delegate: RowLayout { required property var modelData; Layout.fillWidth: true; spacing: 12
                Txt { text: modelData.label; font.pixelSize: 13; Layout.fillWidth: true }
                Txt { text: modelData.samples + " video"; font.pixelSize: 13; dim: true }
                Txt { text: modelData.ratio.toFixed(1).replace(".", ",") + "×"; bold: true; font.pixelSize: 13; color: modelData.ratio >= 1 ? Theme.ok : Theme.warn; Layout.preferredWidth: 60; horizontalAlignment: Text.AlignRight } } }
        Txt { text: "Gaya pembuka di klipmu"; bold: true; Layout.topMargin: 6 }
        Repeater { model: root.belajar && root.belajar.styles || []
            delegate: RowLayout { required property var modelData; Layout.fillWidth: true; spacing: 12
                Txt { text: modelData.name; font.pixelSize: 13; Layout.fillWidth: true }
                Txt { text: modelData.ratio ? modelData.clips + " klip" : modelData.clips + " dari 3 klip"; font.pixelSize: 13; dim: true }
                Txt { text: modelData.ratio ? modelData.ratio.toFixed(1).replace(".", ",") + "×" : "Belum cukup"; bold: !!modelData.ratio; dim: !modelData.ratio; font.pixelSize: 13; Layout.preferredWidth: 90; horizontalAlignment: Text.AlignRight } } }
        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: "Dihitung setelah klipmu terbit lebih dari 24 jam. OpenKlip bergantian mencoba gaya yang jarang dipakai, lalu mengutamakan yang paling ramai." }
    }
    Kartu {
        judul: "Hasil riset selama jeda"
        info: !root.belajar || !root.belajar.videos ? "OpenKlip mempelajari video ramai di sekitar channel pantauanmu selama menunggu putaran berikutnya" : root.belajar.videos + " video dipelajari, terakhir " + Theme.waktu(root.belajar.at)
        aksi: Btn { ikon: "grafik"; enabled: !Store.learning; text: Store.learning ? "Meriset " + Store.learning : "Riset sekarang"; onClicked: Store.call("learn.now") }
        Repeater { model: root.belajar ? root.belajar.traits.filter(t => t.kind !== "hook" && (t.ratio >= 1.2 || t.ratio <= 0.8)).slice(0, 8) : []
            delegate: RowLayout { required property var modelData; Layout.fillWidth: true; spacing: 12
                Txt { text: modelData.label; font.pixelSize: 13; Layout.fillWidth: true }
                Txt { text: modelData.samples + " video"; font.pixelSize: 13; dim: true }
                Txt { text: modelData.ratio.toFixed(1).replace(".", ",") + "×"; bold: true; font.pixelSize: 13; color: modelData.ratio >= 1 ? Theme.ok : Theme.warn; Layout.preferredWidth: 60; horizontalAlignment: Text.AlignRight } } }
        Repeater { model: root.belajar ? root.belajar.channels.filter(c => c.keywords.length) : []
            delegate: Txt { required property var modelData; Layout.fillWidth: true; font.pixelSize: 13; dim: true; text: modelData.name + ": " + modelData.keywords.join(", ") } }
        Txt { visible: !!root.belajar && root.belajar.videos > 0; Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: "2× berarti dua kali lebih sering muncul di video yang ramai. Ini pola yang teramati, karena YouTube tidak membuka rumus algoritmanya." }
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
        Txt { visible: !(root.a && root.a.accounts || []).length; text: "Belum ada akun yang tersambung"; dim: true }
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
                Btn { ikon: "tautan"; tip: "Buka post"; visible: /^https:\/\//.test(modelData.external_url || ""); onClicked: Store.web(modelData.external_url) }
            }
        }
    }
}
