import QtQuick
import QtQuick.Layouts
import openklip

Kartu {
    id: root
    readonly property var u: Store.update
    judul: "Pembaruan"
    info: "Kamu memakai versi " + Store.version
    aksi: Btn { visible: !["unduh", "siap", "tersedia"].includes(root.u.state); text: "Cek sekarang"; ikon: "segar"; onClicked: Store.call("update.check") }
    Saklar { text: "Perbarui otomatis"; checked: !!Store.settings.auto_update; Layout.fillWidth: true; onDiubah: on => { if (!Store.simpan({auto_update: on})) checked = !on } }
    Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Versi baru diunduh dari GitHub dan diperiksa keasliannya. Dipasang saat jendela OpenKlip ditutup dan tidak ada pekerjaan, atau saat OpenKlip dibuka lagi." }
    ColumnLayout {
        visible: root.u.state === "unduh"; Layout.fillWidth: true; spacing: 8
        Txt { text: "Mengunduh versi " + root.u.version + ", " + root.u.progress + "%"; Layout.fillWidth: true }
        Rectangle { Layout.fillWidth: true; implicitHeight: 6; radius: 3; color: Theme.raised; Rectangle { width: parent.width * (root.u.progress || 0) / 100; height: 6; radius: 3; color: Theme.accent; Behavior on width { NumberAnimation { duration: Theme.cepat } } } }
    }
    Txt { visible: root.u.state === "gagal"; Layout.fillWidth: true; color: Theme.warn; text: "Pembaruan belum berhasil: " + root.u.error }
    ColumnLayout {
        visible: ["siap", "tersedia"].includes(root.u.state); Layout.fillWidth: true; spacing: 10
        Txt { Layout.fillWidth: true; bold: true; text: "Versi " + root.u.version + (root.u.state === "siap" ? " sudah diunduh" : " sudah terbit") }
        Txt { Layout.fillWidth: true; visible: !!root.u.notes; dim: true; font.pixelSize: 13; textFormat: Text.MarkdownText; text: root.u.notes || ""; maximumLineCount: 14; elide: Text.ElideRight }
        Btn { visible: root.u.state === "siap"; primary: true; ikon: "unduh"; text: "Pasang dan buka lagi"; enabled: !Store.job; tip: Store.job ? "Tunggu pekerjaan yang berjalan selesai" : "OpenKlip ditutup sebentar, lalu terbuka lagi"; onClicked: Store.call("update.apply") }
        Btn { visible: root.u.state === "tersedia"; primary: true; ikon: "tautan"; text: "Buka halaman unduhan"; onClicked: Store.web(root.u.page) }
    }
}
