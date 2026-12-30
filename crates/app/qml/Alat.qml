import QtQuick
import QtQuick.Layouts
import openklip

Kartu {
    id: root
    property bool wajib: false
    judul: "Alat"
    info: "OpenKlip memakai alat gratis ini di belakang layar"
    aksi: [ Btn { text: "Periksa ulang"; ikon: "segar"; onClicked: Store.call("tools.check") } ]
    PilihBerkas { id: cari; property string alat; title: "Pilih " + (alat === "ffmpeg" ? "ffmpeg" : "yt-dlp"); onDipilih: p => Store.call("tools.locate", {id: alat, path: p}) }
    Txt { visible: !Store.tools.length; text: "Memeriksa…"; dim: true }
    Repeater {
        model: Store.tools.filter(t => !(Store.sendiri && t.id === "docker") && (!root.wajib || t.required || t.id === "whisper"))
        delegate: RowLayout {
            id: al
            required property var modelData
            Layout.fillWidth: true
            spacing: 12
            Ikon { name: al.modelData.ok ? "cek" : "tutup"; color: al.modelData.ok ? Theme.ok : al.modelData.required ? Theme.bad : Theme.faint; Layout.alignment: Qt.AlignTop; Layout.topMargin: 2 }
            ColumnLayout {
                spacing: 2; Layout.fillWidth: true
                Txt { text: al.modelData.name + (al.modelData.required ? "" : " (opsional)"); Layout.fillWidth: true }
                Txt { text: al.modelData.ok ? al.modelData.detail || al.modelData.why : al.modelData.detail && al.modelData.detail !== "Belum terpasang" ? al.modelData.detail : al.modelData.why; dim: true; font.pixelSize: 13; Layout.fillWidth: true; maximumLineCount: 2; elide: Text.ElideRight }
            }
            Btn { text: "Pilih lokasi"; tip: "Sudah punya? Tunjukkan berkas programnya"; visible: !al.modelData.ok && !al.modelData.installing && ["ffmpeg", "ytdlp"].includes(al.modelData.id); onClicked: { cari.alat = al.modelData.id; cari.open() } }
            Btn { text: al.modelData.installing ? "Memasang…" : "Pasang"; primary: al.modelData.required; enabled: !al.modelData.installing; visible: !al.modelData.ok && al.modelData.can_install; onClicked: Store.call("tools.install", {id: al.modelData.id}) }
            Btn { text: "Cara pasang"; visible: !al.modelData.ok && !al.modelData.can_install && !!al.modelData.link; onClicked: Qt.openUrlExternally(al.modelData.link) }
        }
    }
}
