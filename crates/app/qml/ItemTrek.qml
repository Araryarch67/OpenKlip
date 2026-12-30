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
    readonly property bool dipilih: ed.pilih.includes(m.id)
    readonly property bool serumpun: !dipilih && !!m.group && ed.grupPilih.includes(m.group)
    readonly property bool terkunci: ed.trek[jenis].lock
    // Geseran isi saat alat Slip, dalam detik sumber.
    property real gs: 0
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
                    readonly property real dt: root.m.inp + root.gs + (index + 0.5) * strip.lebar / root.pps * (root.m.fx && root.m.fx.speed || 1)
                    Image { source: Theme.url(strip.src); height: parent.height; width: strip.lebar * 24; x: -strip.lebar * Math.max(0, Math.min(23, Math.floor(parent.dt / Math.max(0.01, root.m.src_dur) * 24))); asynchronous: true }
                }
            }
        }
        Item {
            visible: root.jenis === "audio"
            y: 14; width: parent.width; height: parent.height - 14; clip: true
            readonly property string w: { root.ed.rev; return root.jenis === "audio" ? Store.coba("editor.wave", {src: root.m.src}) || "" : "" }
            Image { source: Theme.url(parent.w); height: parent.height; width: root.m.src_dur * root.pps; x: -(root.m.inp + root.gs) * root.pps; opacity: 0.55; asynchronous: true }
        }
        Rectangle { width: parent.width; height: 16; color: Qt.darker(root.c, 1.25)
            Txt { x: 6; width: parent.width - 12; anchors.verticalCenter: parent.verticalCenter; font.pixelSize: 11; elide: Text.ElideRight; wrapMode: Text.NoWrap
                text: root.jenis === "text" ? (root.m.text || "").replace(/\n/g, " ") || "Penghitung" : (root.m.fx && root.m.fx.speed && root.m.fx.speed !== 1 ? root.m.fx.speed + "× " : "") + (root.m.adjust ? "Adjustment" : root.m.shape ? "Bentuk" : root.jenis === "overlay" && !root.m.video ? "Gambar" : root.m.src ? Theme.berkas(decodeURIComponent(root.m.src.replace(/%(?![0-9a-fA-F]{2})/g, "%25"))) : "Layar hitam") } }
        Rectangle { anchors.fill: parent; radius: 5; color: "transparent"; border { width: root.dipilih ? 2 : root.serumpun ? 1 : 0; color: Theme.accent } }
        Ikon { visible: !!root.m.group || root.terkunci; name: root.terkunci ? "kunci" : "tautan"; size: 11; color: "white"; anchors { right: parent.right; rightMargin: 5; top: parent.top; topMargin: 2 } }
    }
    Rectangle { visible: !!root.m.transition; anchors { right: parent.right; rightMargin: -9; verticalCenter: parent.verticalCenter } width: 18; height: 18; radius: 4; rotation: 45; color: Theme.accent; z: 3 }
    MouseArea {
        id: ma
        anchors.fill: parent
        preventStealing: true
        acceptedButtons: Qt.LeftButton
        property real px: 0
        property bool drag2: false
        property bool sudah: false
        property string sisi
        cursorShape: root.terkunci ? Qt.ForbiddenCursor : root.ed.gunting ? Qt.SplitHCursor : root.ed.alat === "roll" ? Qt.SplitHCursor : root.ed.alat === "pilih" ? Qt.ArrowCursor : Qt.SizeHorCursor
        onPressed: e => { px = mapToItem(root.lin, e.x, 0).x; drag2 = false; root.ed.forceActiveFocus(); sudah = root.dipilih; sisi = e.x < root.width / 2 ? "kiri" : "kanan"
            if (e.modifiers & (Qt.ControlModifier | Qt.ShiftModifier)) { root.ed.alihPilih(root.m.id); px = NaN; return }
            root.ed.pilih = [root.m.id].concat(sudah ? root.ed.pilih.filter(i => i !== root.m.id) : []); root.ed.sel = root.m.id }
        onPositionChanged: e => { if (root.ed.gunting || root.terkunci || isNaN(px)) return; const d = mapToItem(root.lin, e.x, 0).x - px; if (!drag2 && Math.abs(d) < 5) return; drag2 = true
            if (root.ed.alat === "slip") { root.gs = Math.max(-root.m.inp, -d / root.pps * (root.m.fx && root.m.fx.speed || 1)); return }
            if (root.ed.alat === "roll" && root.jenis === "video") { if (sisi === "kanan") root.gr = d; else root.gl = d; return }
            const s = root.m.start + d / root.pps; root.gx = Math.max(-root.m.start, root.lin.tempel(s, root.m.id, root.m.dur) - root.m.start) * root.pps }
        onReleased: e => {
            if (root.ed.gunting) { root.ed.aksi("editor.split", {id: root.m.id, t: root.m.start + e.x / root.pps}); return }
            if (isNaN(px)) return
            const jauh = (mapToItem(root.lin, e.x, 0).x - px) / root.pps, alat = root.ed.alat, geser = root.gx / root.pps
            root.gs = root.gl = root.gr = 0
            if (drag2 && alat !== "pilih") {
                drag2 = false; root.gx = 0
                if (alat === "slip") root.ed.aksi("editor.slip", {id: root.m.id, d: -jauh})
                else if (alat === "slide") root.ed.aksi("editor.slide", {id: root.m.id, d: geser})
                else if (alat === "roll") { const l = root.ed.doc.video, i = l.findIndex(x => x.id === root.m.id), v = sisi === "kanan" ? root.m : l[i - 1]; if (v) root.ed.aksi("editor.roll", {id: v.id, d: jauh}) }
                return
            }
            if (!drag2 && sudah && root.ed.pilih.length > 1) root.ed.pilih = [root.m.id]
            const s = root.m.start + root.gx / root.pps; root.gx = 0
            if (drag2) root.ed.aksi("editor.move", {id: root.m.id, t: s, ids: root.ed.pilih}); else root.ed.lompat(root.m.start + e.x / root.pps)
            drag2 = false
        }
    }
    Repeater {
        model: (root.dipilih || hv.hovered) && !root.terkunci && root.ed.alat === "pilih" ? 2 : 0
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
    Repeater {
        model: root.m.keys ? root.m.keys.length : 0
        delegate: Rectangle {
            required property int index
            readonly property var titik: root.m.keys[index] || ({t: -9})
            visible: titik.t >= -0.01 && titik.t <= root.m.dur + 0.01
            x: titik.t * root.pps - 5 - root.gl; y: root.height - 13; z: 5; width: 10; height: 10; rotation: 45; radius: 2
            color: Math.abs(root.ed.t - root.m.start - titik.t) < 0.02 ? Theme.accent : "white"; border { color: "#80000000"; width: 1 }
            MouseArea { anchors { fill: parent; margins: -3 } cursorShape: Qt.PointingHandCursor; onClicked: { root.ed.sel = root.m.id; root.ed.lompat(root.m.start + parent.titik.t) } }
        }
    }
    HoverHandler { id: hv }
}
