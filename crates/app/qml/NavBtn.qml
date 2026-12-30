import QtQuick
import QtQuick.Controls.Basic
import openklip

Button {
    id: root
    property string ikon
    property string halaman
    property bool aktif: Store.page === halaman
    implicitHeight: 48; topPadding: 0; bottomPadding: 0; leftPadding: 12
    hoverEnabled: true
    onClicked: Store.page = halaman
    background: Rectangle { radius: height / 2; Behavior on color { ColorAnimation { duration: Theme.cepat } } color: root.aktif ? Theme.accentSoft : root.hovered ? Theme.hover : "transparent"; border.width: root.visualFocus ? 2 : 0; border.color: Theme.accent }
    contentItem: Item {
        Ikon { x: 4; size: 23; anchors.verticalCenter: parent.verticalCenter; name: root.ikon; penuh: root.aktif; color: root.aktif ? Theme.diSoft : Theme.dim }
        Text { x: 40; anchors.verticalCenter: parent.verticalCenter; text: root.text; color: root.aktif ? Theme.diSoft : Theme.dim; font.family: Theme.font; font.pixelSize: 15; font.weight: root.aktif ? Font.DemiBold : Font.Normal }
    }
    HoverHandler { cursorShape: Qt.PointingHandCursor }
}
