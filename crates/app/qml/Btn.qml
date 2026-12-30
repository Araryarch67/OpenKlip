import QtQuick
import QtQuick.Controls.Basic
import openklip

Button {
    id: root
    property bool primary: false
    property bool danger: false
    property bool flat2: false
    property bool on: false
    property string ikon
    property string tip
    hoverEnabled: true
    // Klik tidak mengambil fokus, jadi Spasi di editor tetap memutar video.
    focusPolicy: Qt.TabFocus
    font.pixelSize: 13
    font.weight: Font.Medium
    padding: 8
    leftPadding: text ? 13 : 8
    rightPadding: leftPadding
    opacity: enabled ? 1 : 0.4
    readonly property color fg: primary ? "#1a0d05" : danger ? Theme.bad : on ? Theme.accent : Theme.text
    background: Rectangle {
        radius: Theme.r
        color: root.primary ? (root.hovered ? "#ffa06a" : Theme.accent) : root.on ? Theme.accentSoft : root.hovered ? Theme.hover : root.flat2 ? "transparent" : Theme.raised
        border.width: root.visualFocus ? 2 : root.primary || root.flat2 ? 0 : 1
        border.color: root.visualFocus ? Theme.accent : root.on ? Theme.accent : Theme.line
    }
    contentItem: Item {
      implicitWidth: baris.implicitWidth; implicitHeight: baris.implicitHeight
      Row {
        id: baris
        // Tombol yang dilebarkan menaruh tulisannya di tengah; yang datar dipakai sebagai daftar, jadi tetap rata kiri.
        x: root.flat2 ? 0 : Math.max(0, (parent.width - width) / 2); y: (parent.height - height) / 2
        spacing: 7
        Ikon { visible: root.ikon; name: root.ikon; color: root.fg; size: 17; anchors.verticalCenter: parent.verticalCenter }
        Text { visible: root.text; text: root.text; color: root.fg; font: root.font; anchors.verticalCenter: parent.verticalCenter }
      }
    }
    HoverHandler { cursorShape: Qt.PointingHandCursor }
    Accessible.name: text || tip
    ToolTip.text: tip
    ToolTip.visible: tip && hovered
    ToolTip.delay: 500
}
