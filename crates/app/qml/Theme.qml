pragma Singleton
import QtQuick

QtObject {
    readonly property color bg: "#120f0d"
    readonly property color panel: "#1a1613"
    readonly property color raised: "#241f1b"
    readonly property color hover: "#2e2823"
    readonly property color line: "#332c27"
    readonly property color text: "#f4efea"
    readonly property color dim: "#a89f97"
    readonly property color faint: "#756c65"
    readonly property color accent: "#ff8745"
    readonly property color accentSoft: "#3a2013"
    readonly property color ok: "#5fcf8e"
    readonly property color warn: "#f2c14e"
    readonly property color bad: "#ff6b5e"
    readonly property int r: 8

    function nama(p) {
        return ({youtube: "YouTube", facebook: "Facebook", instagram: "Instagram", tiktok: "TikTok", x: "X", threads: "Threads", linkedin: "LinkedIn",
            bluesky: "Bluesky", mastodon: "Mastodon", pinterest: "Pinterest", telegram: "Telegram", discord: "Discord", reddit: "Reddit"})[p] || p
    }
    function pad(n) { return String(n).padStart(2, "0") }
    function jam(s) {
        s = Math.max(0, s || 0)
        const m = Math.floor(s / 60)
        return (m >= 60 ? Math.floor(m / 60) + ":" + pad(m % 60) : m) + ":" + pad(Math.floor(s % 60))
    }
    function angka(n) {
        if (n === null || n === undefined) return "–"
        return n >= 1e6 ? (n / 1e6).toFixed(1).replace(".", ",") + " jt" : n >= 1e4 ? Math.round(n / 1e3) + " rb" : Number(n).toLocaleString(Qt.locale("id_ID"), "f", 0)
    }
    function waktu(iso) {
        if (!iso) return "–"
        const d = new Date(iso)
        if (isNaN(d)) return "–"
        const hari = new Date(); const sama = d.toDateString() === hari.toDateString()
        return (sama ? "hari ini " : d.toLocaleDateString(Qt.locale("id_ID"), "d MMM ")) + pad(d.getHours()) + ":" + pad(d.getMinutes())
    }
    function url(p) { return p ? (String(p).startsWith("file:") || String(p).startsWith("http") ? p : "file://" + (String(p)[0] === "/" ? "" : "/") + encodeURI(String(p).replace(/\\/g, "/")).replace(/#/g, "%23").replace(/\?/g, "%3F")) : "" }
}
