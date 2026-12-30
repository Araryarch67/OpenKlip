import QtQuick
import openklip

// Permukaan menu M3: sudut besar, lebih terang dari halaman, bayangan lembut.
Rectangle {
    color: Theme.menu
    radius: 18
    Repeater { model: 4; Rectangle { required property int index; z: -1; anchors { fill: parent; margins: -2 - index * 2; topMargin: -index; bottomMargin: -4 - index * 3 } radius: 20 + index * 2; color: "#000000"; opacity: 0.09 } }
}
