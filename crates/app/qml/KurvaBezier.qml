import QtQuick
import openklip

// Kurva easing satu ruas dengan dua pegangan.
Rectangle {
    id: root
    property var ed
    property string ease
    signal jadi(string e)
    implicitHeight: 150; radius: Theme.r; color: Theme.bg; border.color: Theme.line
    function baca(e) { return e.startsWith("b:") ? e.slice(2).split(",").map(Number) : e === "halus" ? [0.333, 0, 0.667, 1] : [0.333, 0.333, 0.667, 0.667] }
    property var b: baca(ease)
    onEaseChanged: b = baca(ease)
    // Ruang di atas dan bawah untuk kurva yang melewati sasaran.
    readonly property real sisi: 26
    readonly property real mx: 14
    function px(u) { return mx + u * (width - 2 * mx) }
    function py(v) { return height - sisi - v * (height - 2 * sisi) }
    Accessible.name: "Kurva easing"
    Canvas {
        anchors.fill: parent
        property var b: root.b
        onBChanged: requestPaint(); onWidthChanged: requestPaint()
        onPaint: {
            const g = getContext("2d"), X = root.px, Y = root.py; g.reset()
            g.strokeStyle = Theme.line; g.lineWidth = 1; g.strokeRect(X(0), Y(1), X(1) - X(0), Y(0) - Y(1))
            g.strokeStyle = Theme.dim; g.beginPath(); g.moveTo(X(0), Y(0)); g.lineTo(X(b[0]), Y(b[1])); g.moveTo(X(1), Y(1)); g.lineTo(X(b[2]), Y(b[3])); g.stroke()
            g.strokeStyle = Theme.accent; g.lineWidth = 2; g.beginPath(); g.moveTo(X(0), Y(0)); g.bezierCurveTo(X(b[0]), Y(b[1]), X(b[2]), Y(b[3]), X(1), Y(1)); g.stroke()
        }
    }
    Repeater {
        model: 2
        delegate: Rectangle {
            id: pg
            required property int index
            width: 14; height: 14; radius: 7; color: Theme.accent; border { width: 2; color: Theme.bg }
            x: root.px(root.b[index * 2]) - 7; y: root.py(root.b[index * 2 + 1]) - 7
            MouseArea {
                anchors { fill: parent; margins: -7 } preventStealing: true; cursorShape: Qt.SizeAllCursor
                onPositionChanged: e => { const q = mapToItem(root, e.x, e.y), b = root.b.slice(); b[pg.index * 2] = Math.max(0, Math.min(1, (q.x - root.mx) / (root.width - 2 * root.mx))); b[pg.index * 2 + 1] = Math.max(-0.6, Math.min(1.6, (root.height - root.sisi - q.y) / (root.height - 2 * root.sisi))); root.b = b }
                onReleased: root.jadi("b:" + root.b.map(x => Math.round(x * 1000) / 1000).join(","))
            }
        }
    }
}
