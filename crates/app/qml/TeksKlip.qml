import QtQuick
import openklip

// Teks di pratinjau, dalam ukuran kanvas asli.
Item {
    id: root
    property var d
    property real t: 0
    property int cw: 1080
    readonly property var st: Object.assign({x: 0.5, font: "", italic: false, boxed: "", rotation: 0, anim: "", fade_out: false, timer: ""}, d.style || {})
    readonly property real u: t - d.start
    readonly property string isi: {
        const jam = s => Theme.pad(Math.floor(s / 60)) + ":" + Theme.pad(Math.floor(s % 60))
        if (st.timer === "down") return jam(Math.max(0, Math.ceil(d.dur) - Math.floor(u)))
        if (st.timer === "up") return jam(Math.floor(Math.max(0, u)))
        if (st.anim === "type") return d.text.slice(0, 1 + Math.floor(u / Math.min(0.06, d.dur * 0.6 / Math.max(1, d.text.length))))
        return d.text
    }
    // Kata yang sedang diucapkan dan awalnya; hitungannya sama dengan mesin render.
    readonly property var kata: d.text.split(/\s+/).filter(x => x)
    readonly property var awal: {
        if (st.times && st.times.length === kata.length) return st.times
        const n = kata.reduce((a, x) => a + x.length, 0) || 1
        let a = 0
        return kata.map(x => { const v = a; a += d.dur * x.length / n; return v })
    }
    readonly property int kini: { let i = 0; for (let j = 0; j < awal.length; j++) if (u >= awal[j]) i = j; return i }
    readonly property bool berwarna: !st.timer && (st.anim === "karaoke" || st.anim === "kinetik" || !!(st.accent && st.accent.length))
    function susun(tepi) {
        const e = x => x.replace(/&/g, "&amp;").replace(/</g, "&lt;"), w = (x, c) => "<font color='" + c + "'>" + e(x) + "</font>"
        const nyala = st.anim === "kinetik" && String(d.color).toLowerCase() === "#ffd60a" ? "#ff3b30" : "#ffd60a"
        // Ganti baris yang ditulis pengguna tetap dipakai.
        const ujung = []; let n = 0; for (const l of d.text.split("\n")) { n += l.split(/\s+/).filter(x => x).length; ujung.push(n - 1) }
        return kata.map((x, j) => st.anim === "kinetik" && j > kini ? w(x, "#00000000") : tepi ? e(x)
            : (st.anim === "karaoke" || st.anim === "kinetik") ? (j === kini ? w(x, nyala) : e(x)) : (st.accent || []).includes(j) ? w(x, "#ff1f1f") : e(x)).map((x, j) => x + (j === kata.length - 1 ? "" : ujung.includes(j) ? "<br>" : " ")).join("")
    }
    readonly property string kaya: berwarna ? susun(false) : ""
    readonly property real membal: { if (st.anim !== "kinetik") return 1; const v = u - (awal[kini] || 0); return v < 0.09 ? 0.85 + 0.25 * Math.max(0, v) / 0.09 : v < 0.19 ? 1.1 - 0.1 * (v - 0.09) / 0.1 : 1 }
    width: Math.min(tx.implicitWidth, cw - 120) + (st.boxed ? d.size * 0.5 : 0)
    height: tx.height + (st.boxed ? d.size * 0.25 : 0)
    rotation: st.rotation
    opacity: d.opacity / 100 * (["fade", "slide"].includes(st.anim) ? Math.min(1, Math.max(0, u / 0.25)) : 1) * (st.fade_out ? Math.min(1, Math.max(0, (d.dur - u) / 0.25)) : 1)
    scale: membal !== 1 ? membal : d.pop ? 0.8 + 0.2 * Math.min(1, Math.max(0, u / 0.1)) : 1
    transform: Translate { y: root.st.anim === "slide" ? root.d.size * (1 - Math.min(1, Math.max(0, root.u / 0.25))) : 0 }
    Rectangle { anchors.fill: parent; visible: !!root.st.boxed; color: root.st.boxed || "transparent" }
    component Isi: Text {
        width: Math.min(ukur.implicitWidth, root.cw - 120)
        text: root.kaya || root.isi
        textFormat: root.kaya ? Text.StyledText : Text.PlainText
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        lineHeightMode: root.st.accent && root.st.accent.length ? Text.FixedHeight : Text.ProportionalHeight
        lineHeight: root.st.accent && root.st.accent.length ? root.d.size * 0.95 : 1
        font { family: root.st.font || "Inter"; pixelSize: Math.max(1, root.d.size * root.d.size / fm.height); weight: root.st.font === "Bangers" ? Font.Normal : Font.Bold; italic: root.st.italic }
        color: root.d.color
    }
    // Mesin render menghitung ukuran dari tinggi baris, bukan dari ukuran em.
    FontMetrics { id: fm; font { family: root.st.font || "Inter"; pixelSize: root.d.size; weight: root.st.font === "Bangers" ? Font.Normal : Font.Bold } }
    Text { id: ukur; visible: false; text: root.isi; textFormat: Text.PlainText; font: tx.font }
    Repeater {
        model: root.d.outline && !root.st.boxed ? 8 : 0
        delegate: Isi {
            required property int index
            readonly property real r: root.d.size * 0.055
            x: tx.x + r * Math.cos(index * Math.PI / 4); y: tx.y + r * Math.sin(index * Math.PI / 4)
            textFormat: root.berwarna ? Text.StyledText : Text.PlainText; text: root.berwarna ? root.susun(true) : root.isi; color: "#0b0d10"
        }
    }
    Isi { id: tx; anchors.centerIn: parent }
}
