import QtQuick
import QtQuick.Controls.Basic
import openklip

Button {
    id: root
    property string ikon
    property string halaman
    property bool aktif: Store.page === halaman
    implicitHeight: 50
    hoverEnabled: true
    onClicked: Store.page = halaman
    background: Rectangle { radius: Theme.r; color: root.aktif ? Theme.accentSoft : root.hovered ? Theme.hover : "transparent"; border.width: root.visualFocus ? 2 : 0; border.color: Theme.accent }
    contentItem: Item {
        Ikon { x: 4; size: 23; anchors.verticalCenter: parent.verticalCenter; name: root.ikon; color: root.aktif ? Theme.accent : Theme.dim }
        Text { x: 40; anchors.verticalCenter: parent.verticalCenter; text: root.text; color: root.aktif ? Theme.text : Theme.dim; font.pixelSize: 16; font.weight: root.aktif ? Font.DemiBold : Font.Normal }
    }
    HoverHandler { cursorShape: Qt.PointingHandCursor }
}
