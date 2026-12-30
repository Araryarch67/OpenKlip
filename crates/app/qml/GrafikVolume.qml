import QtQuick
import openklip

// Garis volume sepanjang klip: klik dua kali menambah titik, geser untuk mengubah, klik dua kali pada titik untuk menghapus.
Rectangle {
    id: root
    property var ed
    property var m
    property var titik: []
    readonly property real dur: m ? Math.max(0.1, m.dur) : 1
    readonly property real s: 10
    implicitHeight: 110; radius: Theme.r; color: Theme.bg; border.color: Theme.line; clip: true
    Accessible.name: "Grafik volume"
    function px(t) { return s + t / dur * (width - 2 * s) }
    // -40 dB sampai +12 dB.
    function py(v) { return s + (12 - Math.max(-40, Math.min(12, v))) / 52 * (height - 2 * s) }
    function waktu(x) { return Math.max(0, Math.min(dur, (x - s) / (width - 2 * s) * dur)) }
    function nilai(y) { return Math.round(Math.max(-40, Math.min(12, 12 - (y - s) / (height - 2 * s) * 52))) }
    function di(t) {
        const l = titik; if (!l.length) return 0
        if (t <= l[0][0]) return l[0][1]
        for (let i = 1; i < l.length; i++) if (t < l[i][0]) return l[i - 1][1] + (l[i][1] - l[i - 1][1]) * (t - l[i - 1][0]) / Math.max(1e-6, l[i][0] - l[i - 1][0])
        return l[l.length - 1][1]
    }
    TapHandler {
        onTapped: e => root.ed.lompat(root.m.start + root.waktu(e.position.x))
        onDoubleTapped: e => root.ed.aksi("editor.volume_key", {id: root.m.id, t: root.m.start + root.waktu(e.position.x), action: "add", db: root.nilai(e.position.y)})
    }
    Canvas {
        anchors.fill: parent
        property var isi: [root.titik, root.width, root.dur]
        onIsiChanged: requestPaint()
        onPaint: {
            const g = getContext("2d"); g.reset()
            g.strokeStyle = Theme.line; g.lineWidth = 1; g.beginPath(); g.moveTo(root.s, root.py(0)); g.lineTo(root.width - root.s, root.py(0)); g.stroke()
            g.strokeStyle = Theme.accent; g.lineWidth = 2; g.beginPath(); g.moveTo(root.px(0), root.py(root.di(0)))
            for (const p of root.titik) if (p[0] > 0 && p[0] < root.dur) g.lineTo(root.px(p[0]), root.py(p[1]))
            g.lineTo(root.px(root.dur), root.py(root.di(root.dur))); g.stroke()
        }
    }
    Rectangle { visible: !!root.m; x: root.px(root.m ? Math.max(0, Math.min(root.dur, root.ed.t - root.m.start)) : 0); width: 1; height: parent.height; color: Theme.text; opacity: 0.6 }
    Repeater {
        model: root.titik.length
        delegate: Rectangle {
            id: tk
            required property int index
            readonly property var k: root.titik[index] || [0, 0]
            property real dx: 0
            property real dy: 0
            visible: k[0] >= -0.01 && k[0] <= root.dur + 0.01
            width: 12; height: 12; rotation: 45; color: Theme.bg; border { width: 2; color: Theme.accent }
            x: root.px(k[0]) - 6 + dx; y: root.py(k[1]) - 6 + dy
            MouseArea {
                anchors { fill: parent; margins: -6 } preventStealing: true; cursorShape: Qt.SizeAllCursor
                property point a
                onPressed: e => a = mapToItem(root, e.x, e.y)
                onPositionChanged: e => { const p = mapToItem(root, e.x, e.y); tk.dx = p.x - a.x; tk.dy = p.y - a.y }
                onDoubleClicked: root.ed.aksi("editor.volume_key", {id: root.m.id, t: root.m.start + tk.k[0], action: "delete"})
                onReleased: {
                    const x = tk.x + 6, y = tk.y + 6, geser = Math.abs(tk.dx) + Math.abs(tk.dy) > 3; tk.dx = tk.dy = 0
                    if (!geser) return
                    const l = root.titik.slice(); l[tk.index] = [root.waktu(x), root.nilai(y)]
                    root.ed.aksi("editor.set", {id: root.m.id, props: {fx: {curve: l}}})
                }
            }
        }
    }
}
