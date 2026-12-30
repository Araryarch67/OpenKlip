pragma Singleton
import QtQuick
import openklip

// Satu-satunya pintu ke mesin Rust. `s` berisi keadaan; tiap bagian hanya diganti bila isinya berubah.
Item {
    id: root
    property var runs: []
    property var events: []
    property var flow: ({cycle: "", rows: []})
    property var candidates: []
    property var clips: []
    property var animations: []
    property var designs: []
    property var channels: []
    property var analytics: ({})
    property var settings: ({channels: [], platforms: [], openpost_accounts: {}, accounts: {}})
    property var accounts: []
    property var posts: []
    property var linking: null
    property var apps: ({google: false, meta: false})
    property int raise: 0
    // Mesin posting sendiri tidak butuh sambungan apa pun untuk kalender, ide, dan pustaka.
    readonly property bool sendiri: settings.posting_engine !== "openpost"
    readonly property bool medsosSiap: sendiri || (openpost.connected && !!settings.openpost_workspace_id)
    readonly property var akunMedsos: sendiri ? accounts.map(a => ({id: a.id, platform: a.platform, account_username: a.name, is_active: a.active, messaging_only: false})) : openpost.accounts.map(a => Object.assign({}, a, {account_username: "@" + a.account_username}))
    readonly property bool adaAkun: sendiri ? accounts.length > 0 : openpost.connected
    property int imported: 0
    property var uploads: ({})
    property var news: []
    property int kabarAkhir: -1
    signal adaKabar(var k)
    property bool paused: false
    property var next_run: null
    property var job: null
    property var openpost: ({connected: false, login: "off", accounts: [], workspaces: []})
    property var tools: []
    property var notices: []
    property int editor_rev: 0
    property var editor_clip: null
    property bool preparing: false
    property var preview: null
    property var outro_preview: null

    property string page: "Ringkasan"
    // Laman terakhir di luar editor, untuk tombol Kembali.
    property string asal: "Klip"
    onPageChanged: if (!["Editor", "Foto"].includes(page)) asal = page
    property string settingTab: "Kanal"
    property string panduan: ""
    property bool gantiKunci: false
    property var draft: null
    property var toast: null
    property int lastNotice: -1
    property var cache: ({})
    property var waiting: ({})
    property int seq: 0
    readonly property var catalog: call("catalog") || ({})
    readonly property var styles: call("styles") || []

    signal ditolak(string pesan)

    function apply(json) {
        if (!json) return
        const v = JSON.parse(json)
        for (const k in v) {
            const j = JSON.stringify(v[k])
            if (cache[k] === j) continue
            cache[k] = j
            if (k in root) root[k] = v[k]
        }
        // Kabar yang masuk saat aplikasi terbuka diberitahukan sekali; yang lama cukup tampil di Beranda.
        const kb = news.length ? news[0].id : 0
        if (kabarAkhir >= 0 && kb > kabarAkhir) adaKabar(news[0])
        kabarAkhir = Math.max(kabarAkhir, kb)
        const n = notices.length ? notices[notices.length - 1] : null
        if (n && n.id > lastNotice) {
            if (lastNotice >= 0 || n.kind === "error") toast = {kind: n.kind, text: n.text}
            lastNotice = n.id
        } else if (lastNotice < 0) lastNotice = 0
    }
    function gagal(m) { toast = {kind: "error", text: m}; ditolak(m) }
    function call(name, args) {
        const r = JSON.parse(backend.call(name, JSON.stringify(args || {})))
        if (r.error !== undefined) { gagal(r.error); return undefined }
        if (r.ok && r.ok.message) toast = {kind: "ok", text: r.ok.message}
        return r.ok === null ? null : r.ok
    }
    // `call` tanpa pesan galat, untuk hal yang wajar gagal.
    function coba(name, args) {
        const r = JSON.parse(backend.call(name, JSON.stringify(args || {})))
        return r.error !== undefined ? undefined : r.ok
    }
    function ask(name, args, ok, fail) {
        const i = ++seq
        waiting[i] = {ok: ok, fail: fail}
        backend.request(i, name, JSON.stringify(args || {}))
    }
    // Tambah kanal cukup dari alamatnya; nama diambil dari alamat itu.
    function kanalSah(a) { return /youtube\.com\/(@|channel\/|c\/)[^\/\s]+/.test(a) }
    function tambahKanal(a) {
        const u = a.trim().split(/[?#]/)[0].replace(/\/+$/, "").replace(/\/(streams|videos|featured|live|shorts)$/, "")
        const nama = decodeURIComponent(u.split("/").pop()).replace(/^@/, ""), id = nama.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "channel-" + Date.now()
        if (settings.channels.some(c => c.id === id)) { gagal("Channel itu sudah ada"); return false }
        return simpan({channels: settings.channels.concat([{id: id, name: nama, url: (/^https?:/.test(u) ? u : "https://" + u) + "/streams", rule: "general", media_policy: "local_only", enabled: true, hashtags: []}])})
    }
    TextEdit { id: papanKlip; visible: false }
    function papan() { papanKlip.text = ""; papanKlip.paste(); const t = papanKlip.text.trim(); if (!t) gagal("Belum ada yang disalin. Salin dulu alamat videonya di YouTube."); return t }
    function kunci() { return "ok-" + Date.now().toString(36) + "-" + Math.random().toString(36).slice(2, 10) }
    function simpan(patch) { return call("settings.save", patch) !== undefined }
    function buka(p, tab) { if (tab) settingTab = tab; page = p }
    function tulis(d) { draft = d; page = "Tulis" }

    Backend {
        id: backend
        onStateJsonChanged: root.apply(stateJson)
        onReplied: (id, result) => {
            const w = root.waiting[id]; delete root.waiting[id]
            const r = JSON.parse(result)
            if (!w) return
            if (r.error !== undefined) { if (w.fail) w.fail(r.error); else root.gagal(r.error) }
            else if (w.ok) w.ok(r.ok)
        }
        Component.onCompleted: root.apply(stateJson)
    }
}
