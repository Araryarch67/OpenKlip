import QtQuick
import openklip

// Kurva speed ramp: mendatar = waktu klip, tegak = kecepatan (skala log 0,1x sampai 10x).
Rectangle {
    id: root
    property var titik: []
    // Letak playhead di klip, 0-1.
    property real jarum: -1
    signal jadi(var l)
    implicitHeight: 120; radius: Theme.r; color: Theme.bg; border.color: Theme.line
    property var l: titik
    onTitikChanged: l = titik
    readonly property real m: 10
    function py(v) { return m + (1 - (Math.log10(v) + 1) / 2) * (height - 2 * m) }
    function px(u) { return m + u * (width - 2 * m) }
    function kec(h) { const v = Math.pow(10, (1 - (h - m) / (height - 2 * m)) * 2 - 1); return Math.max(0.1, Math.min(10, Math.abs(v - 1) < 0.06 ? 1 : v)) }
    Accessible.name: "Kurva speed"
    TapHandler { onDoubleTapped: e => { const u = (e.position.x - root.m) / (root.width - 2 * root.m); if (u <= 0.01 || u >= 0.99 || root.l.length > 15) return; root.jadi(root.l.concat([[u, root.kec(e.position.y)]]).sort((a, b) => a[0] - b[0])) } }
    Rectangle { x: root.m; width: root.width - 2 * root.m; height: 1; y: root.py(1); color: Theme.line }
    Canvas {
        id: c
        anchors.fill: parent
        property var l: root.l
        onLChanged: requestPaint(); onWidthChanged: requestPaint()
        onPaint: {
            const g = getContext("2d"); g.reset(); if (l.length < 2) return
            g.strokeStyle = Theme.accent; g.lineWidth = 2; g.beginPath()
            for (let i = 0; i <= 80; i++) { const u = i / 80; let k = 0; while (k < l.length - 2 && u > l[k + 1][0]) k++; const a = l[k], b = l[k + 1], v = a[1] + (b[1] - a[1]) * (u - a[0]) / Math.max(1e-6, b[0] - a[0]); g[i ? "lineTo" : "moveTo"](root.px(u), root.py(Math.max(0.1, Math.min(10, v)))) }
            g.stroke()
        }
    }
    Rectangle { visible: root.jarum >= 0 && root.jarum <= 1; x: root.px(root.jarum); y: 4; width: 1; height: parent.height - 8; color: Theme.text; opacity: 0.6 }
    Repeater {
        model: root.l.length
        delegate: Rectangle {
            id: tk
            required property int index
            readonly property var p: root.l[index] || [0, 1]
            width: 14; height: 14; radius: 7; color: ma.containsMouse || ma.pressed ? Theme.accent : Theme.bg; border { width: 2; color: Theme.accent }
            x: root.px(p[0]) - 7; y: root.py(p[1]) - 7
            MouseArea {
                id: ma
                anchors { fill: parent; margins: -6 } preventStealing: true; hoverEnabled: true; cursorShape: Qt.SizeAllCursor
                property bool ubah: false
                onPressed: ubah = false
                onPositionChanged: e => {
                    if (!pressed) return
                    ubah = true
                    const q = mapToItem(root, e.x, e.y), l = root.l.slice(), n = l.length, i = tk.index
                    const u = i === 0 ? 0 : i === n - 1 ? 1 : Math.max(l[i - 1][0] + 0.01, Math.min(l[i + 1][0] - 0.01, (q.x - root.m) / (root.width - 2 * root.m)))
                    l[i] = [u, root.kec(q.y)]; root.l = l
                }
                onReleased: if (ubah) root.jadi(root.l)
                // Titik ujung selalu ada.
                onDoubleClicked: if (tk.index > 0 && tk.index < root.l.length - 1) { ubah = false; root.jadi(root.l.filter((_, i) => i !== tk.index)) }
            }
            Text { visible: ma.pressed; text: tk.p[1].toFixed(2).replace(".", ",") + "x"; color: Theme.text; font.pixelSize: 11; y: tk.y < 30 ? 16 : -16; anchors.horizontalCenter: parent.horizontalCenter }
        }
    }
}
