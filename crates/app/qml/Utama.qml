import QtQuick
import QtQuick.Layouts
import openklip

// Tombol utama yang selalu menjelaskan diri: kalau belum bisa dipencet, `kurang` menyebut apa yang harus dilakukan dulu.
ColumnLayout {
    id: root
    property alias text: b.text
    property alias ikon: b.ikon
    property string kurang
    signal clicked()
    spacing: 10
    Denyut { id: b; enabled: !root.kurang; font.pixelSize: 18; topPadding: 16; bottomPadding: 16; leftPadding: 30; rightPadding: 30; Layout.fillWidth: true; onClicked: root.clicked() }
    RowLayout {
        visible: !!root.kurang; spacing: 8; Layout.fillWidth: true
        Ikon { name: "kurang"; size: 16; color: Theme.warn }
        Txt { text: root.kurang; color: Theme.warn; font.pixelSize: 14; Layout.fillWidth: true }
    }
}
