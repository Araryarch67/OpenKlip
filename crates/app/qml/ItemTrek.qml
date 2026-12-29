import QtQuick
import openklip

// Satu klip di timeline: geser untuk memindah, tarik tepi untuk memotong.
Item {
    id: root
    property var ed
    property var lin
    property var m
    property string jenis
    property real tinggi: 44
    readonly property real pps: lin.pps
    readonly property bool dipilih: ed.sel === m.id
    readonly property color c: ({video: "#3d5a73", overlay: "#6b4d82", audio: "#3f6b55", text: "#8a5a34"})[jenis]
    property real gx: 0
    property real gl: 0
    property real gr: 0
    x: m.start * pps + gx + gl
    width: Math.max(3, m.dur * pps - gl + gr)
    height: tinggi
    z: ma.pressed ? 10 : dipilih ? 2 : 1
    Rectangle {
        anchors.fill: parent; radius: 5; clip: true
        color: root.c
        opacity: ma.drag2 ? 0.75 : 1
        Row {
            visible: root.jenis === "video" && strip.src
            y: 16; height: parent.height - 16
            property string kosong
            Repeater {
                id: strip
                readonly property string src: { root.ed.rev; return root.jenis === "video" && root.m.src ? Store.coba("editor.thumbs", {src: root.m.src}) || "" : "" }
                readonly property real lebar: 128 * (root.height - 16) / 72
                model: src ? Math.min(200, Math.ceil(root.width / lebar)) : 0
                delegate: Item {
                    required property int index
                    width: strip.lebar; height: parent.height; clip: true
                    readonly property real dt: root.m.inp + (index + 0.5) * strip.lebar / root.pps * (root.m.fx && root.m.fx.speed || 1)
                    Image { source: Theme.url(strip.src); height: parent.height; width: strip.lebar * 24; x: -strip.lebar * Math.max(0, Math.min(23, Math.floor(parent.dt / Math.max(0.01, root.m.src_dur) * 24))); asynchronous: true }
                }
            }
        }
        Item {
            visible: root.jenis === "audio"
            y: 14; width: parent.width; height: parent.height - 14; clip: true
            readonly property string w: { root.ed.rev; return root.jenis === "audio" ? Store.coba("editor.wave", {src: root.m.src}) || "" : "" }
            Image { source: Theme.url(parent.w); height: parent.height; width: root.m.src_dur * root.pps; x: -root.m.inp * root.pps; opacity: 0.55; asynchronous: true }
        }
        Rectangle { width: parent.width; height: 16; color: Qt.darker(root.c, 1.25)
            Txt { x: 6; width: parent.width - 12; anchors.verticalCenter: parent.verticalCenter; font.pixelSize: 11; elide: Text.ElideRight; wrapMode: Text.NoWrap
                text: root.jenis === "text" ? root.m.text || "Penghitung" : (root.m.fx && root.m.fx.speed && root.m.fx.speed !== 1 ? root.m.fx.speed + "× " : "") + (root.m.shape ? "Bentuk" : root.jenis === "overlay" && !root.m.video ? "Gambar" : root.m.src ? decodeURIComponent(root.m.src.replace(/%(?![0-9a-fA-F]{2})/g, "%25")).split(/[\/\\]/).pop() : "Layar hitam") } }
        Rectangle { anchors.fill: parent; radius: 5; color: "transparent"; border { width: root.dipilih ? 2 : 0; color: Theme.accent } }
    }
    Rectangle { visible: !!root.m.transition; anchors { right: parent.right; rightMargin: -9; verticalCenter: parent.verticalCenter } width: 18; height: 18; radius: 4; rotation: 45; color: Theme.accent; z: 3 }
    MouseArea {
        id: ma
        anchors.fill: parent
        preventStealing: true
        acceptedButtons: Qt.LeftButton
        property real px: 0
        property bool drag2: false
        cursorShape: root.ed.gunting ? Qt.SplitHCursor : Qt.ArrowCursor
        onPressed: e => { px = mapToItem(root.lin, e.x, 0).x; drag2 = false; root.ed.forceActiveFocus(); root.ed.sel = root.m.id }
        onPositionChanged: e => { if (root.ed.gunting) return; const d = mapToItem(root.lin, e.x, 0).x - px; if (!drag2 && Math.abs(d) < 5) return; drag2 = true; const s = root.m.start + d / root.pps; root.gx = Math.max(-root.m.start, root.lin.tempel(s, root.m.id, root.m.dur) - root.m.start) * root.pps }
        onReleased: e => {
            if (root.ed.gunting) { root.ed.aksi("editor.split", {id: root.m.id, t: root.m.start + e.x / root.pps}); return }
            const s = root.m.start + root.gx / root.pps; root.gx = 0
            if (drag2) root.ed.aksi("editor.move", {id: root.m.id, t: s}); else root.ed.lompat(root.m.start + e.x / root.pps)
            drag2 = false
        }
    }
    Repeater {
        model: root.dipilih || hv.hovered ? 2 : 0
        delegate: Rectangle {
            required property int index
            width: 7; height: root.height; radius: 3; color: Theme.accent; x: index ? root.width - width : 0; z: 4
            opacity: root.dipilih ? 1 : 0.5
            MouseArea {
                anchors { fill: parent; leftMargin: parent.index ? -5 : 0; rightMargin: parent.index ? 0 : -5 } preventStealing: true; cursorShape: Qt.SizeHorCursor
                property real px: 0
                function baru() { return parent.index ? root.m.start + root.m.dur + root.gr / root.pps : root.m.start + root.gl / root.pps }
                onPressed: e => { px = mapToItem(root.lin, e.x, 0).x; root.ed.sel = root.m.id }
                onPositionChanged: e => { const d = (mapToItem(root.lin, e.x, 0).x - px) / root.pps
                    if (parent.index) root.gr = Math.max(-root.m.dur + 0.1, root.lin.tempel(root.m.start + root.m.dur + d, root.m.id, 0) - root.m.start - root.m.dur) * root.pps
                    else root.gl = Math.min(root.m.dur - 0.1, root.lin.tempel(root.m.start + d, root.m.id, 0) - root.m.start) * root.pps }
                onReleased: { const t = baru(), kiri = !parent.index; root.gl = root.gr = 0; root.ed.aksi("editor.trim", {id: root.m.id, left: kiri, t: t}) }
            }
        }
    }
    HoverHandler { id: hv }
}
