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
    property string version: ""
    property bool quit: false
    property var update: ({state: ""})
    property var apps: ({google: false, meta: false})
    property var ai: ({found: [], note: null, waiting: 0, ok: null, login: null})
    property int raise: 0
    // Mesin posting sendiri tidak butuh sambungan apa pun untuk kalender, ide, dan pustaka.
    readonly property bool sendiri: settings.posting_engine !== "openpost"
    readonly property bool medsosSiap: sendiri || (openpost.connected && !!settings.openpost_workspace_id)
    readonly property var akunMedsos: sendiri ? accounts.map(a => ({id: a.id, platform: a.platform, account_username: a.name, is_active: a.active, messaging_only: false})) : openpost.accounts.map(a => Object.assign({}, a, {account_username: "@" + a.account_username}))
    readonly property bool adaAkun: sendiri ? accounts.length > 0 : openpost.connected
    property int imported: 0
    property var uploads: ({})
    property var news: []
    property var briefs: []
    property var moments: null
    property int kabarAkhir: -1
    signal adaKabar(var k)
    property bool paused: false
    // Nama channel yang sedang diriset selama jeda.
    property var learning: null
    property var reviewing: null
    property var kataRiset: []
    function muatRiset(jadi) { ask("learn.get", {}, r => { kataRiset = [].concat.apply([], r.channels.map(c => c.keywords.slice(0, 2))).slice(0, 8); if (jadi) jadi(r) }) }
    property var next_run: null
    property var job: null
    property var jobs: []
    property var agent: []
    // Label pekerjaan yang berjalan, untuk tempat yang sempit.
    readonly property string kerjaan: jobs.length > 1 ? jobs.length + " automation berjalan" : job ? job.label : ""
    // Masih ada tempat untuk satu putaran lagi; `id` kosong = automation mana pun.
    function bisaJalan(id) {
        if (!jobs.length) return true
        const jalan = jobs.map(j => j.automation)
        return jobs.every(j => j.kind === "run") && jobs.length < settings.parallel_runs
            && (id ? !jalan.includes(id) : (settings.automations || []).some(a => a.enabled && a.channels.length > 0 && !jalan.includes(a.id)))
    }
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
    property bool tambahAkun: false
    property var draft: null
    property var toast: null
    property var jendela: null
    // Pemilih berkas sistem pernah gagal muncul, jadi tidak dicoba lagi sampai aplikasi dibuka ulang.
    property bool pilihSendiri: false
    property string folderAkhir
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
    readonly property bool barSendiri: backend.ownBar()
    readonly property bool atasMax: backend.overMax
    function lepasBingkai(t, l, r) { return backend.frame(t, l, r) }
    // Topik (misalnya "Prabowo") dicari sebagai live yang sudah selesai dari banyak channel.
    function topik(c) { return String(c.id).startsWith("topik:") }
    function tambahTopik(t) {
        const nama = t.trim().replace(/\s+/g, " "), id = "topik:" + (nama.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || Date.now())
        if (settings.channels.some(c => c.id === id)) { gagal("Topik itu sudah ada"); return false }
        return simpan({channels: settings.channels.concat([{id: id, name: nama, url: "", rule: "general", media_policy: "local_only", enabled: true, hashtags: [nama.toLowerCase().replace(/[^a-z0-9]+/g, "")].filter(x => x)}])})
    }
    function kanalSah(a) { return /youtube\.com\/(@|channel\/|c\/)[^\/\s]+/.test(a) }
    function tambahKanal(a) {
        const u = a.trim().split(/[?#]/)[0].replace(/\/+$/, "").replace(/\/(streams|videos|featured|live|shorts)$/, "")
        const nama = decodeURIComponent(u.split("/").pop()).replace(/^@/, ""), id = nama.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "channel-" + Date.now()
        if (settings.channels.some(c => c.id === id)) { gagal("Channel itu sudah ada"); return false }
        return simpan({channels: settings.channels.concat([{id: id, name: nama, url: (/^https?:/.test(u) ? u : "https://" + u) + "/streams", rule: "general", media_policy: "local_only", enabled: true, hashtags: []}])})
    }
    TextEdit { id: papanKlip; visible: false }
    function papan() { papanKlip.text = ""; papanKlip.paste(); const t = papanKlip.text.trim(); if (!t) gagal("Belum ada yang disalin. Salin dulu alamat videonya di YouTube."); return t }
    function salin(t) { papanKlip.text = t; papanKlip.selectAll(); papanKlip.copy(); papanKlip.deselect() }
    // Buka alamat di browser. Kalau tidak bisa, alamatnya sudah tersalin dan tinggal ditempel.
    function web(u) {
        toast = {kind: "ok", text: "Membuka browser…"}
        ask("link.open", {target: u}, () => { toast = {kind: "ok", text: "Halaman dibuka di browser. Belum kelihatan? Cek jendela browser-mu."} },
            () => { salin(u); toast = {kind: "error", text: "Browser tidak bisa dibuka otomatis. Alamatnya sudah disalin: buka browser-mu, lalu tempel di kolom alamat."} })
    }
    function salinAlamat(u) { salin(u); toast = {kind: "ok", text: "Alamat disalin. Buka browser-mu, lalu tempel di kolom alamat."} }
    function kunci() { return "ok-" + Date.now().toString(36) + "-" + Math.random().toString(36).slice(2, 10) }
    // Akun yang dipakai klip otomatis; boleh lebih dari satu.
    function pakaiAkun(a, on) {
        const m = Object.assign({}, settings.accounts), l = (m[a.platform] || []).filter(i => i !== a.id)
        if (on) l.push(a.id)
        if (l.length) m[a.platform] = l; else delete m[a.platform]
        return simpan({accounts: m})
    }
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
