import QtQuick
import QtQuick.Layouts
import openklip

// Pilihan besar bergambar; seluruh kotaknya bisa dipencet.
Rectangle {
    id: root
    property string judul
    property string ket
    property string ikon
    property bool besar: false
    signal dipilih()
    Layout.fillWidth: true
    implicitHeight: besar ? 230 : 96
    radius: 14
    color: hh.hovered ? Theme.accentSoft : Theme.panel
    border { width: hh.hovered || activeFocus ? 2 : 1; color: hh.hovered || activeFocus ? Theme.accent : Theme.line }
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: judul
    Keys.onReturnPressed: dipilih()
    Keys.onSpacePressed: dipilih()
    HoverHandler { id: hh; cursorShape: Qt.PointingHandCursor }
    TapHandler { onTapped: root.dipilih() }
    GridLayout {
        anchors { fill: parent; margins: 22 }
        columns: root.besar ? 1 : 3
        columnSpacing: 20; rowSpacing: 12
        Rectangle { Layout.preferredWidth: root.besar ? 72 : 48; Layout.preferredHeight: width; radius: width / 2; color: Theme.accent; Layout.alignment: root.besar ? Qt.AlignHCenter : Qt.AlignVCenter
            Ikon { anchors.centerIn: parent; name: root.ikon; size: root.besar ? 36 : 25; color: "#1a0d05" } }
        ColumnLayout {
            spacing: 4; Layout.fillWidth: true
            Txt { text: root.judul; bold: true; font.pixelSize: root.besar ? 21 : 17; Layout.fillWidth: true; horizontalAlignment: root.besar ? Text.AlignHCenter : Text.AlignLeft }
            Txt { text: root.ket; dim: true; font.pixelSize: 14; Layout.fillWidth: true; horizontalAlignment: root.besar ? Text.AlignHCenter : Text.AlignLeft }
        }
        Ikon { visible: !root.besar; name: "kanan"; color: Theme.accent; size: 22 }
    }
}
