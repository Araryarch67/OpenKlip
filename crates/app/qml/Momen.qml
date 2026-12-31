import QtQuick
import QtQuick.Layouts
import openklip

// Momen dari satu video: centang yang bagus, lalu jadikan klip sekaligus.
Laman {
    id: root
    judul: "Pilih momennya"
    info: m ? m.title + (m.channel ? ", " + m.channel : "") : ""
    lebar: 860
    readonly property var m: Store.moments
    readonly property var daftar: m ? m.items : []
    readonly property var bebas: daftar.filter(x => !x.clip)
    readonly property var pilihan: bebas.filter(x => dipilih.includes(x.id))
    property var dipilih: []
    readonly property string kunci: m ? m.source + m.at : ""
    onKunciChanged: dipilih = []
    function tekan(x) {
        if (x.clip) { Store.draft = {klip: x.clip}; Store.page = "Klip"; return }
        dipilih = dipilih.includes(x.id) ? dipilih.filter(i => i !== x.id) : dipilih.concat([x.id])
    }
    function buat() { if (Store.call("moments.make", {ids: pilihan.map(x => x.id)}) !== undefined) { dipilih = []; Store.page = "Ringkasan" } }
    aksi: Btn { text: "Kembali"; ikon: "kiri"; onClicked: Store.page = "Ringkasan" }

    Txt { visible: !root.daftar.length; text: "Belum ada momen. Cari dulu dari Beranda, lewat \"Aku punya videonya\"."; dim: true; Layout.fillWidth: true }
    Txt { visible: !!root.m && !!root.m.brief; text: "Semua klipnya mengikuti brief " + (root.m && root.m.brief || ""); dim: true; font.pixelSize: 14; Layout.fillWidth: true }
    Flow {
        visible: root.bebas.length > 0
        Layout.fillWidth: true; spacing: 8
        Btn { primary: true; ikon: "kilau"; enabled: root.pilihan.length > 0 && !Store.job; text: root.pilihan.length ? "Buat " + root.pilihan.length + " klip" : "Pilih momen dulu"; onClicked: root.buat() }
        Btn { ikon: "cek"; text: root.pilihan.length === root.bebas.length ? "Batal pilih semua" : "Pilih semua"; onClicked: root.dipilih = root.pilihan.length === root.bebas.length ? [] : root.bebas.map(x => x.id) }
    }
    Txt { visible: !!Store.job; text: "Tunggu pekerjaan yang sedang berjalan selesai, baru klipnya bisa dibuat."; color: Theme.warn; font.pixelSize: 14; Layout.fillWidth: true }

    Repeater {
        model: root.daftar.length
        delegate: Rectangle {
            id: mo
            required property int index
            readonly property var x0: root.daftar[index] || ({id: 0, quote: "", from: "", seconds: 0, score: 0, why: ""})
            readonly property bool on: root.dipilih.includes(x0.id) && !x0.clip
            Layout.fillWidth: true
            implicitHeight: isi.implicitHeight + 36
            radius: Theme.rKartu
            color: on ? Theme.accentSoft : hv.hovered || activeFocus ? Theme.hover : Theme.panel
            border { width: on ? 2 : 0; color: Theme.accent }
            activeFocusOnTab: true
            Accessible.role: Accessible.CheckBox; Accessible.name: jd.text; Accessible.checked: on
            Keys.onSpacePressed: root.tekan(x0)
            Keys.onReturnPressed: root.tekan(x0)
            HoverHandler { id: hv; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.tekan(mo.x0) }
            RowLayout {
                id: isi
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 20; rightMargin: 20 }
                spacing: 16
                Centang { visible: !mo.x0.clip; on: mo.on; Layout.alignment: Qt.AlignTop; Layout.topMargin: 2 }
                Ikon { visible: !!mo.x0.clip; name: "cek"; size: 20; color: Theme.ok; Layout.alignment: Qt.AlignTop; Layout.topMargin: 2 }
                ColumnLayout { Layout.fillWidth: true; spacing: 4
                    Txt { id: jd; text: mo.x0.title || "\"" + mo.x0.quote + "\""; bold: true; font.pixelSize: 16; Layout.fillWidth: true }
                    Txt { visible: !!mo.x0.why; text: mo.x0.why; font.pixelSize: 14; Layout.fillWidth: true }
                    Txt { visible: !!mo.x0.hook; text: "Teks di video: " + mo.x0.hook; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
                    Txt { text: "Menit " + mo.x0.from + ", " + mo.x0.seconds + " detik" + (mo.x0.score ? ", nilai " + mo.x0.score + " dari 100" : "") + (mo.x0.clip ? ". Sudah dibuat, pencet untuk melihat" : ""); dim: true; font.pixelSize: 13; Layout.fillWidth: true }
                }
                Btn { ikon: "main"; text: "Tonton"; tip: "Buka bagian ini di YouTube"; onClicked: Store.web("https://www.youtube.com/watch?v=" + root.m.source + "&t=" + Math.floor(mo.x0.start) + "s") }
            }
        }
    }
}
