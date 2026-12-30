import QtQuick
import openklip

// Kurva warna: mendatar = terang asal, tegak = terang hasil. Klik dua kali menambah atau membuang titik.
Rectangle {
    id: root
    property var titik: []
    property color garis: Theme.text
    signal jadi(var l)
    implicitHeight: width * 0.72; radius: Theme.r; color: Theme.bg; border.color: Theme.line
    readonly property var dasar: titik && titik.length > 1 ? titik : [[0, 0], [1, 1]]
    property var l: dasar
    onDasarChanged: l = dasar
    readonly property real m: 10
    function px(u) { return m + u * (width - 2 * m) }
    function py(v) { return m + (1 - v) * (height - 2 * m) }
    // Hitungannya sama dengan grade::curve di mesin render.
    function nilai(p, x) {
        const n = p.length
        if (x <= p[0][0]) return p[0][1]
        if (x >= p[n - 1][0]) return p[n - 1][1]
        const s = i => (p[i + 1][1] - p[i][1]) / Math.max(1e-6, p[i + 1][0] - p[i][0])
        let i = 0; while (x >= p[i + 1][0]) i++
        const g = k => { if (k === 0) return s(0); if (k === n - 1) return s(n - 2); const a = s(k - 1), b = s(k); return a * b <= 0 ? 0 : 2 * a * b / (a + b) }
        const h = p[i + 1][0] - p[i][0], t = (x - p[i][0]) / Math.max(1e-6, h), t2 = t * t, t3 = t2 * t
        return (2 * t3 - 3 * t2 + 1) * p[i][1] + (t3 - 2 * t2 + t) * h * g(i) + (3 * t2 - 2 * t3) * p[i + 1][1] + (t3 - t2) * h * g(i + 1)
    }
    Accessible.name: "Kurva warna"
    TapHandler { onDoubleTapped: e => { const u = (e.position.x - root.m) / (root.width - 2 * root.m), v = 1 - (e.position.y - root.m) / (root.height - 2 * root.m); if (u <= 0.01 || u >= 0.99 || root.l.length > 15) return; root.jadi(root.l.concat([[u, Math.max(0, Math.min(1, v))]]).sort((a, b) => a[0] - b[0])) } }
    Canvas {
        anchors.fill: parent
        property var l: root.l
        property color g2: root.garis
        onLChanged: requestPaint(); onG2Changed: requestPaint(); onWidthChanged: requestPaint(); onHeightChanged: requestPaint()
        onPaint: {
            const g = getContext("2d"); g.reset()
            g.strokeStyle = Theme.line; g.lineWidth = 1
            for (let i = 0; i <= 4; i++) { g.beginPath(); g.moveTo(root.px(i / 4), root.py(0)); g.lineTo(root.px(i / 4), root.py(1)); g.moveTo(root.px(0), root.py(i / 4)); g.lineTo(root.px(1), root.py(i / 4)); g.stroke() }
            g.beginPath(); g.moveTo(root.px(0), root.py(0)); g.lineTo(root.px(1), root.py(1)); g.stroke()
            g.strokeStyle = g2; g.lineWidth = 2; g.beginPath()
            for (let i = 0; i <= 80; i++) g[i ? "lineTo" : "moveTo"](root.px(i / 80), root.py(root.nilai(l, i / 80)))
            g.stroke()
        }
    }
    Repeater {
        model: root.l.length
        delegate: Rectangle {
            id: tk
            required property int index
            readonly property var p: root.l[index] || [0, 0]
            width: 12; height: 12; radius: 6; color: ma.containsMouse || ma.pressed ? root.garis : Theme.bg; border { width: 2; color: root.garis }
            x: root.px(p[0]) - 6; y: root.py(p[1]) - 6
            MouseArea {
                id: ma
                anchors { fill: parent; margins: -7 } preventStealing: true; hoverEnabled: true; cursorShape: Qt.SizeAllCursor
                property bool ubah: false
                onPressed: ubah = false
                onPositionChanged: e => {
                    if (!pressed) return
                    ubah = true
                    const q = mapToItem(root, e.x, e.y), l = root.l.slice(), n = l.length, i = tk.index
                    const u = i === 0 ? 0 : i === n - 1 ? 1 : Math.max(l[i - 1][0] + 0.02, Math.min(l[i + 1][0] - 0.02, (q.x - root.m) / (root.width - 2 * root.m)))
                    l[i] = [u, Math.max(0, Math.min(1, 1 - (q.y - root.m) / (root.height - 2 * root.m)))]; root.l = l
                }
                onReleased: if (ubah) root.jadi(root.l)
                onDoubleClicked: if (tk.index > 0 && tk.index < root.l.length - 1) { ubah = false; root.jadi(root.l.filter((_, i) => i !== tk.index)) }
            }
        }
    }
}
