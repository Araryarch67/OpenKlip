import QtQuick
import QtQuick.Layouts
import openklip

Rectangle {
    id: root
    property string judul
    property string info
    default property alias isi: col.data
    property alias aksi: act.data
    property int jarak: 12
    color: Theme.panel
    radius: 12
    border.color: Theme.line
    implicitHeight: col.implicitHeight + 32 + (head.visible ? head.height + 12 : 0)
    implicitWidth: 300
    Layout.fillWidth: true
    RowLayout {
        id: head
        visible: root.judul || act.children.length > 0
        x: 16; y: 14
        width: parent.width - 32
        ColumnLayout {
            spacing: 2
            Txt { text: root.judul; bold: true; font.pixelSize: 15; Layout.fillWidth: true }
            Txt { visible: root.info; text: root.info; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
        }
        Row { id: act; spacing: 8; Layout.alignment: Qt.AlignRight | Qt.AlignTop }
    }
    ColumnLayout {
        id: col
        x: 16
        y: head.visible ? head.y + head.height + 12 : 16
        width: parent.width - 32
        spacing: root.jarak
    }
}
