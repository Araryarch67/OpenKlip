import QtQuick
import openklip

// Kotak centang M3; ditekan lewat baris yang memuatnya.
Rectangle {
    property bool on: false
    implicitWidth: 20; implicitHeight: 20; radius: 5
    color: on ? Theme.accent : "transparent"
    border { width: on ? 0 : 2; color: Theme.dim }
    Behavior on color { ColorAnimation { duration: Theme.cepat } }
    Ikon { visible: parent.on; anchors.centerIn: parent; name: "cek"; size: 15; color: Theme.diAccent }
}
