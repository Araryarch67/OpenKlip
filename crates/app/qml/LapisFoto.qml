import QtQuick
import QtQuick.Effects
import QtQuick.Shapes
import openklip

// Satu lapisan desain foto. Posisi tengah dan ukuran relatif terhadap lebar halaman.
Item {
    id: root
    property var m
    property real hw: 1080
    property real hh: 1080
    property bool siap: m.type !== "image" || (im.status === Image.Ready && !sibuk) || im.status === Image.Error || gagal
    property bool sibuk: false
    property bool gagal: false
    property string hasil
    property int giliran: 0
    readonly property size asli: Qt.size(im.implicitWidth, im.implicitHeight)
    width: (m.type === "text" ? Math.min(m.w, 3) : m.w) * hw
    height: m.type === "text" ? tx.implicitHeight + (m.box ? m.size * 0.4 : 0) : m.h * hw
    rotation: m.rot || 0
    opacity: m.op === undefined ? 1 : m.op
    visible: !m.hide
    readonly property string kunci: m.type === "image" ? m.src + JSON.stringify(m.adj || {}) : ""
    onKunciChanged: olah()
    Component.onCompleted: olah()
    function olah() {
        if (m.type !== "image") return
        const g = ++giliran; sibuk = true; gagal = false
        Store.ask("photo.process", {src: m.src, adjust: m.adj || {}, max: 2400}, r => { if (typeof giliran !== "undefined" && g === giliran) { hasil = Theme.url(r.path); sibuk = false } }, e => { if (typeof giliran !== "undefined" && g === giliran) { gagal = true; sibuk = false } })
    }
    layer.enabled: !!m.shadow || !!m.blend
    layer.effect: MultiEffect { shadowEnabled: !!root.m.shadow; shadowColor: "#a0000000"; shadowBlur: 0.8; shadowVerticalOffset: root.hw * 0.008; blurMax: 48 }

    // gambar
    Item {
        anchors.fill: parent; visible: root.m.type === "image"
        layer.enabled: root.m.type === "image" && !!root.m.radius
        layer.effect: MultiEffect { maskEnabled: true; maskSource: sudut; maskThresholdMin: 0.5; maskSpreadAtMin: 1 }
        clip: true
        Image { id: im; anchors.fill: parent; source: root.hasil; fillMode: root.m.fit === "contain" ? Image.PreserveAspectFit : Image.PreserveAspectCrop; smooth: true; mipmap: true; asynchronous: true; retainWhileLoading: true }
        Rectangle { anchors.fill: parent; visible: root.gagal; color: "#40ff0000"; Txt { anchors.centerIn: parent; text: "Foto tidak ditemukan"; font.pixelSize: root.hw * 0.03 } }
    }
    Item { id: sudut; anchors.fill: parent; visible: false; layer.enabled: root.m.type === "image" && !!root.m.radius; Rectangle { anchors.fill: parent; radius: Math.min(width, height) / 2 * (root.m.radius || 0) } }
    Rectangle { visible: root.m.type === "image" && !!root.m.bw; anchors.fill: parent; color: "transparent"; radius: Math.min(width, height) / 2 * (root.m.radius || 0); border { width: (root.m.bw || 0) * root.hw; color: root.m.bc || "#ffffff" } }

    // teks
    Rectangle { visible: root.m.type === "text" && !!root.m.box; anchors.centerIn: parent; width: Math.min(tx.contentWidth + root.fs * 0.7, root.width + root.fs * 0.7); height: root.height; radius: root.fs * 0.15; color: root.m.box || "transparent" }
    readonly property real fs: (m.size || 0.08) * hw
    component Tulis: Text {
        width: root.width
        text: root.m.text || ""; textFormat: Text.PlainText; wrapMode: Text.Wrap
        horizontalAlignment: root.m.align === "left" ? Text.AlignLeft : root.m.align === "right" ? Text.AlignRight : Text.AlignHCenter
        lineHeight: root.m.lh || 1.1
        font { family: root.m.font || "Inter"; pixelSize: Math.max(1, root.fs); weight: root.m.bold === false ? Font.Normal : Font.Bold; italic: !!root.m.italic; letterSpacing: (root.m.ls || 0) * root.fs; capitalization: root.m.caps ? Font.AllUppercase : Font.MixedCase }
    }
    Repeater { model: root.m.type === "text" && root.m.stroke ? 12 : 0; delegate: Tulis { required property int index; x: tx.x + root.fs * 0.06 * Math.cos(index * Math.PI / 6); y: tx.y + root.fs * 0.06 * Math.sin(index * Math.PI / 6); color: root.m.stroke } }
    Tulis { id: tx; visible: root.m.type === "text"; anchors.centerIn: parent; color: root.m.color || "#ffffff" }

    // bentuk
    readonly property var jalur: ({
        kotak: "M0 0H100V100H0Z", bulat: "M14 0H86Q100 0 100 14V86Q100 100 86 100H14Q0 100 0 86V14Q0 0 14 0Z", lingkaran: "M50 0A50 50 0 1 1 49.99 0Z", garis: "M0 0H100V100H0Z",
        panah: "M0 32H62V0L100 50L62 100V68H0Z", segitiga: "M50 0L100 100H0Z", bintang: "M50 0L62 34L98 35L69 57L79 91L50 71L21 91L31 57L2 35L38 34Z",
        hati: "M50 100C-35 45 15 -25 50 22C85 -25 135 45 50 100Z", balon: "M14 0H86Q100 0 100 14V64Q100 78 86 78H42L20 100V78H14Q0 78 0 64V14Q0 0 14 0Z", bingkai: "M0 0H100V100H0Z"})
    Shape {
        visible: root.m.type === "shape"
        width: 100; height: 100
        transform: Scale { xScale: root.width / 100; yScale: root.height / 100 }
        preferredRendererType: Shape.CurveRenderer
        ShapePath { fillColor: root.m.type === "shape" && root.m.shape !== "bingkai" ? root.m.color || "#ff8745" : "transparent"; strokeColor: "transparent"; strokeWidth: -1; PathSvg { path: root.m.type === "shape" && root.m.shape !== "bingkai" ? root.jalur[root.m.shape] || "" : "" } }
    }
    Rectangle { visible: root.m.shape === "bingkai"; anchors.fill: parent; color: "transparent"; radius: root.hw * 0.02; border { width: root.hw * 0.012; color: root.m.color || "#ff8745" } }

    // coretan
    Canvas {
        id: cv
        visible: root.m.type === "draw"; anchors.fill: parent
        readonly property string k: root.m.type === "draw" ? JSON.stringify([root.m.pts, root.m.color, root.m.size, width]) : ""
        onKChanged: requestPaint()
        onPaint: {
            const c = getContext("2d"); c.reset(); if (root.m.type !== "draw") return
            c.strokeStyle = root.m.color; c.lineWidth = root.m.size * root.hw; c.lineCap = c.lineJoin = "round"
            for (const g of root.m.pts) { c.beginPath(); g.forEach((p, i) => i ? c.lineTo(p[0] * width, p[1] * height) : c.moveTo(p[0] * width, p[1] * height)); if (g.length === 1) c.lineTo(g[0][0] * width + 0.1, g[0][1] * height); c.stroke() }
        }
    }
}
