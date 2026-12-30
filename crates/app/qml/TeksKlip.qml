import QtQuick
import QtQuick.Effects
import openklip

// Teks di pratinjau, dalam ukuran kanvas asli. Letak tiap kata dan huruf dihitung mesin render, jadi hasilnya sama.
Item {
    id: root
    property var d
    property var tata: null
    property real t: 0
    readonly property bool tipis: root.st.font === "Inter Regular"
    readonly property string huruf: tipis ? "Inter" : root.st.font || "Inter"
    readonly property int tebal: tipis || root.st.font === "Bangers" ? Font.Normal : Font.Bold
    readonly property var st: Object.assign({}, Store.catalog.text_style, d.style || {})
    readonly property var l: tata || ({px: 1, base: 0, w: 1, h: 1, bw: 1, bh: 1, split: false, units: []})
    readonly property real u: t - d.start
    readonly property string anim: st.anim
    readonly property bool serempak: ["", "fade", "slide", "karaoke"].includes(anim)
    readonly property string nyala: String(d.color).toLowerCase() === "#ffd60a" ? "#ff3b30" : "#ffd60a"
    readonly property real tepi: d.outline && !st.boxed ? st.stroke / 100 * d.size : 0
    readonly property string jam: {
        const f = s => Theme.pad(Math.floor(s / 60)) + ":" + Theme.pad(Math.floor(s % 60)), n = Math.floor(Math.max(0, u))
        return st.timer === "down" ? f(Math.max(0, Math.ceil(d.dur) - n)) : f(n)
    }
    function naik(v, lama) { return Math.min(1, Math.max(0, v / lama)) }
    readonly property real keluar: st.fade_out ? naik(d.dur - u, 0.25) : 1
    readonly property real pop: d.pop && serempak ? 0.8 + 0.2 * naik(u, 0.1) : 1
    width: l.bw; height: l.bh
    opacity: d.opacity / 100

    component Huruf: Text {
        property var m
        property real maju: 0
        property real gx: 0
        property real gy: 0
        text: root.st.timer ? root.jam : m.t
        textFormat: Text.PlainText
        font { family: root.huruf; pixelSize: Math.max(1, Math.round(root.l.px * m.k)); weight: root.tebal; italic: root.st.italic; hintingPreference: Font.PreferNoHinting }
        x: gx - maju / 2; y: gy + root.l.base * m.k - baselineOffset
    }
    // Satu lapis tulisan; `cat` kosong berarti warna huruf itu sendiri.
    component Lapis: Item {
        id: lp
        property string cat
        property real garis: 0
        property bool isi: true
        x: root.width / 2; y: root.height / 2
        Repeater {
            model: root.l.units.length
            delegate: Item {
                id: h
                required property int index
                readonly property var m: root.l.units[index] || ({t: "", x: 0, y: 0, r: 0, k: 1, s: 0, e: 0, c: "#ffffff", sub: false})
                readonly property real v: root.u - (root.anim === "karaoke" ? 0 : m.s)
                readonly property bool kini: !m.sub && root.u >= m.s && root.u < m.e
                readonly property string warna: lp.cat || (["karaoke", "kinetik"].includes(root.anim) && kini ? root.nyala : m.c)
                // Jarak maju huruf, seperti mesin render; lebar Text ikut menghitung ujung huruf yang menjorok.
                readonly property real maju: ukur.advanceWidth
                TextMetrics { id: ukur; text: root.st.timer ? root.jam : h.m.t; font { family: root.huruf; pixelSize: Math.max(1, Math.round(root.l.px * h.m.k)); weight: root.tebal; italic: root.st.italic; hintingPreference: Font.PreferNoHinting } }
                visible: v >= 0
                x: m.x * root.pop
                y: m.y * root.pop + (root.anim === "slide" ? root.d.size * (1 - root.naik(v, 0.25)) : root.anim.endsWith("_naik") ? root.d.size * 0.6 * (1 - root.naik(v, 0.25)) : 0)
                rotation: m.r + (root.anim === "goyang" ? 4 * (Math.abs(((root.u / 0.3) % 2 + 2) % 2 - 1) * -2 + 1) : 0)
                scale: {
                    if (root.anim.endsWith("_pop") && !m.sub) return v < 0.15 ? 0.01 + 1.14 * root.naik(v, 0.15) : 1.15 - 0.15 * root.naik(v - 0.15, 0.1)
                    if (root.anim === "kinetik" && !m.sub) return !kini ? 1 : v < 0.09 ? 0.55 + 0.63 * root.naik(v, 0.09) : 1.18 - 0.14 * root.naik(v - 0.09, 0.1)
                    return root.pop
                }
                opacity: root.keluar * (root.anim === "fade" || root.anim === "slide" || root.anim.endsWith("_fade") || root.anim.endsWith("_naik") ? root.naik(v, 0.25) : 1)
                Repeater {
                    model: lp.garis > 0 ? (lp.garis > 8 ? 16 : 8) : 0
                    delegate: Huruf {
                        m: h.m; maju: h.maju
                        required property int index
                        readonly property real a: index * Math.PI * 2 / (lp.garis > 8 ? 16 : 8)
                        gx: lp.garis * Math.cos(a); gy: lp.garis * Math.sin(a); color: lp.cat || root.st.stroke_color || "#0b0d10"
                    }
                }
                Huruf { m: h.m; maju: h.maju; visible: lp.isi; color: h.warna }
            }
        }
    }
    // Lapis buram digambar di bidang yang lebih luas supaya tepinya tidak terpotong.
    component Buram: Item {
        id: br
        property real sebar: 0
        // Disetel supaya sama lebarnya dengan blur mesin render.
        readonly property real lebar: 3.5
        default property alias dalam: bidang.data
        readonly property real pad: Math.ceil(sebar * 3 + root.d.size)
        x: -pad; y: -pad; width: root.width + pad * 2; height: root.height + pad * 2
        layer.enabled: sebar > 0.5
        layer.effect: MultiEffect { blurEnabled: true; blur: 1; blurMax: Math.max(2, Math.min(64, Math.round(br.sebar * br.lebar))); blurMultiplier: Math.max(0, br.sebar * br.lebar / 64 - 1) }
        Item { id: bidang; x: br.pad; y: br.pad; width: root.width; height: root.height }
    }

    Item {
        anchors.fill: parent
        rotation: root.st.rotation
        Rectangle {
            visible: !!root.st.boxed; anchors.centerIn: parent; anchors.verticalCenterOffset: root.anim === "slide" ? root.d.size * (1 - root.naik(root.u, 0.25)) : 0
            width: root.l.bw; height: root.l.bh; radius: root.st.round / 100 * height / 2; color: root.st.boxed || "transparent"; scale: root.pop
            opacity: root.keluar * (["fade", "slide"].includes(root.anim) ? root.naik(root.u, 0.25) : 1)
        }
        Loader { active: root.st.shadow > 0; anchors.fill: parent; sourceComponent: Item { Buram { sebar: root.st.shadow_blur / 100 * root.d.size * 0.3
            Lapis { id: bay; cat: root.st.shadow_color; garis: root.tepi; 
                // Arah bayangan tetap ke kanan bawah layar walau teksnya diputar.
                readonly property real a: -root.st.rotation * Math.PI / 180
                readonly property real j: root.st.shadow / 100 * root.d.size
                transform: Translate { x: bay.j * (Math.cos(bay.a) - Math.sin(bay.a)); y: bay.j * (Math.sin(bay.a) + Math.cos(bay.a)) } } } } }
        Loader { active: root.st.glow > 0; anchors.fill: parent; sourceComponent: Item { Buram { sebar: root.d.size * 0.16 * root.st.glow / 100
            Lapis { cat: root.st.glow_color; garis: root.tepi + root.d.size * 0.09 * root.st.glow / 100 } } } }
        // Garis tepi di bawah semua huruf, supaya huruf berikutnya tidak menutupi huruf sebelumnya.
        Lapis { garis: root.tepi; isi: false }
        Lapis {}
    }
}
