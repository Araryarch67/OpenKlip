import QtQuick
import openklip

// Tombol yang harus dipencet sekarang: besar, dengan cincin berdenyut di sekelilingnya.
Btn {
    id: root
    property bool tunjuk: enabled
    primary: true
    Rectangle {
        z: -1; visible: root.tunjuk && root.visible
        anchors.centerIn: parent
        width: parent.width + 2 * tebal; height: parent.height + 2 * tebal; radius: height / 2
        property real tebal: 0
        color: "transparent"; border.color: Theme.accent; border.width: 3
        opacity: 1 - tebal / 14
        NumberAnimation on tebal { running: root.tunjuk && root.visible; loops: Animation.Infinite; from: 0; to: 14; duration: 1300; easing.type: Easing.OutQuad }
    }
}
