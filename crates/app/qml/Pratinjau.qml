import QtQuick
import QtQuick.Effects
import openklip

// Kanvas video: klip utama, lapisan, dan teks bisa dipilih serta digeser langsung.
Item {
    id: root
    property var ed
    readonly property var doc: ed.doc
    readonly property var hampa: ({id: -1, src: "", start: -9, dur: 0.01, inp: 0, src_dur: 1, x: 0, y: 0, w: 0.1, aspect: 1, opacity: 0, rotation: 0, gain_db: 0, zoom: 1, look: "", text: "", size: 20, color: "#fff"})
    readonly property real k: Math.min(width / doc.w, height / doc.h)
    clip: true
    // Suara dicampur mesin yang sama dengan render. Selama campurannya disiapkan, suara mentah tiap klip yang terdengar.
    readonly property string campuran: { ed.rev; return doc.video.length || doc.audio.length ? Store.coba("editor.mix", {}) || "" : "" }
    readonly property bool tercampur: campuran !== "" && mx.siap
    MediaKlip { id: mx; gambar: false; path: root.campuran; mulai: 0; dur: root.ed.durasi; t: root.ed.t; jalan: root.ed.main }
    // Topeng digambar mesin yang sama dengan render, jadi pratinjau dan hasil cocok.
    component Topeng: Item {
        property var item
        property bool aktif
        readonly property string berkas: { root.ed.rev; return aktif && item.id > 0 ? Store.coba("editor.mask", {id: item.id}) || "" : "" }
        anchors.fill: parent; visible: false; layer.enabled: aktif
        Image { anchors.fill: parent; source: Theme.url(parent.berkas); smooth: true }
    }
    TapHandler { onTapped: root.ed.sel = 0 }
    Rectangle {
        id: kanvas
        width: root.doc.w; height: root.doc.h
        anchors.centerIn: parent
        scale: root.k
        color: "black"
        clip: true
        Item {
        id: lapisVideo
        parent: t0
        anchors.fill: parent
        Repeater {
            model: root.doc.video.length
            delegate: Loader {
                id: vl
                required property int index; readonly property var modelData: root.doc.video[index] || root.hampa
                readonly property var m: modelData
                anchors.fill: parent
                active: root.ed.t > m.start - 1.2 && root.ed.t < m.start + m.dur + 0.2 && !!m.src
                visible: root.ed.t >= m.start && root.ed.t < m.start + m.dur && !root.ed.trek.video.hide
                sourceComponent: Item {
                    id: vp
                    readonly property var q: root.ed.pose(vl.m, root.ed.t)
                    readonly property var qa: root.ed.tampil(vl.m, root.ed.t)
                    width: root.doc.w; height: root.doc.h
                    x: (qa.x - 0.5) * width + gv.dx; y: (qa.y - 0.5) * height + gv.dy
                    scale: qa.s; rotation: qa.r; opacity: qa.o / 100
                    Topeng { id: tv; item: vl.m; aktif: !!vl.m.cut }
                    Item {
                    id: vi
                    anchors.fill: parent
                    layer.enabled: !!vl.m.cut
                    layer.effect: MultiEffect { maskEnabled: true; maskSource: tv; maskThresholdMin: 0.5; maskSpreadAtMin: 1 }
                    // Klip berefek memakai hasil olahan; selama belum siap tampil sumber aslinya.
                    readonly property string olah: { root.ed.rev; return vl.m.fx ? Store.coba("editor.baked", {id: vl.m.id}) || "" : "" }
                    readonly property bool pakai: olah !== "" && olah !== vl.m.src
                    MediaKlip {
                        id: mk
                        anchors.fill: parent
                        path: vi.pakai ? vi.olah : vl.m.src
                        mulai: vl.m.start; dur: vl.m.dur; inp: vi.pakai ? 0 : vl.m.inp; t: root.ed.t; jalan: root.ed.main
                        volume: root.tercampur || vl.m.muted || root.ed.bisu("video") ? 0 : Math.pow(10, vl.m.gain_db / 20)
                        gambar: true
                        keluaran.visible: false
                    }
                    readonly property size vs: mk.keluaran.sourceRect.width > 0 ? Qt.size(mk.keluaran.sourceRect.width, mk.keluaran.sourceRect.height) : Qt.size(16, 9)
                    readonly property bool datar: width > height
                    readonly property real pas: Math.min(width / vs.width, height / vs.height)
                    readonly property real penuh: Math.max(width / vs.width, height / vs.height)
                    readonly property real zoom: Math.min(pas * vl.m.zoom, Math.max(penuh, pas * Math.max(vl.m.zoom - 0.6, 1)))
                    readonly property rect isiGambar: mk.keluaran.contentRect.width > 0 ? mk.keluaran.contentRect : Qt.rect(0, 0, 0, 0)
                    // Warna lanjutan dipasang langsung di sini, jadi tidak menunggu olahan.
                    Berwarna { id: wr; item: vl.m; grade: vl.m.fx ? vl.m.fx.grade : null; width: vi.isiGambar.width; height: vi.isiGambar.height
                        asal: aktif ? mk.keluaran : null; potongan: vi.isiGambar }
                    readonly property Item sumberGambar: wr.aktif ? wr : mk.keluaran
                    ShaderEffectSource { id: tekstur; sourceItem: vi.sumberGambar; hideSource: true; live: true; visible: false
                        sourceRect: wr.aktif ? Qt.rect(0, 0, wr.width, wr.height) : vi.isiGambar }
                    MultiEffect {
                        visible: vl.m.look !== "cover"
                        source: tekstur
                        width: vi.vs.width * vi.penuh * 1.1; height: vi.vs.height * vi.penuh * 1.1
                        anchors.centerIn: parent
                        blurEnabled: true; blur: 1; blurMax: 64; autoPaddingEnabled: false
                    }
                    ShaderEffectSource {
                        visible: vl.m.look === "framed" || vl.m.look === "cover"
                        sourceItem: vi.sumberGambar; live: true
                        sourceRect: tekstur.sourceRect
                        width: vi.vs.width * (vl.m.look === "cover" ? vi.penuh : vi.zoom); height: vi.vs.height * (vl.m.look === "cover" ? vi.penuh : vi.zoom)
                        anchors.centerIn: parent
                    }
                    // Wajah di atas, gameplay di bawah; hitungannya sama dengan mesin render.
                    component Petak: ShaderEffectSource {
                        property var kotak: [0, 0, 1, 1]
                        // Kamera wajah yang tidak boleh ikut tampil di petak gameplay.
                        property var hindar: null
                        function tepi(x) { if (!hindar) return x; const a = hindar[0] * sr.width, b = (hindar[0] + hindar[2]) * sr.width; return (a + b) / 2 > sr.width / 2 ? Math.min(x, a - pw) : Math.max(x, b) }
                        readonly property rect sr: tekstur.sourceRect
                        readonly property real rasio: width / height
                        readonly property real w0: Math.max(kotak[2] * sr.width, kotak[3] * sr.height * rasio)
                        readonly property real k: Math.min(1, sr.width / w0, sr.height / (w0 / rasio))
                        readonly property real pw: w0 * k
                        readonly property real ph: pw / rasio
                        visible: vl.m.look === "stacked" && sr.width > 0
                        sourceItem: vi.sumberGambar; live: true; width: parent.width
                        sourceRect: Qt.rect(sr.x + Math.max(0, Math.min(sr.width - pw, tepi((kotak[0] + kotak[2] / 2) * sr.width - pw / 2))), sr.y + Math.max(0, Math.min(sr.height - ph, (kotak[1] + kotak[3] / 2) * sr.height - ph / 2)), pw, ph)
                    }
                    Petak { x: vi.datar ? parent.width - width : 0; y: vi.datar ? 0 : parent.height * 0.12; width: vi.datar ? parent.width * 0.34 : parent.width; height: parent.height * (vi.datar ? 1 : 0.34); kotak: vl.m.cam || [0, 0, 1, 1] }
                    Petak { y: vi.datar ? 0 : parent.height * 0.46; width: vi.datar ? parent.width * 0.66 - 8 : parent.width; height: parent.height * (vi.datar ? 1 : 0.54); hindar: vi.datar ? vl.m.cam : null; readonly property real dekat: 1 / Math.max(1, vl.m.zoom); kotak: [0.495, 0.5 - dekat / 2, 0.01, dekat] }
                    Rectangle { visible: vl.m.fx !== undefined && vi.olah === ""; width: ol.implicitWidth + 40; height: 60; radius: 30; color: "#b0000000"; anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 40 }
                        Text { id: ol; anchors.centerIn: parent; text: "Menerapkan efek…"; color: "white"; font.pixelSize: 30 } }
                    }
                    Bingkai { ed: root.ed; m: vl.m; k: root.k * vp.scale; onUkuran: f => root.ed.set(vl.m.id, {pose: {s: Math.max(0.05, vp.q.s * f)}}); onPutar: a => root.ed.set(vl.m.id, {pose: {r: root.ed.sudutDekat(vl.m, a > 180 ? a - 360 : a)}}) }
                    // Klik pertama memilih, geseran berikutnya baru memindahkan.
                    GeserItem { id: gv; ed: root.ed; m: ({id: vl.m.id, x: vp.q.x, y: vp.q.y}); k: root.k; aktif: root.ed.sel === vl.m.id; onSelesai: (dx, dy) => root.ed.set(vl.m.id, {pose: {x: vp.q.x + dx / root.doc.w, y: vp.q.y + dy / root.doc.h}}) }
                }
            }
        }
        }
        // Tiap overlay dengan blend mode membuka tumpukan baru; semua yang ada di tumpukan sebelumnya menjadi latarnya.
        component Tumpuk: Item { anchors.fill: parent }
        readonly property var tumpuk: [t0, t1, t2, t3, t4, t5, t6]
        Tumpuk { id: t6; Tumpuk { id: t5; Tumpuk { id: t4; Tumpuk { id: t3; Tumpuk { id: t2; Tumpuk { id: t1; Tumpuk { id: t0 } } } } } } }
        Repeater {
            model: root.doc.overlay.length
            delegate: Item {
                id: ov
                required property int index; readonly property var modelData: root.doc.overlay[index] || root.hampa
                readonly property var m: modelData
                readonly property int lapis: Math.min(6, root.doc.overlay.filter((o, i) => i <= index && (o.blend || o.adjust)).length)
                Component.onCompleted: parent = Qt.binding(() => kanvas.tumpuk[lapis])
                z: index + 1
                readonly property real u: root.ed.t - m.start
                readonly property bool berkunci: !!m.keys && m.keys.length > 0
                readonly property var q: root.ed.pose(m, root.ed.t)
                readonly property var qa: root.ed.tampil(m, root.ed.t)
                readonly property var ke: berkunci ? null : m.to
                readonly property real p: ke ? Math.max(0, Math.min(1, u / m.dur)) : 0
                readonly property real w1: Math.max(0.0001, (q.s + (ke ? (ke[2] - q.s) * p : 0)) * (q.s > 0 ? qa.s / q.s : 1))
                readonly property real e: Math.min(0.35, m.dur / 3)
                visible: u >= 0 && u < m.dur && !root.ed.trek.overlay.hide
                readonly property var cr: m.crop || [0, 0, 0, 0]
                readonly property real cw: Math.max(0.05, 1 - cr[0] - cr[2])
                readonly property real ch: Math.max(0.05, 1 - cr[1] - cr[3])
                width: w1 * root.doc.w; height: width / (m.aspect * cw / ch)
                x: (qa.x + (ke ? (ke[0] - q.x) * p : 0)) * root.doc.w - width / 2 + geser.dx
                y: (qa.y + (ke ? (ke[1] - q.y) * p : 0)) * root.doc.h - height / 2 + geser.dy + (m.anim === "slide" && !berkunci && !m.anims ? root.doc.h * 0.06 * Math.pow(1 - Math.min(1, Math.max(0, u / e)), 3) : 0)
                rotation: qa.r
                opacity: qa.o / 100 * (m.anim ? Math.min(1, Math.max(0, Math.min(u / e, (m.dur - u) / e))) : 1)
                Item {
                    id: sumber
                    anchors.fill: parent
                    layer.enabled: topeng.aktif
                    layer.effect: MultiEffect { maskEnabled: true; maskSource: topeng; maskThresholdMin: 0.5; maskSpreadAtMin: 1 }
                    clip: ov.cw < 1 || ov.ch < 1
                    Berwarna { item: ov.m; grade: ov.m.adjust ? ov.m.grade : null; anchors.fill: parent; tekstur: latar }
                    Item {
                    width: ov.width / ov.cw; height: ov.height / ov.ch
                    x: -(ov.m.flip_h ? ov.cr[2] : ov.cr[0]) * width; y: -(ov.m.flip_v ? ov.cr[3] : ov.cr[1]) * height
                    transform: Scale { origin { x: ov.width / ov.cw / 2; y: ov.height / ov.ch / 2 } xScale: ov.m.flip_h ? -1 : 1; yScale: ov.m.flip_v ? -1 : 1 }
                    Image { anchors.fill: parent; source: ov.m.video || ov.m.gif ? "" : Theme.url(ov.m.src); asynchronous: true; smooth: true; mipmap: true }
                    AnimatedImage { anchors.fill: parent; visible: !!ov.m.gif; source: ov.m.gif ? Theme.url(ov.m.src) : ""; playing: true; paused: true; smooth: true
                        readonly property int ke: frameCount > 0 && ov.u >= 0 ? Math.floor(ov.u * Store.catalog.gif_fps + 0.001) % frameCount : 0; onKeChanged: currentFrame = ke; onStatusChanged: if (status === AnimatedImage.Ready) currentFrame = ke }
                    Loader { anchors.fill: parent; active: ov.m.video && ov.u > -1.2 && ov.u < ov.m.dur + 0.2
                        sourceComponent: MediaKlip { path: ov.m.src; mulai: ov.m.start; dur: ov.m.dur; inp: ov.m.inp; t: root.ed.t; jalan: root.ed.main; volume: root.tercampur || ov.m.muted || root.ed.bisu("overlay") ? 0 : Math.pow(10, ov.m.gain_db / 20) } }
                    }
                }
                ShaderEffectSource { id: atasnya; sourceItem: ov.m.blend ? sumber : null; hideSource: true; live: true; visible: false; anchors.fill: parent }
                ShaderEffectSource { id: latar; sourceItem: ov.m.blend || ov.m.adjust ? kanvas.tumpuk[Math.max(0, ov.lapis - 1)] : null; live: true; visible: false; width: kanvas.width; height: kanvas.height }
                ShaderEffect {
                    visible: !!ov.m.blend; anchors.fill: parent
                    readonly property var atas: atasnya
                    readonly property var bawah: latar
                    readonly property real cara: Store.catalog.blends.findIndex(b => b.id === ov.m.blend) + 1
                    readonly property real sudut: ov.rotation * Math.PI / 180
                    readonly property vector2d pusat: Qt.vector2d(ov.x + ov.width / 2, ov.y + ov.height / 2)
                    readonly property vector2d ukuran: Qt.vector2d(ov.width, ov.height)
                    readonly property vector2d kanvas: Qt.vector2d(root.doc.w, root.doc.h)
                    fragmentShader: ov.m.blend ? Theme.url(Store.catalog.blend_shader) : ""
                }
                Topeng { id: topeng; item: ov.m; aktif: !!ov.m.mask || !!ov.m.cut }
                Bingkai { ed: root.ed; m: ov.m.adjust ? root.hampa : ov.m; k: root.k; ubahUkuran: !ov.ke; onUkuran: f => root.ed.set(ov.m.id, {w: Math.max(0.03, ov.q.s * f)}); onPutar: a => root.ed.set(ov.m.id, {rotation: root.ed.sudutDekat(ov.m, a)}) }
                GeserItem { id: geser; visible: !ov.m.adjust; ed: root.ed; m: ({id: ov.m.id, x: ov.q.x, y: ov.q.y}); k: root.k; aktif: !ov.ke; onSelesai: (dx, dy) => root.ed.set(ov.m.id, {x: ov.q.x + dx / root.doc.w, y: ov.q.y + dy / root.doc.h}) }
            }
        }
        Repeater {
            model: root.doc.text.length
            delegate: Loader {
                id: muat
                required property int index
                readonly property var modelData: root.doc.text[index] || root.hampa
                // Hanya teks yang sedang tampil yang dibuat, supaya subtitle panjang tetap ringan.
                active: root.ed.t >= modelData.start && root.ed.t < modelData.start + modelData.dur && !root.ed.trek.text.hide
                sourceComponent: TeksKlip {
                id: tk
                d: muat.modelData; tata: root.ed.huruf[d.id] || null; t: root.ed.t
                x: st.x * root.doc.w - width / 2 + gt.dx; y: d.y * root.doc.h - height / 2 + gt.dy
                Bingkai { ed: root.ed; m: tk.d; k: root.k; onUkuran: f => root.ed.set(tk.d.id, {size: Math.max(20, tk.d.size * f)}); onPutar: a => root.ed.set(tk.d.id, {style: {rotation: a > 180 ? a - 360 : a}}) }
                GeserItem { id: gt; ed: root.ed; m: tk.d; k: root.k; onSelesai: (dx, dy) => root.ed.set(tk.d.id, Object.assign({y: tk.d.y + dy / root.doc.h}, Math.abs(dx) > 4 ? {style: {x: tk.st.x + dx / root.doc.w}} : {})) }
                }
            }
        }
        JalurGerak { anchors.fill: parent; ed: root.ed; k: root.k }
        // Perkiraan bagian layar yang tertutup tombol dan judul aplikasi; pada kanvas lain dipakai batas 5% dan 10%.
        Item {
            anchors.fill: parent; visible: root.ed.areaAman
            readonly property bool tegak: root.doc.w * 1.5 < root.doc.h
            id: aman
            component Tutup2: Rectangle { color: "#55e5484d" }
            Tutup2 { visible: aman.tegak; width: parent.width; height: parent.height * 0.1 }
            Tutup2 { visible: aman.tegak; width: parent.width; height: parent.height * 0.2; anchors.bottom: parent.bottom }
            Tutup2 { visible: aman.tegak; width: parent.width * 0.13; height: parent.height * 0.35; anchors.right: parent.right; y: parent.height * 0.45 }
            Repeater { model: aman.tegak ? 0 : 2; delegate: Rectangle { required property int index; anchors.centerIn: parent; width: parent.width * (index ? 0.8 : 0.9); height: parent.height * (index ? 0.8 : 0.9); color: "transparent"; border { width: 2 / root.k; color: "#b0ffffff" } } }
        }
        Repeater {
            model: root.ed.panduan.length
            delegate: Rectangle {
                id: gb
                required property int index
                readonly property var g: root.ed.panduan[index] || ({vertical: true, at: 0})
                property real d: 0
                x: g.vertical ? g.at * kanvas.width - width / 2 + d : 0; y: g.vertical ? 0 : g.at * kanvas.height - height / 2 + d
                width: g.vertical ? 2 / root.k : kanvas.width; height: g.vertical ? kanvas.height : 2 / root.k; color: "#36c5f0"
                MouseArea {
                    anchors { fill: parent; margins: -5 / root.k } preventStealing: true; cursorShape: gb.g.vertical ? Qt.SplitHCursor : Qt.SplitVCursor
                    property real a: 0
                    function pos(e) { const p = mapToItem(kanvas, e.x, e.y); return gb.g.vertical ? p.x : p.y }
                    onPressed: e => a = pos(e)
                    onPositionChanged: e => gb.d = pos(e) - a
                    // Ditarik keluar kanvas berarti dibuang.
                    onReleased: { const at = gb.g.at + gb.d / (gb.g.vertical ? kanvas.width : kanvas.height); gb.d = 0; const l = root.ed.panduan.slice(); if (at < 0 || at > 1) l.splice(gb.index, 1); else l[gb.index] = {vertical: gb.g.vertical, at: at}; root.ed.aksi("editor.guides", {guides: l}) }
                }
            }
        }
        // Garis bantu tengah saat menggeser.
        Rectangle { visible: root.ed.garisX; x: parent.width / 2 - 1.5; width: 3; height: parent.height; color: Theme.accent }
        Rectangle { visible: root.ed.garisY; y: parent.height / 2 - 1.5; height: 3; width: parent.width; color: Theme.accent }
    }
    Repeater {
        model: root.doc.audio.length
        delegate: Loader {
            required property int index; readonly property var modelData: root.doc.audio[index] || root.hampa
            active: root.ed.t > modelData.start - 1.2 && root.ed.t < modelData.start + modelData.dur + 0.2
            sourceComponent: MediaKlip { gambar: false; path: modelData.src; mulai: modelData.start; dur: modelData.dur; inp: modelData.inp; t: root.ed.t; jalan: root.ed.main; volume: root.tercampur || root.ed.bisu("audio") ? 0 : Math.pow(10, modelData.gain_db / 20) }
        }
    }
    Kosong { anchors.centerIn: parent; width: parent.width - 60; visible: !root.doc.video.length && !root.doc.text.length && !root.doc.overlay.length; ikon: "gambar"; judul: "Taruh video atau foto di sini"; isi: "Seret berkas ke jendela ini, atau pilih dari komputer."; tombol: "Pilih media"; onKlik: root.ed.pilihMedia() }
}
