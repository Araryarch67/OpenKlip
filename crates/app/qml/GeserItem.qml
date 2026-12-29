import QtQuick
import openklip

// Pilih dan geser item di kanvas, menempel ke garis tengah.
MouseArea {
    id: root
    property var ed
    property var m
    property real k: 1
    property bool aktif: true
    property real dx: 0
    property real dy: 0
    property point awal
    signal selesai(real dx, real dy)
    anchors.fill: parent
    cursorShape: aktif ? Qt.SizeAllCursor : Qt.ArrowCursor
    preventStealing: true
    function titik(e) { return mapToItem(ed, e.x, e.y) }
    onPressed: e => { ed.forceActiveFocus(); ed.sel = m.id; awal = titik(e) }
    onPositionChanged: e => {
        if (!aktif) return
        const p = titik(e); let x = (p.x - awal.x) / k, y = (p.y - awal.y) / k
        const px = (m.x !== undefined ? m.x : (m.style && m.style.x !== undefined ? m.style.x : 0.5)) * ed.doc.w, py = m.y * ed.doc.h
        ed.garisX = Math.abs(px + x - ed.doc.w / 2) < 14; if (ed.garisX) x = ed.doc.w / 2 - px
        ed.garisY = Math.abs(py + y - ed.doc.h / 2) < 14; if (ed.garisY) y = ed.doc.h / 2 - py
        dx = x; dy = y
    }
    onReleased: { ed.garisX = ed.garisY = false; const a = dx, b = dy; dx = dy = 0; if (Math.abs(a) + Math.abs(b) > 3) selesai(a, b) }
}
