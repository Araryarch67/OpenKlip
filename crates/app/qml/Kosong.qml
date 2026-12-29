import QtQuick
import QtQuick.Layouts
import openklip

ColumnLayout {
    id: root
    property string ikon: "kotak"
    property string judul
    property string isi
    property string tombol
    signal klik()
    spacing: 8
    Layout.fillWidth: true
    Layout.topMargin: 24; Layout.bottomMargin: 24
    Ikon { name: root.ikon; size: 34; color: Theme.faint; Layout.alignment: Qt.AlignHCenter }
    Txt { text: root.judul; bold: true; horizontalAlignment: Text.AlignHCenter; Layout.fillWidth: true }
    Txt { visible: root.isi; text: root.isi; dim: true; font.pixelSize: 13; horizontalAlignment: Text.AlignHCenter; Layout.fillWidth: true; Layout.maximumWidth: 460; Layout.alignment: Qt.AlignHCenter }
    Btn { visible: root.tombol; text: root.tombol; primary: true; Layout.alignment: Qt.AlignHCenter; Layout.topMargin: 6; onClicked: root.klik() }
}
