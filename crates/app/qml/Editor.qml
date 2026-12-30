import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import openklip

// Editor video: rel alat kiri, pratinjau tengah, properti kanan, timeline bawah.
FocusScope {
    id: root
    property var doc: ({video: [], overlay: [], audio: [], text: [], markers: [], w: 1080, h: 1920})
    property real durasi: 0
    property bool bisaUrung: false
    property bool bisaUlang: false
    property int rev: 0
    property real t: 0
    property bool main: false
    property int sel: 0
    property bool magnet: true
    // Alat kursor di timeline: pilih, gunting, slip, slide, roll.
    property string alat: "pilih"
    readonly property bool gunting: alat === "gunting"
    // Semua klip terpilih; `sel` adalah yang utama dan yang tampil di panel kanan.
    property var pilih: []
    property int salinan: 0
    property bool areaAman: false
    readonly property var trek: { const k = {lock: false, hide: false, mute: false, solo: false, gain_db: 0}, r = doc.tracks || {}, o = {}; for (const j of ["video", "overlay", "audio", "text"]) o[j] = Object.assign({}, k, r[j] || {}); return o }
    readonly property var panduan: doc.guides || []
    readonly property var grupPilih: { const g = []; for (const l of [doc.video, doc.overlay, doc.audio, doc.text]) for (const x of l) if (x.group && pilih.includes(x.id)) g.push(x.group); return g }
    // Yang utama selalu di urutan pertama; memilih klip lain melepas pilihan lama.
    onSelChanged: { if (!sel) pilih = []; else if (pilih[0] !== sel) pilih = [sel] }
    property bool garisX: false
    property bool garisY: false
    property string panel: "Media"
    property var media: []
    property bool tonton: false
    readonly property var item: { for (const [j, l] of [["video", doc.video], ["overlay", doc.overlay], ["audio", doc.audio], ["text", doc.text]]) { const m = l.find(x => x.id === sel); if (m) return {jenis: j, m: m} } return null }
    readonly property var klipDiJarum: doc.video.find(v => t >= v.start && t < v.start + v.dur) || null
    readonly property var klipVideo: item && item.jenis === "video" ? item.m : klipDiJarum
    focus: visible

    function terima(r) { if (!r || !r.doc) return; huruf = r.letters || ({}); doc = r.doc; durasi = r.duration; bisaUrung = r.undo; bisaUlang = r.redo; if (!judul.activeFocus) judul.text = r.title || judul.text; salinan = r.clipboard || 0; rev++; if (t > durasi) t = durasi
        const ada = semua(), p = pilih.filter(i => ada.includes(i)); if (p.length !== pilih.length) pilih = p; if (sel && !ada.includes(sel)) sel = p[0] || 0 }
    function semua() { const o = []; for (const l of [doc.video, doc.overlay, doc.audio, doc.text]) for (const x of l) o.push(x.id); return o }
    function jenisDari(id) { for (const j of ["video", "overlay", "audio", "text"]) if (doc[j].some(x => x.id === id)) return j; return "" }
    function terkunci(id) { const j = jenisDari(id); return !!j && trek[j].lock }
    function bisu(j) { return trek[j].mute || (!trek[j].solo && (trek.video.solo || trek.overlay.solo || trek.audio.solo)) }
    function pilihBanyak(l) { pilih = l; sel = l[0] || 0 }
    function alihPilih(id) { if (pilih.includes(id)) { const l = pilih.filter(i => i !== id); pilih = l; if (sel === id) sel = l[0] || 0 } else { pilih = pilih.concat([id]); if (!sel) sel = id } }
    // Panel properti mengubah semua klip terpilih yang sejenis.
    function setBanyak(p) { const j = jenisDari(sel), l = [sel].concat(pilih.filter(i => i !== sel && jenisDari(i) === j)); if (l.length < 2 || "text" in p) set(sel, p); else aksi("editor.set_many", {ids: l, props: Object.assign({at: t}, p)}) }
    function aksi(n, a) { const r = Store.call(n, a); terima(r); return r }
    function muat() { terima(Store.coba("editor.get")) }
    // Item yang punya keyframe direkam di posisi jarum.
    function set(id, p) { aksi("editor.set", {id: id, props: Object.assign({at: t}, p)}) }
    // Mengubah pose video dan overlay lewat nama besaran yang sama.
    function setPose(m, o) { if (m.aspect === undefined) set(m.id, {pose: o}); else { const n = {x: "x", y: "y", s: "w", r: "rotation", o: "opacity"}, p = {}; for (const k in o) p[n[k]] = o[k]; set(m.id, p) } }
    function maju(e, p) {
        if (e === "diam") return 0
        if (e === "halus") return p * p * (3 - 2 * p)
        if (!e.startsWith("b:")) return p
        const b = e.slice(2).split(",").map(Number), f = (a, c, u) => 3 * (1 - u) * (1 - u) * u * a + 3 * (1 - u) * u * u * c + u * u * u
        let lo = 0, hi = 1; for (let i = 0; i < 30; i++) { const m = (lo + hi) / 2; if (f(b[0], b[2], m) < p) lo = m; else hi = m }
        return f(b[1], b[3], (lo + hi) / 2)
    }
    // Pose ditambah animasi masuk, keluar, dan loop; sama dengan Anims::terms di mesin render.
    function tampil(m, w) {
        const q = pose(m, w), a = m.anims; if (!a) return q
        const u = Math.max(0, Math.min(m.dur, w - m.start)), d = [0, 0, 0, 0, 0], jepit = x => Math.max(0, Math.min(1, x))
        for (const [id, z] of [[a.enter, 1 - jepit(u / Math.min(a.enter_dur, m.dur))], [a.exit, 1 - jepit((m.dur - u) / Math.min(a.exit_dur, m.dur))]]) {
            const n = id && Store.catalog.edge_anims.find(x => x.id === id); if (!n) continue
            const k = n.back ? z * z * (2.7 * z - 1.7) : z * z * z; for (let i = 0; i < 5; i++) d[i] += n.d[i] * k
        }
        const l = a.looped && Store.catalog.loop_anims.find(x => x.id === a.looped)
        if (l) { const k = l.spin ? u / l.period : Math.sin(2 * Math.PI * u / l.period); for (let i = 0; i < 5; i++) d[i] += l.d[i] * k }
        return {x: q.x + d[0], y: q.y + d[1], s: q.s * Math.max(0, 1 + d[2]), r: q.r + d[3], o: Math.max(0, Math.min(100, q.o * (1 + d[4])))}
    }
    // Hitungannya sama dengan motion::at di mesin render.
    function posePada(keys, u) {
        const n = keys.length
        if (u <= keys[0].t) return keys[0]
        if (u >= keys[n - 1].t) return keys[n - 1]
        let i = 0; while (u >= keys[i + 1].t) i++
        const a = keys[i], b = keys[i + 1]; let p = (u - a.t) / Math.max(1e-6, b.t - a.t)
        p = maju(a.ease || "", p)
        const m = k => a[k] + (b[k] - a[k]) * p
        const q = 4 * p * (1 - p), l = a.bend || [0, 0]
        return {x: m("x") + q * l[0], y: m("y") + q * l[1], s: m("s"), r: m("r"), o: m("o")}
    }
    function pose(m, w) {
        if (m.keys && m.keys.length) return posePada(m.keys, w - m.start)
        return m.aspect !== undefined ? {x: m.x, y: m.y, s: m.w, r: m.rotation, o: m.opacity} : m.pose || {x: 0.5, y: 0.5, s: 1, r: 0, o: 100}
    }
    function titikDi(m, w) { return (m && m.keys || []).find(k => Math.abs(m.start + k.t - w) < 0.02) || null }
    function sudutDekat(m, a) { const r = pose(m, t).r; return m.keys && m.keys.length ? a + Math.round((r - a) / 360) * 360 : a }
    function kunci() { if (item && (item.jenis === "video" || item.jenis === "overlay")) aksi("editor.key", {id: sel, t: t, action: titikDi(item.m, t) ? "delete" : "add"}) }
    function setFx(id, p) { aksi("editor.set", {id: id, props: {fx: p}}) }
    function lompat(x) { t = Math.max(0, Math.min(durasi, x)) }
    function putar() { if (!main && t >= durasi - 0.03) t = 0; main = !main && durasi > 0 }
    function tambah(p) { if (!media.includes(p)) media = [p].concat(media); aksi("editor.add", {path: p, t: t}) }
    function tambahDi(p, w) { if (!media.includes(p)) media = [p].concat(media); aksi("editor.add", {path: p, t: w}) }
    function pilihMedia() { fd.jenis = "media"; fd.guna = "media"; fd.open() }
    property var huruf: ({})
    function teksTemplate(id) { const lama = doc.text.map(x => x.id); aksi("editor.text", {t: t, template: id}); const b = doc.text.find(x => !lama.includes(x.id)); if (b) sel = b.id }
    function teksBaru(p) { const lama = doc.text.map(x => x.id); aksi("editor.text", {t: t}); const b = doc.text.find(x => !lama.includes(x.id)); if (b) { sel = b.id; if (p) set(b.id, p) } }
    function adjustmentBaru() { const lama = doc.overlay.map(x => x.id); aksi("editor.adjust", {t: t}); const b = doc.overlay.find(x => !lama.includes(x.id)); if (b) sel = b.id }
    function hapus(rapat) { if (pilih.length) aksi("editor.delete", rapat === undefined ? {ids: pilih} : {ids: pilih, ripple: rapat}) }
    function salin() { if (pilih.length) { const r = aksi("editor.copy", {ids: pilih}); if (r) Store.toast = {kind: "ok", text: salinan + " klip disalin"} } }
    function tempel() { if (!salinan) return; const r = aksi("editor.paste", {t: t}); if (r && r.new) pilihBanyak(r.new) }
    function tempelAtribut() { if (salinan && pilih.length) aksi("editor.paste_attributes", {ids: pilih}) }
    // Buang bagian klip di kiri atau kanan jarum.
    function potongSisi(kiri) { const m = item && t > item.m.start && t < item.m.start + item.m.dur ? item.m : klipDiJarum; if (!m) return; const a = m.start, video = jenisDari(m.id) === "video"; if (aksi("editor.trim", {id: m.id, left: kiri, t: t}) && kiri && video) lompat(a) }
    function tepi(maju) { const c = [0, durasi]; for (const l of [doc.video, doc.overlay, doc.audio]) for (const x of l) c.push(x.start, x.start + x.dur); const l = c.filter(x => maju ? x > t + 0.02 : x < t - 0.02); if (l.length) lompat(maju ? Math.min(...l) : Math.max(...l)) }
    // Letak sambungan suara terhadap sambungan gambar: negatif = J, positif = L.
    function geserSuara(m) { const a = m && m.group ? doc.audio.find(x => x.group === m.group && x.src === m.src) : null; return a ? Math.round((a.start + a.dur - m.start - m.dur) * 100) / 100 : 0 }
    function klipSetelah(m) { const i = doc.video.findIndex(x => m && x.id === m.id); return i >= 0 ? doc.video[i + 1] || null : null }
    function gantiKlip() { fd.jenis = item && item.jenis === "audio" ? "suara" : "media"; fd.guna = "ganti"; fd.open() }
    function garisBaru(tegak) { aksi("editor.guides", {guides: panduan.concat([{vertical: tegak, at: 0.5}])}) }
    function belah() { const m = item && t > item.m.start && t < item.m.start + item.m.dur ? item.m : klipDiJarum; if (m) aksi("editor.split", {id: m.id, t: t}) }
    readonly property int revMesin: Store.editor_rev
    onRevMesinChanged: muat()
    readonly property var jadi: Store.preview
    onJadiChanged: if (jadi && visible) { main = false; tonton = true }
    Component.onCompleted: muat()
    onVisibleChanged: { if (!visible) main = false; else forceActiveFocus() }

    FrameAnimation { running: root.main && root.visible; onTriggered: { root.t = Math.min(root.durasi, root.t + frameTime); if (root.t >= root.durasi) root.main = false } }
    Keys.onPressed: e => {
        const c = e.modifiers & Qt.ControlModifier, s = e.modifiers & Qt.ShiftModifier, f = 1 / 30
        let ok = true
        if (e.key === Qt.Key_Space) putar()
        else if (c && e.key === Qt.Key_Z) aksi(s ? "editor.redo" : "editor.undo")
        else if (c && e.key === Qt.Key_Y) aksi("editor.redo")
        else if (c && e.key === Qt.Key_D && sel) aksi("editor.duplicate", {id: sel})
        else if (c && e.key === Qt.Key_C) salin()
        else if (c && e.key === Qt.Key_X) { salin(); hapus() }
        else if (c && e.key === Qt.Key_V) { if (s) tempelAtribut(); else tempel() }
        else if (c && e.key === Qt.Key_A) pilihBanyak(semua())
        else if (c && e.key === Qt.Key_G) { if (pilih.length) aksi("editor.group", {ids: pilih, on: !s}) }
        else if (c && e.key === Qt.Key_J) { if (sel) aksi("editor.join", {id: sel}) }
        else if (c) ok = false
        else if (e.key === Qt.Key_Q) potongSisi(true)
        else if (e.key === Qt.Key_W) potongSisi(false)
        else if (e.key === Qt.Key_V) alat = "pilih"
        else if (e.key === Qt.Key_C) alat = "gunting"
        else if (e.key === Qt.Key_Y) alat = "slip"
        else if (e.key === Qt.Key_U) alat = "slide"
        else if (e.key === Qt.Key_N) alat = "roll"
        else if (e.key === Qt.Key_Escape && (alat !== "pilih" || sel)) { alat = "pilih"; sel = 0 }
        else if (e.key === Qt.Key_Up) tepi(false)
        else if (e.key === Qt.Key_Down) tepi(true)
        else if (e.key === Qt.Key_F1 || e.key === Qt.Key_Question) pintas.open()
        else if (e.key === Qt.Key_S || e.key === Qt.Key_B) belah()
        else if (e.key === Qt.Key_Delete || e.key === Qt.Key_Backspace) hapus(s ? false : undefined)
        else if (e.key === Qt.Key_Left) lompat(t - (s ? 1 : f))
        else if (e.key === Qt.Key_Right) lompat(t + (s ? 1 : f))
        else if (e.key === Qt.Key_Home) lompat(0)
        else if (e.key === Qt.Key_End) lompat(durasi)
        else if (e.key === Qt.Key_M) aksi("editor.marker", {t: t})
        else if (e.key === Qt.Key_T) teksBaru()
        else if (e.key === Qt.Key_K) kunci()
        else ok = false
        e.accepted = ok
    }
    DropArea { anchors.fill: parent; keys: ["text/uri-list"]; onDropped: d => { for (const u of d.urls) root.tambah(Store.call("file.path", {path: u.toString()})) } }
    PilihBerkas {
        id: fd; property string guna; fileMode: guna === "media" ? FileDialog.OpenFiles : FileDialog.OpenFile
        onDipilih: p => { if (guna === "lapis") root.aksi("editor.overlay", {path: p, t: root.t}); else if (guna === "srt") root.aksi("editor.captions", {path: p}); else if (guna === "srt2") root.aksi("editor.captions", {path: p, second: true}); else if (guna === "ganti") root.aksi("editor.replace", {id: root.sel, path: p}); else if (guna === "lut") root.setFx(root.klipVideo.id, {lut: p}); else root.tambah(p) }
    }

    component Menu2: Menu {
        id: mn
        padding: 6
        background: AlasMenu { implicitWidth: 280 }
        enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 120 } }
        delegate: MenuItem {
            id: mi
            implicitHeight: 40
            contentItem: Text { text: mi.text; color: mi.enabled ? Theme.text : Theme.faint; font.family: Theme.font; font.pixelSize: 14; leftPadding: mi.checkable ? 28 : 8; rightPadding: 8; verticalAlignment: Text.AlignVCenter }
            indicator: Ikon { visible: mi.checked; name: "cek"; size: 18; x: 10; color: Theme.accent; anchors.verticalCenter: parent.verticalCenter }
            background: Rectangle { radius: Theme.r; color: mi.highlighted ? Theme.line : "transparent" }
        }
    }
    component MenuBtn: Btn { id: mb; flat2: true; property Menu isi; onClicked: isi.popup(mb, 0, mb.height + 4) }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        Rectangle {
            Layout.fillWidth: true; Layout.preferredHeight: 50; color: Theme.panel
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
            RowLayout {
                anchors { fill: parent; leftMargin: 8; rightMargin: 10 }
                spacing: 4
                Btn { flat2: true; ikon: "kiri"; tip: "Kembali"; onClicked: Store.page = Store.asal }
                TextField {
                    id: judul
                    Layout.preferredWidth: 210; placeholderText: "Judul video"; placeholderTextColor: Theme.faint; color: Theme.text; font.pixelSize: 15; font.weight: Font.DemiBold; selectByMouse: true
                    background: Rectangle { radius: 6; color: judul.activeFocus || judul.hovered ? Theme.bg : "transparent"; border.color: judul.activeFocus ? Theme.accent : "transparent" }
                    onTextChanged: if (!activeFocus) cursorPosition = 0
                    onAccepted: root.forceActiveFocus()
                }
                MenuBtn { text: "Proyek"; isi: Menu2 {
                    Action { text: "Proyek baru"; onTriggered: { root.sel = 0; root.aksi("editor.new"); judul.text = "" } }
                    Action { text: "Tambah media…"; onTriggered: root.pilihMedia() }
                    Action { text: "Impor subtitle SRT…"; onTriggered: { fd.jenis = "teks"; fd.guna = "srt"; fd.open() } }
                    Action { text: "Simpan subtitle SRT"; onTriggered: root.aksi("editor.export_srt") }
                    Action { text: "Simpan frame di playhead"; onTriggered: root.aksi("editor.save_frame", {t: root.t}) } } }
                MenuBtn { text: "Klip"; isi: Menu2 {
                    Action { text: "Split di playhead (S)"; onTriggered: root.belah() }
                    Action { text: "Trim kiri sampai playhead (Q)"; onTriggered: root.potongSisi(true) }
                    Action { text: "Trim kanan sampai playhead (W)"; onTriggered: root.potongSisi(false) }
                    Action { text: "Join dengan potongan setelahnya (Ctrl+J)"; enabled: root.sel > 0; onTriggered: root.aksi("editor.join", {id: root.sel}) }
                    Action { text: "Replace klip, efek tetap…"; enabled: root.sel > 0 && (!root.item || root.item.jenis !== "text" && !root.item.m.shape); onTriggered: root.gantiKlip() }
                    Action { text: "Duplikat (Ctrl+D)"; enabled: root.sel > 0; onTriggered: root.aksi("editor.duplicate", {id: root.sel}) }
                    Action { text: "Pisahkan audio, tetap ter-link"; enabled: !!root.klipVideo && root.klipVideo.has_audio; onTriggered: { const v = root.klipVideo.id, lama = root.doc.audio.map(x => x.id); if (root.aksi("editor.detach", {id: v})) { const b = root.doc.audio.find(x => !lama.includes(x.id)); if (b) root.aksi("editor.group", {ids: [v, b.id], on: true}) } } }
                    Action { text: "Pisahkan audio"; enabled: !!root.klipVideo && root.klipVideo.has_audio; onTriggered: root.aksi("editor.detach", {id: root.klipVideo.id}) }
                    Action { text: "Freeze frame di playhead"; enabled: !!root.klipDiJarum; onTriggered: root.aksi("editor.freeze", {t: root.t}) }
                    Action { text: "Split otomatis per scene"; enabled: !!root.klipVideo; onTriggered: root.aksi("editor.scenes", {id: root.klipVideo.id}) }
                    Action { text: "Hapus bagian hening"; enabled: !!root.klipVideo; onTriggered: root.aksi("editor.silence", {id: root.klipVideo.id}) }
                    Action { text: "Hapus (Delete)"; enabled: root.sel > 0; onTriggered: root.hapus() }
                    Action { text: "Ripple delete"; enabled: root.sel > 0; onTriggered: root.hapus(true) }
                    Action { text: "Hapus, sisakan gap (Shift+Delete)"; enabled: root.sel > 0; onTriggered: root.hapus(false) } } }
                MenuBtn { text: "Edit"; isi: Menu2 {
                    Action { text: "Copy (Ctrl+C)"; enabled: root.sel > 0; onTriggered: root.salin() }
                    Action { text: "Cut (Ctrl+X)"; enabled: root.sel > 0; onTriggered: { root.salin(); root.hapus() } }
                    Action { text: "Paste di playhead (Ctrl+V)"; enabled: root.salinan > 0; onTriggered: root.tempel() }
                    Action { text: "Paste efek dan style saja (Ctrl+Shift+V)"; enabled: root.salinan > 0 && root.sel > 0; onTriggered: root.tempelAtribut() }
                    Action { text: "Pilih semua (Ctrl+A)"; onTriggered: root.pilihBanyak(root.semua()) }
                    Action { text: "Group (Ctrl+G)"; enabled: root.pilih.length > 1; onTriggered: root.aksi("editor.group", {ids: root.pilih, on: true}) }
                    Action { text: "Ungroup / unlink (Ctrl+Shift+G)"; enabled: root.grupPilih.length > 0; onTriggered: root.aksi("editor.group", {ids: root.pilih, on: false}) } } }
                MenuBtn { text: "Timeline"; isi: Menu2 {
                    Action { text: "Tambah atau hapus marker (M)"; onTriggered: root.aksi("editor.marker", {t: root.t}) }
                    Action { text: "Deteksi beat musik"; enabled: !!root.item && root.item.jenis === "audio"; onTriggered: root.aksi("editor.beats", {id: root.sel}) }
                    Action { text: "Hapus semua marker"; onTriggered: root.aksi("editor.clear_markers") }
                    Action { text: "Magnet (snap)"; checkable: true; checked: root.magnet; onTriggered: root.magnet = !root.magnet }
                    Action { text: "Tampilkan seluruh timeline"; onTriggered: lin.pas() } } }
                MenuBtn { text: "Tampilan"; isi: Menu2 {
                    Action { text: "Safe area Shorts dan Reels"; checkable: true; checked: root.areaAman; onTriggered: root.areaAman = !root.areaAman }
                    Action { text: "Tambah guide vertikal"; onTriggered: root.garisBaru(true) }
                    Action { text: "Tambah guide horizontal"; onTriggered: root.garisBaru(false) }
                    Action { text: "Hapus semua guide"; enabled: root.panduan.length > 0; onTriggered: root.aksi("editor.guides", {guides: []}) }
                    Action { text: "Shortcut keyboard (F1)"; onTriggered: pintas.open() } } }
                Item { Layout.fillWidth: true }
                BusyIndicator { running: Store.preparing; visible: running; implicitWidth: 26; implicitHeight: 26; palette.dark: Theme.accent }
                Txt { visible: Store.preparing || (!!Store.job && Store.job.kind === "export"); dim: true; font.pixelSize: 12; text: Store.job && Store.job.kind === "export" ? Store.job.label : "Menyiapkan…" }
                Pilih { implicitWidth: 150; value: root.doc.w + "x" + root.doc.h; opsi: [{id: "1080x1920", name: "9:16 Shorts, Reels"}, {id: "1080x1080", name: "1:1 Kotak"}, {id: "1080x1350", name: "4:5 Feed"}, {id: "1920x1080", name: "16:9 YouTube"}, {id: "1440x1080", name: "4:3 Klasik"}, {id: "1080x1440", name: "3:4 Potret"}, {id: "1920x820", name: "21:9 Sinema"}]; onDipilih: i => { const [w, h] = i.split("x"); root.aksi("editor.canvas", {w: +w, h: +h}) } }
                Btn { flat2: true; ikon: "urung"; tip: "Undo (Ctrl+Z)"; enabled: root.bisaUrung; onClicked: root.aksi("editor.undo") }
                Btn { flat2: true; ikon: "ulang"; tip: "Redo (Ctrl+Shift+Z)"; enabled: root.bisaUlang; onClicked: root.aksi("editor.redo") }
                Btn { text: "Tonton hasil"; tip: "Render cepat dengan transisi dan teks yang sebenarnya"; enabled: root.durasi > 0 && !Store.preparing; onClicked: root.aksi("editor.preview") }
                Btn { id: eks; text: "Ekspor"; primary: true; ikon: "unduh"; enabled: root.durasi > 0 && !Store.job; onClicked: ekspor.popup(eks, 0, eks.height + 4)
                    Menu2 { id: ekspor
                        Action { text: "Video MP4 ke halaman Klip"; onTriggered: root.keluar("") }
                        Action { text: "GIF"; onTriggered: root.keluar("gif") }
                        Action { text: "Audio saja MP3"; onTriggered: root.keluar("mp3") } } }
            }
        }
        // Yang paling sering dipakai, dengan nama. Petunjuknya mengikuti keadaan.
        Rectangle {
            Layout.fillWidth: true; Layout.preferredHeight: 56; color: Theme.panel
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
            RowLayout {
                anchors { fill: parent; leftMargin: 14; rightMargin: 14 }
                spacing: 8
                Bunga { implicitWidth: 34; implicitHeight: 34; Text { anchors.centerIn: parent; text: root.durasi <= 0 ? "1" : !root.sel ? "2" : "3"; color: Theme.diAccent; font.pixelSize: 15; font.weight: Font.Bold } }
                Txt { font.pixelSize: 15; Layout.fillWidth: true; wrapMode: Text.NoWrap; elide: Text.ElideRight
                    text: root.durasi <= 0 ? "Tambahkan videomu dulu" : !root.sel ? "Klik potongan video di timeline bawah" : "Potong, hapus, atau beri teks. Kalau sudah, pencet Ekspor" }
                Btn { visible: root.durasi <= 0; text: "Tambah video"; ikon: "unggah"; primary: true; onClicked: root.pilihMedia() }
                Btn { visible: root.durasi > 0; text: "Potong di sini"; ikon: "gunting"; font.pixelSize: 14; tip: "Membelah video di posisi garis (S)"; onClicked: root.belah() }
                Btn { visible: root.durasi > 0; text: "Hapus"; ikon: "hapus"; font.pixelSize: 14; enabled: root.sel > 0; tip: "Menghapus potongan yang dipilih (Delete)"; onClicked: root.hapus() }
                Btn { visible: root.durasi > 0; text: "Tambah teks"; ikon: "teks"; font.pixelSize: 14; onClicked: root.panel = "Teks" }
                Btn { visible: root.durasi > 0; text: "Buang bagian hening"; ikon: "suara"; font.pixelSize: 14; enabled: !!root.klipVideo; onClicked: root.aksi("editor.silence", {id: root.klipVideo.id}) }
                Btn { visible: root.durasi > 0; text: "Batalkan"; ikon: "urung"; font.pixelSize: 14; enabled: root.bisaUrung; onClicked: root.aksi("editor.undo") }
            }
        }
        SplitView {
            Layout.fillWidth: true; Layout.fillHeight: true
            orientation: Qt.Vertical
            handle: Rectangle { implicitHeight: 5; color: SplitHandle.hovered || SplitHandle.pressed ? Theme.accent : Theme.line }
            RowLayout {
                SplitView.fillHeight: true; SplitView.minimumHeight: 260
                spacing: 0
                Rectangle {
                    Layout.preferredWidth: 72; Layout.fillHeight: true; color: Theme.panel
                    Column {
                        x: 6; y: 8; spacing: 4
                        Repeater {
                            model: [["Media", "gambar"], ["Teks", "teks"], ["Subtitle", "subtitle"], ["Audio", "suara"], ["Overlay", "lapis"], ["Rekam", "kamera"]]
                            delegate: AbstractButton {
                                id: rb
                                required property var modelData
                                width: 60; height: 52; hoverEnabled: true
                                Accessible.name: modelData[0]
                                onClicked: root.panel = root.panel === modelData[0] ? "" : modelData[0]
                                readonly property bool on: root.panel === modelData[0]
                                background: Rectangle { radius: Theme.r; color: rb.on ? Theme.accentSoft : rb.hovered ? Theme.hover : "transparent"; border.width: rb.visualFocus ? 2 : 0; border.color: Theme.accent }
                                Ikon { name: rb.modelData[1]; anchors.horizontalCenter: parent.horizontalCenter; y: 8; color: rb.on ? Theme.accent : Theme.text }
                                Txt { text: rb.modelData[0]; font.pixelSize: 11; dim: !rb.on; anchors.horizontalCenter: parent.horizontalCenter; y: 31 }
                            }
                        }
                    }
                }
                Rectangle { Layout.fillHeight: true; width: 1; color: Theme.line }
                PanelAlat { ed: root; berkas: fd; visible: root.panel !== ""; Layout.preferredWidth: 290; Layout.fillHeight: true }
                Rectangle { visible: root.panel !== ""; Layout.fillHeight: true; width: 1; color: Theme.line }
                ColumnLayout {
                    Layout.fillWidth: true; Layout.fillHeight: true
                    spacing: 0
                    Pratinjau { ed: root; Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 12 }
                    RowLayout {
                        Layout.alignment: Qt.AlignHCenter; Layout.bottomMargin: 6
                        spacing: 2
                        Btn { flat2: true; ikon: "awal"; tip: "Ke awal"; onClicked: root.lompat(0) }
                        Btn { flat2: true; ikon: "kiri"; tip: "Mundur satu frame"; onClicked: root.lompat(root.t - 1 / 30) }
                        Btn { flat2: true; ikon: root.main ? "jeda" : "main"; tip: "Putar (Spasi)"; onClicked: root.putar() }
                        Btn { flat2: true; ikon: "kanan"; tip: "Maju satu frame"; onClicked: root.lompat(root.t + 1 / 30) }
                        Btn { flat2: true; ikon: "akhir"; tip: "Ke akhir"; onClicked: root.lompat(root.durasi) }
                        Txt { text: Theme.jam(root.t) + "." + Math.floor(root.t % 1 * 10); font.pixelSize: 13; Layout.leftMargin: 8; Layout.preferredWidth: 46 }
                        Txt { text: "/ " + Theme.jam(root.durasi); dim: true; font.pixelSize: 13 }
                    }
                }
                Rectangle { Layout.fillHeight: true; width: 1; color: Theme.line }
                Sifat { ed: root; berkas: fd; Layout.preferredWidth: 320; Layout.fillHeight: true }
            }
            ColumnLayout {
                SplitView.preferredHeight: 290; SplitView.minimumHeight: 130
                spacing: 0
                Rectangle {
                    Layout.fillWidth: true; Layout.preferredHeight: 42; color: Theme.panel
                    RowLayout {
                        anchors { fill: parent; leftMargin: 8; rightMargin: 12 }
                        spacing: 2
                        Grup {
                        Btn { kecil: true; ikon: "tangan"; tip: "Select: pilih dan geser (V)"; on: root.alat === "pilih"; onClicked: root.alat = "pilih" }
                        Btn { kecil: true; ikon: "gunting"; tip: "Cut: klik klip untuk memotong (C)"; on: root.gunting; onClicked: root.alat = "gunting" }
                        Btn { kecil: true; text: "Slip"; tip: "Tarik klip untuk mengganti bagian rekaman yang tampil; letaknya tetap (Y)"; on: root.alat === "slip"; onClicked: root.alat = "slip" }
                        Btn { kecil: true; text: "Slide"; tip: "Tarik klip di antara tetangganya; panjang video tetap (U)"; on: root.alat === "slide"; onClicked: root.alat = "slide" }
                        Btn { kecil: true; text: "Roll"; tip: "Tarik sambungan dua klip; panjang video tetap (N)"; on: root.alat === "roll"; onClicked: root.alat = "roll" } }
                        Rectangle { implicitWidth: 1; implicitHeight: 20; color: Theme.line }
                        Btn { flat2: true; kecil: true; ikon: "belah"; tip: "Split di playhead (S)"; onClicked: root.belah() }
                        Btn { flat2: true; kecil: true; ikon: "buangkiri"; tip: "Trim kiri sampai playhead (Q)"; onClicked: root.potongSisi(true) }
                        Btn { flat2: true; kecil: true; ikon: "buangkanan"; tip: "Trim kanan sampai playhead (W)"; onClicked: root.potongSisi(false) }
                        Btn { flat2: true; kecil: true; ikon: "tautan"; tip: root.grupPilih.length ? "Ungroup (Ctrl+Shift+G)" : "Group (Ctrl+G)"; on: root.grupPilih.length > 0; enabled: root.pilih.length > 1 || root.grupPilih.length > 0; onClicked: root.aksi("editor.group", {ids: root.pilih, on: !root.grupPilih.length}) }
                        Btn { flat2: true; kecil: true; ikon: "salin"; tip: "Duplikat (Ctrl+D)"; enabled: root.sel > 0; onClicked: root.aksi("editor.duplicate", {id: root.sel}) }
                        Btn { flat2: true; kecil: true; ikon: "hapus"; tip: "Hapus (Delete)"; enabled: root.sel > 0; onClicked: root.hapus() }
                        Btn { flat2: true; kecil: true; ikon: "bendera"; tip: "Marker (M)"; onClicked: root.aksi("editor.marker", {t: root.t}) }
                        Btn { flat2: true; kecil: true; text: "Magnet"; tip: "Klip nempel ke ujung klip lain, marker, dan playhead"; on: root.magnet; onClicked: root.magnet = !root.magnet }
                        Item { Layout.fillWidth: true }
                        Btn { flat2: true; kecil: true; ikon: "kurang"; tip: "Perkecil"; onClicked: lin.perbesar(1 / 1.4, 100) }
                        Btn { flat2: true; kecil: true; ikon: "tambah"; tip: "Perbesar"; onClicked: lin.perbesar(1.4, 100) }
                        Btn { flat2: true; kecil: true; text: "Pas"; tip: "Tampilkan semua"; onClicked: lin.pas() }
                    }
                }
                Linimasa { id: lin; ed: root; Layout.fillWidth: true; Layout.fillHeight: true }
            }
        }
    }
    function keluar(f) { if (!judul.text.trim()) { judul.forceActiveFocus(); Store.gagal("Isi judul videonya dulu"); return } aksi("editor.export", {title: judul.text.trim(), format: f}) }
    Popup {
        id: pintas
        anchors.centerIn: parent; modal: true; padding: 24
        background: Rectangle { color: Theme.raised; radius: 12; border.color: Theme.line }
        onClosed: root.forceActiveFocus()
        contentItem: ColumnLayout {
            spacing: 14
            Txt { text: "Shortcut keyboard"; bold: true; font.pixelSize: 17 }
            GridLayout {
                columns: 4; columnSpacing: 18; rowSpacing: 7
                Repeater {
                    model: [["Spasi", "Putar atau jeda"], ["Ctrl+Z, Ctrl+Y", "Undo, redo"], ["S", "Split di playhead"], ["Ctrl+C, X, V", "Copy, cut, paste"], ["Q", "Trim kiri sampai playhead"], ["Ctrl+Shift+V", "Paste efek dan style saja"],
                        ["W", "Trim kanan sampai playhead"], ["Ctrl+D", "Duplikat"], ["Delete", "Hapus"], ["Ctrl+A", "Pilih semua"], ["Shift+Delete", "Hapus, sisakan gap"], ["Ctrl+klik", "Tambah ke pilihan"],
                        ["Ctrl+J", "Join potongan"], ["Ctrl+G", "Group"], ["Panah kiri, kanan", "Geser satu frame"], ["Ctrl+Shift+G", "Ungroup"], ["Shift+panah", "Geser satu detik"], ["M", "Marker"],
                        ["Panah atas, bawah", "Ke sambungan sebelum, sesudah"], ["K", "Keyframe"], ["Home, End", "Ke awal, ke akhir"], ["T", "Teks baru"], ["V, C", "Tool Select, Cut"], ["Y, U, N", "Tool Slip, Slide, Roll"], ["Ctrl+roda mouse", "Zoom timeline"], ["Esc", "Lepas pilihan"]]
                        .reduce((a, x) => a.concat(x), [])
                    delegate: Txt { required property string modelData; required property int index; text: modelData; font.pixelSize: 13; bold: index % 2 === 0; dim: index % 2 === 1; Layout.minimumWidth: index % 2 ? 200 : 0; wrapMode: Text.NoWrap }
                }
            }
            Btn { text: "Tutup"; Layout.alignment: Qt.AlignRight; onClicked: pintas.close() }
        }
    }
    Rectangle {
        anchors.fill: parent; visible: root.tonton; color: "#e0000000"; z: 20
        MouseArea { anchors.fill: parent; onClicked: root.tonton = false; onWheel: {} }
        Player { path: root.tonton ? root.jadi || "" : ""; anchors.centerIn: parent; height: Math.min(parent.height - 100, (parent.width - 60) * root.doc.h / root.doc.w); width: height * root.doc.w / root.doc.h; onPathChanged: if (path) Qt.callLater(main) }
        Btn { anchors { right: parent.right; top: parent.top; margins: 20 } text: "Tutup"; ikon: "tutup"; onClicked: root.tonton = false }
    }
}
