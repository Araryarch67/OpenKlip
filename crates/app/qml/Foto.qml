import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import openklip

// Editor foto: alat kiri, kanvas tengah, lapisan dan properti kanan, halaman di bawah.
FocusScope {
    id: root
    property var doc: null
    property var idDesain: null
    property int hal: 0
    property var sel: 0
    property string alat: "pilih"
    property string warnaKuas: "#ff8745"
    property real tebalKuas: 0.012
    property bool garisX: false
    property bool garisY: false
    property real zoom: 1
    property var urung: []
    property var ulang: []
    property bool kotor: false
    property bool mengekspor: false
    readonly property var h: doc ? doc.pages[Math.min(hal, doc.pages.length - 1)] : null
    readonly property var m: h ? h.layers.find(l => l.id === sel) || null : null
    readonly property var ukuran: [
        {id: "1080x1080", name: "Kotak 1:1"}, {id: "1080x1350", name: "Feed 4:5"}, {id: "1080x1920", name: "Story 9:16"}, {id: "1920x1080", name: "Lanskap 16:9"},
        {id: "1280x720", name: "Thumbnail YouTube"}, {id: "1200x630", name: "Facebook, link"}, {id: "1500x500", name: "Header X"}, {id: "2560x1440", name: "Banner YouTube"}, {id: "1000x1500", name: "Pinterest 2:3"}]
    readonly property var tamplat: [
        {n: "Thumbnail heboh", w: 1280, h: 720, bg: "#1b1035", bg2: "#ff3d5a", l: [{type: "shape", shape: "lingkaran", color: "#ffd60a", x: 0.78, y: 0.5, w: 0.34, h: 0.34}, {type: "text", text: "DIA MENANG\nPADAHAL...", size: 0.088, x: 0.34, y: 0.5, w: 0.6, align: "left", stroke: "#000000", color: "#ffffff"}]},
        {n: "Kutipan", w: 1080, h: 1080, bg: "#f3ece2", l: [{type: "text", text: "Kalau capek, istirahat.\nBukan berhenti.", size: 0.082, x: 0.5, y: 0.46, w: 0.8, color: "#1c1714"}, {type: "shape", shape: "garis", color: "#ff8745", x: 0.5, y: 0.66, w: 0.16, h: 0.01}, {type: "text", text: "@namamu", size: 0.032, bold: false, x: 0.5, y: 0.73, w: 0.6, color: "#6d6158"}]},
        {n: "Info 3 poin", w: 1080, h: 1350, bg: "#10231c", l: [{type: "text", text: "3 hal yang jarang dibahas", size: 0.085, x: 0.5, y: 0.17, w: 0.84, align: "left", color: "#e9ffe0"}].concat([0, 1, 2].map(i => ({type: "text", text: (i + 1) + ". Tulis poinmu di sini", size: 0.048, bold: false, x: 0.5, y: 0.42 + i * 0.15, w: 0.84, align: "left", color: "#c9e6bf"})))},
        {n: "Promo", w: 1080, h: 1080, bg: "#d62828", l: [{type: "text", text: "DISKON", size: 0.1, x: 0.5, y: 0.26, w: 0.9, color: "#ffffff"}, {type: "text", text: "50%", size: 0.32, x: 0.5, y: 0.5, w: 0.95, color: "#ffd60a"}, {type: "text", text: "Sampai hari Minggu", size: 0.045, x: 0.5, y: 0.76, w: 0.7, color: "#d62828", box: "#ffffff"}]},
        {n: "Klip baru", w: 1080, h: 1920, bg: "#14100d", bg2: "#5a2208", l: [{type: "text", text: "KLIP BARU", size: 0.13, x: 0.5, y: 0.22, w: 0.95, color: "#ffd60a"}, {type: "shape", shape: "bingkai", color: "#ff8745", x: 0.5, y: 0.5, w: 0.8, h: 0.8}, {type: "text", text: "Tonton di kanalku", size: 0.055, x: 0.5, y: 0.8, w: 0.8, color: "#ffffff"}]}]
    focus: visible
    onVisibleChanged: if (visible) forceActiveFocus()

    function salin(x) { return JSON.parse(JSON.stringify(x)) }
    function idBaru() { return Date.now().toString(36) + Math.random().toString(36).slice(2, 6) }
    function ubah(f) { const d = salin(doc); urung = urung.concat([JSON.stringify(doc)]).slice(-80); ulang = []; const r = f(d, d.pages[hal]); doc = d; kotor = true; return r }
    function mundur() { if (!urung.length) return; ulang = ulang.concat([JSON.stringify(doc)]); doc = JSON.parse(urung[urung.length - 1]); urung = urung.slice(0, -1); hal = Math.min(hal, doc.pages.length - 1); kotor = true }
    function maju() { if (!ulang.length) return; urung = urung.concat([JSON.stringify(doc)]); doc = JSON.parse(ulang[ulang.length - 1]); ulang = ulang.slice(0, -1); hal = Math.min(hal, doc.pages.length - 1); kotor = true }
    function set(id, p) { ubah((d, h) => Object.assign(h.layers.find(l => l.id === id), p)) }
    function atur(k, v) { ubah((d, h) => { const l = h.layers.find(l => l.id === sel); l.adj = Object.assign({}, l.adj || {}); l.adj[k] = v }) }
    function mulai(w, h, t) { doc = {w: w, h: h, pages: [{bg: t ? t.bg : "#ffffff", bg2: t ? t.bg2 : undefined, layers: t ? t.l.map(l => Object.assign({id: idBaru()}, l)) : []}]}; bersih(null, t ? t.n : "") }
    function bersih(id, judul2) { idDesain = id; hal = 0; sel = 0; urung = []; ulang = []; kotor = false; zoom = 1; judul.text = judul2 }
    function tambah(l) { const i = idBaru(); ubah((d, h) => h.layers.push(Object.assign({id: i, x: 0.5, y: 0.5}, l))); sel = i; alat = "pilih" }
    function tambahFoto(p, baru) {
        Store.ask("photo.process", {src: p, max: 2400}, r => {
            if (!doc || baru) { doc = {w: r.w, h: r.h, pages: [{bg: "#ffffff", layers: []}]}; bersih(null, p.split(/[\/\\]/).pop().replace(/\.[^.]*$/, "")); tambah({type: "image", src: p, w: 1, h: r.h / r.w}); urung = []; return }
            const w = Math.min(0.7, 0.7 * doc.h / doc.w * r.w / r.h); tambah({type: "image", src: p, w: w, h: w * r.h / r.w})
        })
    }
    function buka(i) { const r = Store.call("photo.open", {id: i}); if (r) { doc = r.doc; bersih(r.template ? null : i, r.template ? "" : r.title) } }
    function simpan(tpl) { kecil.grabToImage(g => { const p = Store.call("photo.temp") + "/kecil-" + idBaru() + ".png"; g.saveToFile(p); const r = Store.call("photo.save", {id: tpl ? null : idDesain, title: judul.text, doc: doc, thumb: p, template: !!tpl}); if (r) { if (!tpl) { idDesain = r.id; kotor = false } Store.toast = {kind: "ok", text: tpl ? "Tersimpan sebagai templat" : "Desain disimpan"} } }, Qt.size(320, 320 * doc.h / doc.w)) }
    function hapus() { if (m && !m.lock) { ubah((d, h) => h.layers = h.layers.filter(l => l.id !== sel)); sel = 0 } }
    function gandakan() { if (!m) return; const b = Object.assign(salin(m), {id: idBaru(), x: m.x + 0.03, y: m.y + 0.03}); ubah((d, h) => h.layers.push(b)); sel = b.id }
    function urutan(id, n) { ubah((d, h) => { const i = h.layers.findIndex(l => l.id === id), j = Math.max(0, Math.min(h.layers.length - 1, i + n)); h.layers.splice(j, 0, h.layers.splice(i, 1)[0]) }) }

    Keys.onPressed: e => {
        if (!doc) return
        const c = e.modifiers & Qt.ControlModifier, s = e.modifiers & Qt.ShiftModifier, n = s ? 0.02 : 0.002
        let ok = true
        if (c && e.key === Qt.Key_Z) s ? maju() : mundur()
        else if (c && e.key === Qt.Key_Y) maju()
        else if (c && e.key === Qt.Key_D) gandakan()
        else if (c && e.key === Qt.Key_S) simpan()
        else if (e.key === Qt.Key_Delete || e.key === Qt.Key_Backspace) hapus()
        else if (e.key === Qt.Key_Escape) { sel = 0; alat = "pilih" }
        else if (m && !m.lock && e.key === Qt.Key_Left) set(sel, {x: m.x - n})
        else if (m && !m.lock && e.key === Qt.Key_Right) set(sel, {x: m.x + n})
        else if (m && !m.lock && e.key === Qt.Key_Up) set(sel, {y: m.y - n})
        else if (m && !m.lock && e.key === Qt.Key_Down) set(sel, {y: m.y + n})
        else ok = false
        e.accepted = ok
    }
    DropArea { anchors.fill: parent; keys: ["text/uri-list"]; onDropped: d => { for (const u of d.urls) root.tambahFoto(Store.call("file.path", {path: u.toString()})) } }
    PilihBerkas { id: fd; jenis: "foto"; property string guna; onDipilih: p => { if (guna === "ganti") root.set(root.sel, {src: p}); else root.tambahFoto(p, guna === "baru") } }

    // ---------- ekspor ----------
    property int eHal: -1
    property var eBerkas: []
    property var eSelesai: null
    function gambarSemua(cb) { if (mengekspor) return; mengekspor = true; eBerkas = []; eSelesai = cb; eHal = 0; tunggu.n = 0; tunggu.start() }
    Item {
        width: 1; height: 1; clip: true; z: -5
        Loader { active: root.eHal >= 0; sourceComponent: HalamanFoto { hal: root.doc.pages[root.eHal] || {layers: []}; pw: root.doc.w; ph: root.doc.h } id: el }
    }
    Timer {
        id: tunggu; interval: 60; property int n: 0
        onTriggered: {
            // Satu putaran ekstra supaya tekstur sempat naik ke GPU sebelum difoto.
            if (!el.item || (!el.item.siap && n < 300)) { n++; start(); return }
            if (n < 1000) { n = 1000; start(); return }
            el.item.grabToImage(g => {
                const p = Store.call("photo.temp") + "/" + root.idBaru() + "-" + (root.eHal + 1) + ".png"
                g.saveToFile(p); root.eBerkas = root.eBerkas.concat([p])
                if (root.eHal + 1 < root.doc.pages.length) { root.eHal++; n = 0; start() } else { root.eHal = -1; root.mengekspor = false; root.eSelesai(root.eBerkas) }
            }, Qt.size(root.doc.w, root.doc.h))
        }
    }
    function ekspor(f) { gambarSemua(l => Store.call("photo.export", {pages: l, title: judul.text || "desain", format: f, delay: 1.5})) }

    // ---------- layar awal ----------
    Laman {
        anchors.fill: parent; visible: !root.doc
        judul: "Editor foto"; info: "Thumbnail, carousel, poster, dan sunting foto"
        aksi: [ Btn { text: "Kembali"; ikon: "kiri"; onClicked: Store.page = Store.asal }, Btn { text: "Buka foto"; primary: true; ikon: "unggah"; onClicked: { fd.guna = "baru"; fd.open() } } ]
        Txt { text: "Canvas kosong"; bold: true }
        Flow { Layout.fillWidth: true; spacing: 8; Repeater { model: root.ukuran; delegate: Btn { required property var modelData; text: modelData.name + "  " + modelData.id.replace("x", "×"); onClicked: { const [w, h] = modelData.id.split("x"); root.mulai(+w, +h) } } } }
        Txt { text: "Templat"; bold: true; Layout.topMargin: 10 }
        Flow {
            Layout.fillWidth: true; spacing: 14
            Repeater {
                model: root.tamplat
                delegate: Item {
                    required property var modelData
                    width: 200 * modelData.w / modelData.h + 0; height: 230
                    HalamanFoto { hal: ({bg: modelData.bg, bg2: modelData.bg2, layers: modelData.l.map((l, i) => Object.assign({id: i}, l))}); pw: modelData.w; ph: modelData.h; transformOrigin: Item.TopLeft; scale: 200 / modelData.h }
                    Txt { y: 206; text: modelData.n; font.pixelSize: 13 }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.mulai(modelData.w, modelData.h, modelData) }
                }
            }
        }
        Txt { visible: Store.designs.length > 0; text: "Desainmu"; bold: true; Layout.topMargin: 10 }
        Flow {
            Layout.fillWidth: true; spacing: 14
            Repeater {
                model: Store.designs
                delegate: Item {
                    id: ds
                    required property var modelData
                    property bool yakin: false
                    width: 170; height: 200
                    Rectangle { width: 170; height: 150; radius: Theme.r; color: Theme.panel; border.color: Theme.line; Image { anchors { fill: parent; margins: 6 } source: Theme.url(ds.modelData.thumb); fillMode: Image.PreserveAspectFit; cache: false; asynchronous: true }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.buka(ds.modelData.id) } }
                    Txt { y: 158; width: 130; text: ds.modelData.title + (ds.modelData.template ? " (templat)" : ""); font.pixelSize: 13; elide: Text.ElideRight; wrapMode: Text.NoWrap }
                    Btn { flat2: true; ikon: "hapus"; danger: ds.yakin; tip: ds.yakin ? "Klik lagi untuk menghapus permanen" : "Hapus"; anchors { right: parent.right; top: parent.top; topMargin: 152 } onClicked: if (ds.yakin) Store.call("photo.delete", {id: ds.modelData.id}); else ds.yakin = true }
                }
            }
        }
    }

    // ---------- editor ----------
    ColumnLayout {
        anchors.fill: parent; visible: !!root.doc; spacing: 0
        Rectangle {
            Layout.fillWidth: true; Layout.preferredHeight: 50; color: Theme.panel
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
            RowLayout {
                anchors { fill: parent; leftMargin: 8; rightMargin: 10 } spacing: 6
                Btn { id: bk; property bool yakin: false; flat2: true; ikon: "kiri"; text: yakin && root.kotor ? "Buang perubahan?" : ""; danger: yakin && root.kotor; tip: "Kembali"; onClicked: if (root.kotor && !yakin) yakin = true; else { yakin = false; root.doc = null } }
                TextField { id: judul; Layout.preferredWidth: 220; placeholderText: "Nama desain"; placeholderTextColor: Theme.faint; color: Theme.text; font.pixelSize: 15; font.weight: Font.DemiBold; selectByMouse: true; onAccepted: root.forceActiveFocus()
                    background: Rectangle { radius: 6; color: judul.activeFocus || judul.hovered ? Theme.bg : "transparent"; border.color: judul.activeFocus ? Theme.accent : "transparent" } }
                Pilih { implicitWidth: 180; value: root.doc ? root.doc.w + "x" + root.doc.h : ""; opsi: root.doc && !root.ukuran.some(u => u.id === root.doc.w + "x" + root.doc.h) ? [{id: root.doc.w + "x" + root.doc.h, name: root.doc.w + " × " + root.doc.h}].concat(root.ukuran) : root.ukuran; onDipilih: i => { const [w, h2] = i.split("x"); root.ubah(d => { d.w = +w; d.h = +h2 }) } }
                Item { Layout.fillWidth: true }
                Txt { visible: root.mengekspor || Store.preparing; text: "Menyiapkan…"; dim: true; font.pixelSize: 12 }
                Btn { flat2: true; ikon: "urung"; tip: "Urungkan (Ctrl+Z)"; enabled: root.urung.length > 0; onClicked: root.mundur() }
                Btn { flat2: true; ikon: "ulang"; tip: "Ulangi (Ctrl+Shift+Z)"; enabled: root.ulang.length > 0; onClicked: root.maju() }
                Btn { text: "Simpan"; tip: "Ctrl+S"; onClicked: root.simpan() }
                Btn { text: "Jadikan templat"; onClicked: root.simpan(true) }
                Btn { text: "Pakai di post"; ikon: "pena"; enabled: !root.mengekspor; onClicked: root.gambarSemua(l => Store.tulis({files: l})) }
                Btn { id: ek; text: "Ekspor"; primary: true; ikon: "unduh"; enabled: !root.mengekspor; onClicked: pe.open()
                    Popup { id: pe; y: ek.height + 4; x: ek.width - width; padding: 6; background: Rectangle { color: Theme.raised; radius: Theme.r; border.color: Theme.line }
                        Column { spacing: 2; Repeater { model: [["png", "PNG"], ["jpg", "JPG"], ["webp", "WebP"], ["pdf", "PDF semua halaman"], ["gif", "GIF bergantian"], ["mp4", "Video slide MP4"]]; delegate: Btn { required property var modelData; flat2: true; width: 190; text: modelData[1]; onClicked: { pe.close(); root.ekspor(modelData[0]) } } } } } }
            }
        }
        RowLayout {
            Layout.fillWidth: true; Layout.fillHeight: true; spacing: 0
            Rectangle {
                Layout.preferredWidth: 52; Layout.fillHeight: true; color: Theme.panel
                Column {
                    x: 8; y: 10; spacing: 6
                    Btn { flat2: true; ikon: "tangan"; tip: "Pilih dan geser"; on: root.alat === "pilih"; onClicked: root.alat = "pilih" }
                    Btn { flat2: true; ikon: "gambar"; tip: "Tambah foto"; onClicked: { fd.guna = ""; fd.open() } }
                    Btn { flat2: true; ikon: "teks"; tip: "Tambah teks"; onClicked: root.tambah({type: "text", text: "Teks baru", size: 0.08, w: 0.8, color: root.h && root.h.bg === "#ffffff" ? "#14100d" : "#ffffff"}) }
                    Btn { id: bb; flat2: true; ikon: "bentuk"; tip: "Tambah bentuk"; onClicked: pb.open()
                        Popup { id: pb; x: 44; padding: 8; background: Rectangle { color: Theme.raised; radius: Theme.r; border.color: Theme.line }
                            Grid { columns: 2; spacing: 4; Repeater { model: Store.catalog.shapes; delegate: Btn { required property var modelData; flat2: true; width: 130; text: modelData.name; onClicked: { pb.close(); const w = 0.35; root.tambah({type: "shape", shape: modelData.id, color: "#ff8745", w: w, h: w / modelData.aspect}) } } } } } }
                    Btn { flat2: true; ikon: "kuas"; tip: "Kuas"; on: root.alat === "kuas"; onClicked: root.alat = "kuas" }
                    Btn { flat2: true; ikon: "efek"; tip: "Hapus objek: kuas bagian foto yang mau dihilangkan"; enabled: !!root.m && root.m.type === "image"; on: root.alat === "hapus"; onClicked: root.alat = "hapus" }
                }
            }
            Rectangle { Layout.fillHeight: true; width: 1; color: Theme.line }
            ColumnLayout {
                Layout.fillWidth: true; Layout.fillHeight: true; spacing: 0
                Item {
                    id: area
                    Layout.fillWidth: true; Layout.fillHeight: true; clip: true
                    readonly property real k: root.doc ? Math.min((width - 80) / root.doc.w, (height - 80) / root.doc.h) * root.zoom : 1
                    property real gx: 0
                    property real gy: 0
                    TapHandler { onTapped: root.sel = 0 }
                    WheelHandler { acceptedModifiers: Qt.ControlModifier; onWheel: e => root.zoom = Math.max(0.2, Math.min(8, root.zoom * (e.angleDelta.y > 0 ? 1.15 : 1 / 1.15))) }
                    WheelHandler { acceptedModifiers: Qt.NoModifier; onWheel: e => { area.gx += e.angleDelta.x / 2; area.gy += e.angleDelta.y / 2 } }
                    Rectangle { anchors.centerIn: kv; width: kv.width * area.k; height: kv.height * area.k; color: "transparent"; border.color: Theme.line }
                    HalamanFoto {
                        id: kv
                        visible: !!root.doc
                        hal: root.h || {layers: []}; pw: root.doc ? root.doc.w : 10; ph: root.doc ? root.doc.h : 10
                        x: (area.width - width) / 2 + (root.zoom > 1 ? area.gx : 0); y: (area.height - height) / 2 + (root.zoom > 1 ? area.gy : 0)
                        scale: area.k
                        pegangan: Item {
                            id: pg
                            property var m: ({id: -1})
                            property var w
                            GeserItem { id: gi; ed: root; m: pg.m; k: area.k; enabled: root.alat === "pilih" && (!pg.m.lock || true); aktif: !pg.m.lock
                                onDxChanged: if (pg.w) pg.w.dx = dx; onDyChanged: if (pg.w) pg.w.dy = dy
                                onSelesai: (dx, dy) => root.set(pg.m.id, {x: pg.m.x + dx / root.doc.w, y: pg.m.y + dy / root.doc.h}) }
                            Bingkai { ed: root; m: pg.m; k: area.k; visible: root.sel === pg.m.id && root.alat === "pilih"; ubahUkuran: !pg.m.lock
                                onUkuran: f => root.set(pg.m.id, pg.m.type === "text" ? {size: pg.m.size * f, w: pg.m.w * f} : pg.m.type === "draw" ? {w: pg.m.w * f, h: pg.m.h * f, size: pg.m.size * f} : {w: pg.m.w * f, h: pg.m.h * f}); onPutar: a => root.set(pg.m.id, {rot: a}) }
                            MouseArea {
                                // Titik kuas dipetakan balik ke foto asli sebelum potong, putar, dan balik.
                                id: hp
                                anchors.fill: parent; enabled: root.alat === "hapus" && root.sel === pg.m.id; visible: enabled; preventStealing: true; cursorShape: Qt.CrossCursor
                                property var titik: []
                                readonly property real jari: root.tebalKuas * (root.doc ? root.doc.w : 1) * 1.6
                                function balik(px, py) {
                                    const lf = pg.w.lf, iw = lf.asli.width, ih = lf.asli.height; if (!iw) return null
                                    const s = pg.m.fit === "contain" ? Math.min(width / iw, height / ih) : Math.max(width / iw, height / ih)
                                    let u = (px - width / 2) / (iw * s) + 0.5, v = (py - height / 2) / (ih * s) + 0.5
                                    const a = pg.m.adj || {}, c = a.crop || [0, 0, 0, 0], r = a.rotate || 0
                                    if (a.flip_h) u = 1 - u; if (a.flip_v) v = 1 - v
                                    if (r === 90) [u, v] = [v, 1 - u]; else if (r === 180) [u, v] = [1 - u, 1 - v]; else if (r === 270) [u, v] = [1 - v, u]
                                    const cw = r % 180 ? ih : iw, ch = r % 180 ? iw : ih, ow = cw / (1 - c[0] - c[2]), oh = ch / (1 - c[1] - c[3])
                                    return [c[0] + u * (1 - c[0] - c[2]), (c[1] + v * (1 - c[1] - c[3])) * oh / ow, jari / s / ow]
                                }
                                onPressed: e => titik = [[e.x, e.y]]
                                onPositionChanged: e => { const l = titik[titik.length - 1]; if (Math.hypot(e.x - l[0], e.y - l[1]) > jari / 2) titik = titik.concat([[e.x, e.y]]) }
                                onReleased: { const b = titik.map(p => balik(p[0], p[1])).filter(x => x); titik = []; if (b.length) root.atur("erase", ((pg.m.adj || {}).erase || []).concat(b)) }
                                Repeater { model: hp.titik; delegate: Rectangle { required property var modelData; width: hp.jari * 2; height: width; radius: width / 2; x: modelData[0] - width / 2; y: modelData[1] - width / 2; color: "#80ff3b30" } }
                            }
                        }
                        Rectangle { visible: root.garisX; x: parent.width / 2 - 1; width: 2 / area.k; height: parent.height; color: Theme.accent }
                        Rectangle { visible: root.garisY; y: parent.height / 2 - 1; height: 2 / area.k; width: parent.width; color: Theme.accent }
                        MouseArea {
                            anchors.fill: parent; enabled: root.alat === "kuas"; visible: enabled; cursorShape: Qt.CrossCursor; preventStealing: true
                            property var g: []
                            onPressed: e => g = [[e.x / width, e.y / height]]
                            onPositionChanged: e => g = g.concat([[e.x / width, e.y / height]])
                            onReleased: {
                                const garis = g; g = []
                                // Goresan beruntun digabung dalam satu lapisan.
                                const l = root.m && root.m.type === "draw" && root.m.color === root.warnaKuas && root.m.size === root.tebalKuas && root.m.x === 0.5 && root.m.y === 0.5 && root.m.w === 1 && !root.m.rot ? root.m : null
                                if (l) root.set(l.id, {pts: l.pts.concat([garis])})
                                else { root.tambah({type: "draw", pts: [garis], color: root.warnaKuas, size: root.tebalKuas, w: 1, h: root.doc.h / root.doc.w}); root.alat = "kuas" }
                            }
                            LapisFoto { visible: parent.g.length > 0; hw: root.doc ? root.doc.w : 1; m: ({type: "draw", pts: [parent.g], color: root.warnaKuas, size: root.tebalKuas, w: 1, h: root.doc ? root.doc.h / root.doc.w : 1}) }
                        }
                    }
                    Row { anchors { right: parent.right; bottom: parent.bottom; margins: 14 } spacing: 4
                        Btn { ikon: "kurang"; tip: "Perkecil"; onClicked: root.zoom = Math.max(0.2, root.zoom / 1.25) }
                        Btn { text: Math.round(area.k * 100) + "%"; tip: "Pas ke layar"; onClicked: { root.zoom = 1; area.gx = area.gy = 0 } }
                        Btn { ikon: "tambah"; tip: "Perbesar"; onClicked: root.zoom = Math.min(8, root.zoom * 1.25) } }
                }
                Rectangle {
                    Layout.fillWidth: true; Layout.preferredHeight: 104; color: Theme.panel
                    Rectangle { width: parent.width; height: 1; color: Theme.line }
                    RowLayout {
                        anchors { fill: parent; margins: 10 } spacing: 10
                        ListView {
                            Layout.fillHeight: true; Layout.preferredWidth: Math.min(contentWidth, parent.width - 270); orientation: ListView.Horizontal; spacing: 8; clip: true
                            model: root.doc ? root.doc.pages.length : 0
                            delegate: Rectangle {
                                id: pj
                                required property int index
                                readonly property var modelData: root.doc && root.doc.pages[index] || {layers: []}
                                height: 84; width: root.doc ? 84 * root.doc.w / root.doc.h : 84; color: "transparent"; border { width: 2; color: index === root.hal ? Theme.accent : Theme.line }
                                HalamanFoto { x: 2; y: 2; hal: pj.modelData; pw: root.doc ? root.doc.w : 10; ph: root.doc ? root.doc.h : 10; transformOrigin: Item.TopLeft; scale: 80 / ph }
                                MouseArea { anchors.fill: parent; onClicked: { root.hal = pj.index; root.sel = 0 } }
                            }
                        }
                        Btn { ikon: "tambah"; tip: "Halaman baru"; onClicked: { root.ubah(d => d.pages.splice(root.hal + 1, 0, {bg: root.h.bg, bg2: root.h.bg2, layers: []})); root.hal++; root.sel = 0 } }
                        Btn { ikon: "salin"; tip: "Gandakan halaman"; onClicked: { root.ubah(d => { const p = root.salin(root.h); p.layers.forEach(l => l.id = root.idBaru()); d.pages.splice(root.hal + 1, 0, p) }); root.hal++ } }
                        Btn { ikon: "kiri"; tip: "Pindah ke kiri"; enabled: root.hal > 0; onClicked: { root.ubah(d => d.pages.splice(root.hal - 1, 0, d.pages.splice(root.hal, 1)[0])); root.hal-- } }
                        Btn { ikon: "kanan"; tip: "Pindah ke kanan"; enabled: !!root.doc && root.hal < root.doc.pages.length - 1; onClicked: { root.ubah(d => d.pages.splice(root.hal + 1, 0, d.pages.splice(root.hal, 1)[0])); root.hal++ } }
                        Btn { ikon: "hapus"; tip: "Hapus halaman"; enabled: !!root.doc && root.doc.pages.length > 1; onClicked: { const i = root.hal; root.hal = Math.max(0, i - 1); root.ubah(d => d.pages.splice(i, 1)); root.sel = 0 } }
                        Item { Layout.fillWidth: true }
                    }
                }
            }
            Rectangle { Layout.fillHeight: true; width: 1; color: Theme.line }
            SifatFoto { ed: root; berkas: fd; Layout.preferredWidth: 320; Layout.fillHeight: true }
        }
    }
    HalamanFoto { id: kecil; z: -6; visible: !!root.doc; hal: root.doc ? root.doc.pages[0] : {layers: []}; pw: root.doc ? root.doc.w : 10; ph: root.doc ? root.doc.h : 10; transformOrigin: Item.TopLeft; scale: 0.01 }
}
