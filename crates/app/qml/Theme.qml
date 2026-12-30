pragma Singleton
import QtQuick

QtObject {
    // Material You: satu warna pilihan menurunkan semua warna lain lewat tingkat terangnya (tone 0–100).
    readonly property var warna: [{id: "oranye", name: "Oranye", h: 52}, {id: "merah", name: "Merah", h: 25}, {id: "merahmuda", name: "Pink", h: 355}, {id: "ungu", name: "Ungu", h: 310},
        {id: "biru", name: "Biru", h: 270}, {id: "toska", name: "Toska", h: 200}, {id: "hijau", name: "Hijau", h: 145}, {id: "kuning", name: "Kuning", h: 85}]
    readonly property real hue: (warna.find(w => w.id === Store.settings.accent) || warna[0]).h
    // CIE LCh ke sRGB; warna yang tidak muat di layar dikurangi pekatnya sampai muat.
    function tone(t, c, h) {
        const a = (h === undefined ? hue : h) * Math.PI / 180, f = x => x > 6 / 29 ? x * x * x : (x - 4 / 29) * 3 * 36 / 841
        for (let k = c; ; k -= 2) {
            const m = Math.max(0, k), y = (t + 16) / 116, X = 0.95047 * f(y + m * Math.cos(a) / 500), Y = f(y), Z = 1.08883 * f(y - m * Math.sin(a) / 200)
            const l = [3.2406 * X - 1.5372 * Y - 0.4986 * Z, -0.9689 * X + 1.8758 * Y + 0.0415 * Z, 0.0557 * X - 0.204 * Y + 1.057 * Z]
            if (m > 0 && l.some(v => v < -0.002 || v > 1.002)) continue
            const g = l.map(v => { v = Math.max(0, Math.min(1, v)); return v <= 0.0031308 ? 12.92 * v : 1.055 * Math.pow(v, 1 / 2.4) - 0.055 })
            return Qt.rgba(g[0], g[1], g[2], 1)
        }
    }
    readonly property color bg: tone(6, 4)
    readonly property color panel: tone(11, 6)
    readonly property color raised: tone(17, 7)
    readonly property color hover: tone(23, 8)
    readonly property color line: tone(27, 8)
    readonly property color text: tone(92, 3)
    readonly property color dim: tone(76, 8)
    readonly property color faint: tone(58, 8)
    readonly property color accent: tone(78, 52)
    readonly property color accentHover: tone(84, 42)
    readonly property color diAccent: tone(18, 36)
    readonly property color accentSoft: tone(26, 24)
    readonly property color diSoft: tone(90, 22)
    readonly property color ok: "#7ddba0"
    readonly property color diOk: "#00391c"
    readonly property color warn: "#f2c56b"
    readonly property color bad: "#ffb4ab"
    readonly property color badSoft: "#4a1512"
    readonly property string font: "Space Grotesk"
    readonly property color menu: tone(20, 9)
    // Ukuran baku: semua yang sebaris memakai tinggi yang sama.
    readonly property int tinggi: 40
    readonly property int tinggiKecil: 32
    readonly property int tinggiBesar: 56
    readonly property int r: 12
    readonly property int rKartu: 20
    readonly property int cepat: 150

    // Nama berkas untuk ditampilkan. Proyek lama masih menunjuk `bahan-1.mp4`, jadi hanya tulisannya yang diganti.
    function berkas(p) { return String(p || "").split(/[\/\\]/).pop().replace(/^bahan-(\d+\.)/, "footage-$1").replace(/^sumber\.mp4$/, "footage.mp4") }
    // Tandai sisi tiap tombol yang bersebelahan dengan tombol lain pada baris yang sama.
    function sambung(wadah) {
        const b = []
        for (let i = 0; i < wadah.children.length; i++) { const c = wadah.children[i]; if (c.visible && c.sisi !== undefined) b.push(c) }
        b.forEach((c, i) => c.sisi = (i > 0 && b[i - 1].y === c.y ? 1 : 0) | (i < b.length - 1 && b[i + 1].y === c.y ? 2 : 0))
    }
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
