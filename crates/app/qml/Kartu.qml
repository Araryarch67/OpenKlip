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
    radius: Theme.rKartu
    implicitHeight: col.implicitHeight + 40 + (head.visible ? head.height + 10 : 0)
    implicitWidth: 300
    Layout.fillWidth: true
    RowLayout {
        id: head
        visible: root.judul || act.children.length > 0
        x: 20; y: 18
        width: parent.width - 40
        ColumnLayout {
            spacing: 2
            Txt { text: root.judul; bold: true; font.pixelSize: 17; Layout.fillWidth: true }
            Txt { visible: root.info; text: root.info; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
        }
        Row { id: act; spacing: 8; Layout.alignment: Qt.AlignRight | Qt.AlignTop }
    }
    ColumnLayout {
        id: col
        x: 20
        y: head.visible ? head.y + head.height + 12 : 20
        width: parent.width - 40
        spacing: root.jarak
    }
}
