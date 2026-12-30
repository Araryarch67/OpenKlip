import QtQuick
import QtQuick.Layouts
import openklip

// Satu langkah bernomor. Yang sedang dikerjakan menyala, yang sudah selesai bercentang, yang belum giliran redup.
Rectangle {
    id: root
    property int no: 1
    property string judul
    property string bantu
    property bool sudah: false
    property bool giliran: false
    default property alias isi: col.data
    Layout.fillWidth: true
    implicitHeight: Math.max(bulat.height, col.implicitHeight) + 32
    radius: 12
    color: giliran ? Theme.accentSoft : Theme.panel
    border { width: giliran ? 2 : 1; color: giliran ? Theme.accent : Theme.line }
    Rectangle {
        id: bulat
        x: 18; y: 16; width: 40; height: 40; radius: 20
        color: root.sudah ? Theme.ok : root.giliran ? Theme.accent : Theme.hover
        Text { visible: !root.sudah; anchors.centerIn: parent; text: root.no; color: root.giliran ? "#1a0d05" : Theme.text; font.pixelSize: 20; font.weight: Font.Bold }
        Ikon { visible: root.sudah; anchors.centerIn: parent; name: "cek"; size: 22; color: "#0d1a12" }
    }
    ColumnLayout {
        id: col
        x: 76; y: 16; width: root.width - x - 20
        spacing: 12
        Txt { text: root.judul; bold: true; font.pixelSize: 18; Layout.fillWidth: true; Layout.topMargin: 7 }
        Txt { visible: !!root.bantu; text: root.bantu; dim: true; font.pixelSize: 14; Layout.fillWidth: true; Layout.topMargin: -6 }
    }
}
