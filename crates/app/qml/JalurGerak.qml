import QtQuick
import openklip

// Jalur gerak item terpilih di atas canvas; tarik titik tengah tiap ruas untuk melengkungkannya.
Item {
    id: root
    property var ed
    property real k: 1
    readonly property var m: ed.item && (ed.item.jenis === "video" || ed.item.jenis === "overlay") ? ed.item.m : null
    readonly property var kunci: m && m.keys || []
    readonly property bool gerak: kunci.length > 1 && kunci.some((a, i) => i && (Math.abs(a.x - kunci[i - 1].x) > 0.002 || Math.abs(a.y - kunci[i - 1].y) > 0.002)) || kunci.some(a => a.bend)
    visible: gerak && !ed.main && !ed.terkunci(m.id)
    Canvas {
        anchors.fill: parent
        property var isi: [root.kunci, root.visible, root.width, root.height]
        onIsiChanged: requestPaint()
        onPaint: {
            const g = getContext("2d"); g.reset(); if (!root.gerak) return
            g.strokeStyle = "#36c5f0"; g.lineWidth = 3 / root.k; g.setLineDash([3, 2]); g.beginPath()
            const l = root.kunci
            for (let i = 0; i + 1 < l.length; i++) for (let j = 0; j <= 24; j++) { const p = j / 24, q = 4 * p * (1 - p), b = l[i].bend || [0, 0]; g[i || j ? "lineTo" : "moveTo"]((l[i].x + (l[i + 1].x - l[i].x) * p + q * b[0]) * width, (l[i].y + (l[i + 1].y - l[i].y) * p + q * b[1]) * height) }
            g.stroke()
        }
    }
    Repeater {
        model: root.visible ? root.kunci.length : 0
        delegate: Rectangle { required property int index; readonly property var a: root.kunci[index] || ({x: 0, y: 0}); width: 12 / root.k; height: width; rotation: 45; color: "#36c5f0"; x: a.x * root.width - width / 2; y: a.y * root.height - height / 2 }
    }
    Repeater {
        model: root.visible ? root.kunci.length - 1 : 0
        delegate: Rectangle {
            id: tg
            required property int index
            readonly property var a: root.kunci[index] || ({t: 0, x: 0, y: 0})
            readonly property var b: root.kunci[index + 1] || a
            readonly property var l: a.bend || [0, 0]
            property real dx: 0
            property real dy: 0
            width: 18 / root.k; height: width; radius: width / 2; color: "white"; border { color: "#36c5f0"; width: 3 / root.k }
            x: ((a.x + b.x) / 2 + l[0]) * root.width - width / 2 + dx; y: ((a.y + b.y) / 2 + l[1]) * root.height - height / 2 + dy
            MouseArea {
                anchors { fill: parent; margins: -8 / root.k } preventStealing: true; cursorShape: Qt.SizeAllCursor
                property point p0
                onPressed: e => p0 = mapToItem(root, e.x, e.y)
                onPositionChanged: e => { const p = mapToItem(root, e.x, e.y); tg.dx = p.x - p0.x; tg.dy = p.y - p0.y }
                onReleased: { const b = [tg.l[0] + tg.dx / root.width, tg.l[1] + tg.dy / root.height]; tg.dx = tg.dy = 0; root.ed.aksi("editor.key", {id: root.m.id, t: root.m.start + tg.a.t, action: "bend", bend: b}) }
                onDoubleClicked: { tg.dx = tg.dy = 0; root.ed.aksi("editor.key", {id: root.m.id, t: root.m.start + tg.a.t, action: "bend", bend: [0, 0]}) }
            }
        }
    }
}
