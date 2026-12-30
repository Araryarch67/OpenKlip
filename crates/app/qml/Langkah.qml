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
    implicitHeight: Math.max(bulat.height, col.implicitHeight) + 40
    radius: Theme.rKartu
    color: giliran ? Theme.accentSoft : Theme.panel
    border { width: giliran ? 2 : 0; color: Theme.accent }
    Behavior on color { ColorAnimation { duration: 200 } }
    Bunga {
        id: bulat
        x: 18; y: 18; width: 46; height: 46; kelopak: 5 + (root.no - 1) % 3
        color: root.sudah ? Theme.ok : root.giliran ? Theme.accent : Theme.hover
        Text { visible: !root.sudah; anchors.centerIn: parent; text: root.no; color: root.giliran ? Theme.diAccent : Theme.text; font.pixelSize: 19; font.weight: Font.Bold }
        Ikon { visible: root.sudah; anchors.centerIn: parent; name: "cek"; size: 22; color: Theme.diOk }
    }
    ColumnLayout {
        id: col
        x: 78; y: 20; width: root.width - x - 20
        spacing: 12
        Txt { text: root.judul; bold: true; font.pixelSize: 18; Layout.fillWidth: true; Layout.topMargin: 7 }
        Txt { visible: !!root.bantu; text: root.bantu; dim: true; font.pixelSize: 14; Layout.fillWidth: true; Layout.topMargin: -6 }
    }
}
