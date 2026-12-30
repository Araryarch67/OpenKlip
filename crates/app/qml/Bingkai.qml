import QtQuick
import openklip

// Bingkai pilihan dengan pegangan ukuran dan putar.
Item {
    id: root
    property var ed
    property var m
    property real k: 1
    property bool ubahUkuran: true
    signal ukuran(real f)
    signal putar(real a)
    readonly property real s: 1 / k
    anchors.fill: parent
    visible: ed.sel === m.id && !ed.terkunci(m.id)
    z: 5
    Rectangle { anchors.fill: parent; color: "transparent"; border { color: Theme.accent; width: 2 * root.s } }
    Repeater {
        model: root.ubahUkuran ? 4 : 0
        delegate: Rectangle {
            required property int index
            width: 14 * root.s; height: width; radius: 3 * root.s; color: Theme.accent; border { color: "white"; width: 1.5 * root.s }
            x: (index % 2 ? root.width : 0) - width / 2; y: (index > 1 ? root.height : 0) - height / 2
            MouseArea {
                anchors { fill: parent; margins: -8 * root.s } preventStealing: true; cursorShape: Qt.SizeFDiagCursor
                property real r0: 1; property real f: 1
                function jarak(e) { const p = mapToItem(root.ed, e.x, e.y), c = root.mapToItem(root.ed, root.width / 2, root.height / 2); return Math.max(4, Math.hypot(p.x - c.x, p.y - c.y)) }
                onPressed: e => { r0 = jarak(e); f = 1 }
                onPositionChanged: e => { f = jarak(e) / r0; bayang.f = f }
                onReleased: { bayang.f = 1; if (Math.abs(f - 1) > 0.01) root.ukuran(f) }
            }
        }
    }
    Rectangle { id: bayang; property real f: 1; visible: f !== 1; anchors.centerIn: parent; width: root.width * f; height: root.height * f; color: "transparent"; border { color: Theme.accent; width: 1.5 * root.s } }
    Rectangle {
        width: 16 * root.s; height: width; radius: width / 2; color: "white"; border { color: Theme.accent; width: 2 * root.s }
        x: root.width / 2 - width / 2; y: -34 * root.s
        MouseArea {
            anchors { fill: parent; margins: -8 * root.s } preventStealing: true; cursorShape: Qt.PointingHandCursor
            property real a: 0
            onPositionChanged: e => { const p = mapToItem(root.ed, e.x, e.y), c = root.mapToItem(root.ed, root.width / 2, root.height / 2); a = (Math.atan2(p.y - c.y, p.x - c.x) * 180 / Math.PI + 450) % 360; for (const s of [0, 90, 180, 270, 360]) if (Math.abs(a - s) < 4) a = s % 360; sudut.a = a }
            onReleased: { if (sudut.a >= 0) root.putar(a); sudut.a = -1 }
        }
    }
    Text { id: sudut; property real a: -1; visible: a >= 0; text: Math.round(a) + "°"; color: "white"; font.pixelSize: 16 * root.s; x: root.width / 2 + 20 * root.s; y: -36 * root.s }
}
