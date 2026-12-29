import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import openklip

Rectangle {
    id: root
    color: Theme.bg
    property int langkah: 0
    readonly property var judul: ["Pasang alatnya", "Hubungkan medsos", "Pilih kanal", "Siap jalan"]
    MouseArea { anchors.fill: parent }
    Flickable {
        anchors { fill: parent; bottomMargin: 76 }
        contentHeight: col.implicitHeight + 90
        clip: true
        ScrollBar.vertical: ScrollBar {}
        ColumnLayout {
            id: col
            width: Math.min(parent.width - 60, 720)
            x: (parent.width - width) / 2; y: 50
            spacing: 18
            Txt { text: "Selamat datang di OpenKlip"; bold: true; font.pixelSize: 27 }
            Txt { text: "Empat langkah, sekali saja. Semuanya bisa diubah lagi nanti di Pengaturan."; dim: true; Layout.fillWidth: true }
            RowLayout {
                spacing: 6
                Repeater {
                    model: root.judul
                    delegate: ColumnLayout {
                        required property string modelData
                        required property int index
                        spacing: 6
                        Rectangle { Layout.fillWidth: true; height: 4; radius: 2; color: index <= root.langkah ? Theme.accent : Theme.line }
                        Txt { text: (index + 1) + ". " + modelData; font.pixelSize: 13; dim: index !== root.langkah; Layout.fillWidth: true }
                    }
                }
            }
            Loader { Layout.fillWidth: true; active: root.langkah === 0; visible: active; sourceComponent: Alat { wajib: true } }
            Loader { Layout.fillWidth: true; active: root.langkah === 1; visible: active; source: "Posting.qml" }
            Loader { Layout.fillWidth: true; active: root.langkah === 2; visible: active; source: "Kanal.qml" }
            Kartu {
                visible: root.langkah === 3
                judul: "Mau jalan otomatis?"
                Saklar { id: auto; text: "Cari dan buat klip tiap 15 menit selama OpenKlip terbuka"; checked: true; Layout.fillWidth: true }
                Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: Store.settings.publishing_enabled ? "Klip yang jadi langsung diposting ke akunmu." : "Klip yang jadi disimpan dulu di komputer. Kamu yang menekan Posting." }
            }
        }
    }
    Rectangle {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 76; color: Theme.panel
        Rectangle { width: parent.width; height: 1; color: Theme.line }
        RowLayout {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(parent.width - 60, 720); x: (parent.width - width) / 2
            Btn { text: "Kembali"; visible: root.langkah > 0; onClicked: root.langkah-- }
            Item { Layout.fillWidth: true }
            Btn { text: "Lewati panduan"; flat2: true; visible: root.langkah < 3; onClicked: Store.simpan({setup_done: true}) }
            Btn { text: root.langkah < 3 ? "Lanjut" : "Mulai"; primary: true; onClicked: if (root.langkah < 3) root.langkah++; else Store.simpan({setup_done: true, schedule_enabled: auto.checked}) }
        }
    }
}
