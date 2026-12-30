import QtQuick
import QtQuick.Controls.Basic
import openklip

Item {
    id: root
    property var ed
    property real pps: 60
    readonly property var doc: ed.doc
    readonly property int kepala: 148
    readonly property real total: Math.max(ed.durasi + 5, geser.width / pps)
    clip: true
    function pas() { if (ed.durasi > 0) pps = Math.max(4, Math.min(400, (geser.width - 40) / ed.durasi)); geser.contentX = 0 }
    function perbesar(f, x) { const t = (geser.contentX + x) / pps; pps = Math.max(2, Math.min(600, pps * f)); geser.contentX = Math.max(0, t * pps - x) }
    // Tempelkan ke tepi klip lain, penanda, dan jarum.
    function tempel(t, id, dur) {
        if (!ed.magnet) return t
        const c = [0, ed.t].concat(doc.markers)
        for (const l of [doc.video, doc.overlay, doc.audio, doc.text]) for (const x of l) if (x.id !== id) c.push(x.start, x.start + x.dur)
        let b = t, j = 8 / pps
        for (const x of c) { if (Math.abs(x - t) < j) { j = Math.abs(x - t); b = x } if (dur && Math.abs(x - t - dur) < j) { j = Math.abs(x - t - dur); b = x - dur } }
        return b
    }
    // Item yang bertumpuk waktunya dipisah ke baris berbeda.
    function susun(l) {
        const akhir = [], out = []
        for (const m of l.slice().sort((a, b) => a.start - b.start)) { let i = akhir.findIndex(e => e <= m.start + 0.001); if (i < 0) { i = akhir.length; akhir.push(0) } akhir[i] = m.start + m.dur; out.push({m: m, b: i}) }
        return {isi: out, n: Math.max(1, akhir.length)}
    }
    readonly property var trek: [
        {j: "text", n: "Teks", h: 26, l: susun(doc.text)}, {j: "overlay", n: "Overlay", h: 34, l: susun(doc.overlay)},
        {j: "video", n: "Video", h: 62, l: {isi: doc.video.map(m => ({m: m, b: 0})), n: 1}}, {j: "audio", n: "Audio", h: 44, l: susun(doc.audio)}]
    Connections { target: root.ed; function onTChanged() { if (root.ed.main) { const x = root.ed.t * root.pps - geser.contentX; if (x > geser.width - 60 || x < 0) geser.contentX = Math.max(0, root.ed.t * root.pps - 80) } } }

    Flickable {
        id: tegak
        anchors { fill: parent; topMargin: 26 }
        contentHeight: jalur.height + 20
        boundsBehavior: Flickable.StopAtBounds
        interactive: false
        ScrollBar.vertical: ScrollBar {}
        Column {
            y: 4; spacing: 4; width: root.kepala
            Repeater { model: root.trek; delegate: Rectangle { id: kt; required property var modelData; readonly property var s: root.ed.trek[modelData.j]; width: root.kepala - 6; x: 4; height: modelData.l.n * (modelData.h + 3) ; radius: 5; color: Theme.panel
                Txt { x: 10; anchors.verticalCenter: parent.verticalCenter; text: modelData.n; dim: true; font.pixelSize: 12 }
                Row { anchors { right: parent.right; rightMargin: 2; verticalCenter: parent.verticalCenter }
                    Repeater {
                        model: [["lock", kt.s.lock ? "kunci" : "buka", "Lock track", "Unlock track"], ["hide", "mata", "Hide track", "Tampilkan track"], ["mute", kt.s.mute ? "senyap" : "speaker", "Mute track", "Unmute track"], ["solo", "", "Solo track ini", "Matikan solo"]].filter(x => kt.modelData.j === "text" ? "lock hide".includes(x[0]) : kt.modelData.j === "audio" ? x[0] !== "hide" : true)
                        delegate: AbstractButton { id: tk; required property var modelData; readonly property bool on: kt.s[modelData[0]]
                            width: 21; height: 24; hoverEnabled: true; focusPolicy: Qt.TabFocus; Accessible.name: modelData[on ? 3 : 2] + " " + kt.modelData.n
                            ToolTip.text: modelData[on ? 3 : 2]; ToolTip.visible: hovered; ToolTip.delay: 500
                            onClicked: root.ed.aksi("editor.track", {track: kt.modelData.j, key: modelData[0], on: !on})
                            background: Rectangle { radius: 5; color: tk.on ? Theme.accentSoft : tk.hovered ? Theme.hover : "transparent"; border { width: tk.visualFocus ? 2 : 0; color: Theme.accent } }
                            Ikon { visible: !!tk.modelData[1]; name: tk.modelData[1]; size: 14; anchors.centerIn: parent; color: tk.on ? Theme.accent : Theme.faint }
                            Text { visible: !tk.modelData[1]; text: "S"; anchors.centerIn: parent; color: tk.on ? Theme.accent : Theme.faint; font { pixelSize: 12; weight: Font.Bold } } }
                    } } } }
        }
        Flickable {
            id: geser
            x: root.kepala; width: tegak.width - root.kepala; height: Math.max(jalur.height + 20, tegak.height)
            contentWidth: root.total * root.pps; clip: true
            boundsBehavior: Flickable.StopAtBounds
            interactive: false
            ScrollBar.horizontal: ScrollBar { policy: ScrollBar.AsNeeded; height: 10 }
            MouseArea {
                id: sapu
                width: geser.contentWidth; height: geser.height; preventStealing: true
                property point a; property point b; property bool seret: false
                readonly property rect r: Qt.rect(Math.min(a.x, b.x), Math.min(a.y, b.y), Math.abs(a.x - b.x), Math.abs(a.y - b.y))
                onPressed: e => { root.ed.forceActiveFocus(); a = b = Qt.point(e.x, e.y); seret = false }
                onPositionChanged: e => { b = Qt.point(e.x, e.y); if (r.width + r.height > 8) seret = true }
                onReleased: e => {
                    if (!seret) { root.ed.sel = 0; root.ed.lompat(e.x / root.pps); return }
                    const l = []; let y = jalur.y
                    for (const k of root.trek) { for (const x of k.l.isi) { const y0 = y + x.b * (k.h + 3); if (x.m.start * root.pps < r.x + r.width && (x.m.start + x.m.dur) * root.pps > r.x && y0 < r.y + r.height && y0 + k.h > r.y) l.push(x.m.id) } y += k.l.n * (k.h + 3) + jalur.spacing }
                    seret = false; root.ed.pilihBanyak(l)
                }
            }
            Column {
                id: jalur
                y: 4; spacing: 4
                Repeater {
                    model: root.trek
                    delegate: Rectangle {
                        id: jl
                        required property var modelData
                        width: geser.contentWidth; height: modelData.l.n * (modelData.h + 3); radius: 5; color: Qt.alpha(Theme.panel, 0.5); opacity: root.ed.trek[modelData.j].hide || (modelData.j === "audio" && root.ed.bisu("audio")) ? 0.4 : 1
                        Repeater { model: jl.modelData.l.isi; delegate: ItemTrek { required property var modelData; ed: root.ed; lin: root; m: modelData.m; jenis: jl.modelData.j; tinggi: jl.modelData.h; y: modelData.b * (tinggi + 3) + 1 } }
                    }
                }
            }
            Rectangle { visible: sapu.seret; x: sapu.r.x; y: sapu.r.y; width: sapu.r.width; height: sapu.r.height; color: Theme.accentSoft; opacity: 0.6; border { width: 1; color: Theme.accent } }
            Repeater { model: root.doc.markers; delegate: Rectangle { required property var modelData; x: modelData * root.pps; width: 1; height: geser.height; color: Theme.warn; opacity: 0.6 } }
        }
        WheelHandler {
            acceptedModifiers: Qt.ControlModifier
            onWheel: e => root.perbesar(e.angleDelta.y > 0 ? 1.2 : 1 / 1.2, Math.max(0, point.position.x - root.kepala))
        }
        WheelHandler { acceptedModifiers: Qt.NoModifier; orientation: Qt.Vertical; acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onWheel: e => { const d = e.angleDelta.x || e.angleDelta.y; geser.contentX = Math.max(0, Math.min(geser.contentWidth - geser.width, geser.contentX - d)) } }
    }
    Rectangle {
        id: mistar
        x: root.kepala; width: parent.width - x; height: 26; color: Theme.panel; clip: true
        readonly property real langkah: [0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600].find(s => s * root.pps >= 64) || 1200
        Repeater {
            model: Math.min(200, Math.ceil(mistar.width / (mistar.langkah * root.pps)) + 1)
            delegate: Item {
                required property int index
                readonly property real tt: (Math.floor(geser.contentX / (mistar.langkah * root.pps)) + index) * mistar.langkah
                x: tt * root.pps - geser.contentX; height: 26
                Rectangle { width: 1; height: 8; y: 18; color: Theme.faint }
                Txt { x: 4; y: 5; dim: true; font.pixelSize: 11; wrapMode: Text.NoWrap; text: mistar.langkah < 1 ? Theme.jam(parent.tt) + "." + String(Math.round(parent.tt % 1 * 100)).padStart(2, "0") : Theme.jam(parent.tt) }
            }
        }
        Repeater { model: root.doc.markers; delegate: Ikon { required property var modelData; name: "bendera"; size: 11; color: Theme.warn; x: modelData * root.pps - geser.contentX - 1; y: 1 } }
        MouseArea { anchors.fill: parent; onPressed: e => root.ed.lompat((geser.contentX + e.x) / root.pps); onPositionChanged: e => root.ed.lompat((geser.contentX + e.x) / root.pps) }
    }
    Item {
        x: root.kepala; width: parent.width - x; height: parent.height; clip: true
        Rectangle { x: root.ed.t * root.pps - geser.contentX - 1; width: 2; height: parent.height; color: Theme.accent
            Rectangle { x: -5; width: 12; height: 12; radius: 3; color: Theme.accent } }
    }
}
