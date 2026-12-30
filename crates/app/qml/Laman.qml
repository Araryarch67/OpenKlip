import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import openklip

// Kerangka laman: judul, tombol aksi, isi yang bisa digulir.
Flickable {
    id: root
    property string judul
    property string info
    property int lebar: 1120
    property alias aksi: act.data
    default property alias isi: col.data
    contentHeight: col.y + col.implicitHeight + 40
    clip: true
    // Laman yang baru dibuka muncul sambil naik sedikit.
    onVisibleChanged: if (visible) masuk.restart()
    NumberAnimation { id: masuk; target: root; property: "opacity"; from: 0; to: 1; duration: 180; easing.type: Easing.OutCubic }
    boundsBehavior: Flickable.StopAtBounds
    ScrollBar.vertical: ScrollBar {}
    RowLayout {
        id: head
        x: col.x; y: 26; width: col.width
        ColumnLayout {
            spacing: 3
            Txt { text: root.judul; bold: true; font.pixelSize: 28; Layout.fillWidth: true }
            Txt { visible: root.info; text: root.info; dim: true; Layout.fillWidth: true }
        }
        Row { id: act; spacing: 8 }
    }
    ColumnLayout {
        id: col
        width: Math.min(root.width - 56, root.lebar)
        x: Math.max(28, (root.width - width) / 2)
        y: head.y + head.height + 20
        spacing: 16
    }
}
