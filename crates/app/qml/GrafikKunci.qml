import QtQuick
import openklip

// Grafik keyframe satu besaran di sepanjang klip. Titik bisa digeser: mendatar mengubah waktu, tegak mengubah nilai.
Rectangle {
    id: root
    property var ed
    property var m
    property string sifat: "x"
    readonly property var kunci: m && m.keys || []
    readonly property real dur: m ? Math.max(0.1, m.dur) : 1
    readonly property var batas: {
        let a = Infinity, b = -Infinity
        for (let i = 0; i <= 60 && kunci.length; i++) { const v = ed.posePada(kunci, dur * i / 60)[sifat]; a = Math.min(a, v); b = Math.max(b, v) }
        if (!isFinite(a)) return [0, 1]
        const lega = Math.max((b - a) * 0.15, sifat === "o" ? 5 : sifat === "r" ? 5 : 0.05); return [a - lega, b + lega]
    }
    implicitHeight: 130; radius: Theme.r; color: Theme.bg; border.color: Theme.line; clip: true
    readonly property real s: 10
    function px(t) { return s + t / dur * (width - 2 * s) }
    function py(v) { return height - s - (v - batas[0]) / (batas[1] - batas[0]) * (height - 2 * s) }
    Accessible.name: "Grafik keyframe"
    TapHandler { onTapped: e => root.ed.lompat(root.m.start + Math.max(0, Math.min(root.dur, (e.position.x - root.s) / (root.width - 2 * root.s) * root.dur))) }
    Canvas {
        anchors.fill: parent
        property var isi: [root.kunci, root.batas, root.sifat, root.width, root.dur]
        onIsiChanged: requestPaint()
        onPaint: {
            const g = getContext("2d"); g.reset(); if (!root.kunci.length) return
            g.strokeStyle = Theme.accent; g.lineWidth = 2; g.beginPath()
            for (let i = 0; i <= 160; i++) { const t = root.dur * i / 160; g[i ? "lineTo" : "moveTo"](root.px(t), root.py(root.ed.posePada(root.kunci, t)[root.sifat])) }
            g.stroke()
        }
    }
    Rectangle { visible: !!root.m; x: root.px(root.m ? Math.max(0, Math.min(root.dur, root.ed.t - root.m.start)) : 0); width: 1; height: parent.height; color: Theme.text; opacity: 0.6 }
    Repeater {
        model: root.kunci.length
        delegate: Rectangle {
            id: tk
            required property int index
            readonly property var k: root.kunci[index] || ({t: 0, x: 0, y: 0, s: 1, r: 0, o: 100})
            property real dx: 0
            property real dy: 0
            width: 12; height: 12; rotation: 45; color: Math.abs(root.ed.t - root.m.start - k.t) < 0.02 ? Theme.accent : Theme.bg; border { width: 2; color: Theme.accent }
            x: root.px(k.t) - 6 + dx; y: root.py(k[root.sifat]) - 6 + dy
            MouseArea {
                anchors { fill: parent; margins: -6 } preventStealing: true; cursorShape: Qt.SizeAllCursor
                property point a
                onPressed: e => a = mapToItem(root, e.x, e.y)
                onPositionChanged: e => { const p = mapToItem(root, e.x, e.y); tk.dx = Math.abs(p.x - a.x) > 4 ? p.x - a.x : 0; tk.dy = Math.abs(p.y - a.y) > 4 ? p.y - a.y : 0 }
                onReleased: {
                    const dx = tk.dx, dy = tk.dy, k = tk.k; tk.dx = tk.dy = 0
                    root.ed.lompat(root.m.start + k.t)
                    if (dy) { const o = {}, v = k[root.sifat] - dy / (root.height - 2 * root.s) * (root.batas[1] - root.batas[0]); o[root.sifat] = root.sifat === "o" ? Math.max(0, Math.min(100, v)) : v; root.ed.setPose(root.m, o) }
                    if (dx) { const ke = Math.max(0, Math.min(root.dur, k.t + dx / (root.width - 2 * root.s) * root.dur)); if (root.ed.aksi("editor.key", {id: root.m.id, t: root.m.start + k.t, action: "move", to: root.m.start + ke})) root.ed.lompat(root.m.start + ke) }
                }
            }
        }
    }
}
