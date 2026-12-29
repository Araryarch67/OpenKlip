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
    readonly property string kaya: {
        if (st.anim !== "karaoke" || st.timer) return ""
        const k = d.text.split(/\s+/).filter(x => x), n = k.reduce((a, x) => a + x.length, 0) || 1
        let a = 0, i = k.length - 1
        for (let j = 0; j < k.length; j++) { a += d.dur * k[j].length / n; if (u < a) { i = j; break } }
        const e = x => x.replace(/&/g, "&amp;").replace(/</g, "&lt;")
        return k.map((x, j) => j === i ? "<font color='#ffd60a'>" + e(x) + "</font>" : e(x)).join(" ")
    }
    width: Math.min(tx.implicitWidth, cw - 120) + (st.boxed ? d.size * 0.5 : 0)
    height: tx.height + (st.boxed ? d.size * 0.25 : 0)
    rotation: st.rotation
    opacity: d.opacity / 100 * (["fade", "slide"].includes(st.anim) ? Math.min(1, Math.max(0, u / 0.25)) : 1) * (st.fade_out ? Math.min(1, Math.max(0, (d.dur - u) / 0.25)) : 1)
    scale: d.pop ? 0.8 + 0.2 * Math.min(1, Math.max(0, u / 0.1)) : 1
    transform: Translate { y: root.st.anim === "slide" ? root.d.size * (1 - Math.min(1, Math.max(0, root.u / 0.25))) : 0 }
    Rectangle { anchors.fill: parent; visible: !!root.st.boxed; color: root.st.boxed || "transparent" }
    component Isi: Text {
        width: Math.min(ukur.implicitWidth, root.cw - 120)
        text: root.kaya || root.isi
        textFormat: root.kaya ? Text.StyledText : Text.PlainText
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        font { family: root.st.font || "Inter"; pixelSize: Math.max(1, root.d.size * root.d.size / fm.height); weight: Font.Bold; italic: root.st.italic }
        color: root.d.color
    }
    // Mesin render menghitung ukuran dari tinggi baris, bukan dari ukuran em.
    FontMetrics { id: fm; font { family: root.st.font || "Inter"; pixelSize: root.d.size; weight: Font.Bold } }
    Text { id: ukur; visible: false; text: root.isi; textFormat: Text.PlainText; font: tx.font }
    Repeater {
        model: root.d.outline && !root.st.boxed ? 8 : 0
        delegate: Isi {
            required property int index
            readonly property real r: root.d.size * 0.055
            x: tx.x + r * Math.cos(index * Math.PI / 4); y: tx.y + r * Math.sin(index * Math.PI / 4)
            textFormat: Text.PlainText; text: root.isi; color: "#0b0d10"
        }
    }
    Isi { id: tx; anchors.centerIn: parent }
}
