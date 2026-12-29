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
    TapHandler { onTapped: root.ed.sel = 0 }
    Rectangle {
        id: kanvas
        width: root.doc.w; height: root.doc.h
        anchors.centerIn: parent
        scale: root.k
        color: "black"
        clip: true
        Repeater {
            model: root.doc.video.length
            delegate: Loader {
                id: vl
                required property int index; readonly property var modelData: root.doc.video[index] || root.hampa
                readonly property var m: modelData
                anchors.fill: parent
                active: root.ed.t > m.start - 1.2 && root.ed.t < m.start + m.dur + 0.2 && !!m.src
                visible: root.ed.t >= m.start && root.ed.t < m.start + m.dur
                sourceComponent: Item {
                    id: vi
                    anchors.fill: parent
                    // Klip berefek memakai hasil olahan; selama belum siap tampil sumber aslinya.
                    readonly property string olah: { root.ed.rev; return vl.m.fx ? Store.coba("editor.baked", {id: vl.m.id}) || "" : "" }
                    readonly property bool pakai: olah !== "" && olah !== vl.m.src
                    MediaKlip {
                        id: mk
                        anchors.fill: parent
                        path: vi.pakai ? vi.olah : vl.m.src
                        mulai: vl.m.start; dur: vl.m.dur; inp: vi.pakai ? 0 : vl.m.inp; t: root.ed.t; jalan: root.ed.main
                        volume: vl.m.muted ? 0 : Math.pow(10, vl.m.gain_db / 20)
                        gambar: true
                        keluaran.visible: false
                    }
                    readonly property size vs: mk.keluaran.sourceRect.width > 0 ? Qt.size(mk.keluaran.sourceRect.width, mk.keluaran.sourceRect.height) : Qt.size(16, 9)
                    readonly property real pas: Math.min(width / vs.width, height / vs.height)
                    readonly property real penuh: Math.max(width / vs.width, height / vs.height)
                    readonly property real zoom: Math.min(pas * vl.m.zoom, Math.max(penuh, pas * Math.max(vl.m.zoom - 0.6, 1)))
                    ShaderEffectSource { id: tekstur; sourceItem: mk.keluaran; hideSource: true; live: true; visible: false
                        sourceRect: mk.keluaran.contentRect.width > 0 ? mk.keluaran.contentRect : Qt.rect(0, 0, 0, 0) }
                    MultiEffect {
                        visible: vl.m.look !== "cover"
                        source: tekstur
                        width: vi.vs.width * vi.penuh * 1.1; height: vi.vs.height * vi.penuh * 1.1
                        anchors.centerIn: parent
                        blurEnabled: true; blur: 1; blurMax: 64; autoPaddingEnabled: false
                    }
                    ShaderEffectSource {
                        visible: vl.m.look !== "blur"
                        sourceItem: mk.keluaran; live: true
                        sourceRect: tekstur.sourceRect
                        width: vi.vs.width * (vl.m.look === "cover" ? vi.penuh : vi.zoom); height: vi.vs.height * (vl.m.look === "cover" ? vi.penuh : vi.zoom)
                        anchors.centerIn: parent
                    }
                    Rectangle { visible: vl.m.fx !== undefined && !vi.pakai; width: ol.implicitWidth + 40; height: 60; radius: 30; color: "#b0000000"; anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 40 }
                        Text { id: ol; anchors.centerIn: parent; text: "Menerapkan efek…"; color: "white"; font.pixelSize: 30 } }
                }
            }
        }
        Repeater {
            model: root.doc.overlay.length
            delegate: Item {
                id: ov
                required property int index; readonly property var modelData: root.doc.overlay[index] || root.hampa
                readonly property var m: modelData
                readonly property real u: root.ed.t - m.start
                readonly property real p: m.to ? Math.max(0, Math.min(1, u / m.dur)) : 0
                readonly property real w1: m.w + (m.to ? (m.to[2] - m.w) * p : 0)
                readonly property real e: Math.min(0.35, m.dur / 3)
                visible: u >= 0 && u < m.dur
                width: w1 * root.doc.w; height: width / m.aspect
                x: (m.x + (m.to ? (m.to[0] - m.x) * p : 0)) * root.doc.w - width / 2 + geser.dx
                y: (m.y + (m.to ? (m.to[1] - m.y) * p : 0)) * root.doc.h - height / 2 + geser.dy + (m.anim === "slide" ? root.doc.h * 0.06 * Math.pow(1 - Math.min(1, Math.max(0, u / e)), 3) : 0)
                rotation: m.rotation
                opacity: m.opacity / 100 * (m.anim ? Math.min(1, Math.max(0, Math.min(u / e, (m.dur - u) / e))) : 1)
                Item {
                    id: sumber
                    anchors.fill: parent
                    layer.enabled: !!ov.m.mask
                    layer.effect: MultiEffect { maskEnabled: true; maskSource: topeng; maskThresholdMin: 0.5; maskSpreadAtMin: 1 }
                    Image { anchors.fill: parent; source: ov.m.video ? "" : Theme.url(ov.m.src); asynchronous: true; smooth: true; mipmap: true }
                    Loader { anchors.fill: parent; active: ov.m.video && ov.u > -1.2 && ov.u < ov.m.dur + 0.2
                        sourceComponent: MediaKlip { path: ov.m.src; mulai: ov.m.start; dur: ov.m.dur; inp: ov.m.inp; t: root.ed.t; jalan: root.ed.main; volume: ov.m.muted ? 0 : Math.pow(10, ov.m.gain_db / 20) } }
                }
                Item { id: topeng; anchors.fill: parent; visible: false; layer.enabled: true
                    Rectangle { anchors.centerIn: parent; width: ov.m.mask === "circle" ? Math.min(parent.width, parent.height) : parent.width; height: ov.m.mask === "circle" ? width : parent.height; radius: ov.m.mask === "circle" ? width / 2 : Math.min(width, height) * 0.12 } }
                Bingkai { ed: root.ed; m: ov.m; k: root.k; ubahUkuran: !ov.m.to; onUkuran: f => root.ed.set(ov.m.id, {w: Math.max(0.03, ov.m.w * f)}); onPutar: a => root.ed.set(ov.m.id, {rotation: a}) }
                GeserItem { id: geser; ed: root.ed; m: ov.m; k: root.k; aktif: !ov.m.to; onSelesai: (dx, dy) => root.ed.set(ov.m.id, {x: ov.m.x + dx / root.doc.w, y: ov.m.y + dy / root.doc.h}) }
            }
        }
        Repeater {
            model: root.doc.text.length
            delegate: TeksKlip {
                id: tk
                required property int index; readonly property var modelData: root.doc.text[index] || root.hampa
                d: modelData; t: root.ed.t; cw: root.doc.w
                visible: t >= d.start && t < d.start + d.dur
                x: st.x * root.doc.w - width / 2 + gt.dx; y: d.y * root.doc.h - height / 2 + gt.dy
                Bingkai { ed: root.ed; m: tk.d; k: root.k; onUkuran: f => root.ed.set(tk.d.id, {size: Math.max(20, tk.d.size * f)}); onPutar: a => root.ed.set(tk.d.id, {style: {rotation: a > 180 ? a - 360 : a}}) }
                GeserItem { id: gt; ed: root.ed; m: tk.d; k: root.k; onSelesai: (dx, dy) => root.ed.set(tk.d.id, Object.assign({y: tk.d.y + dy / root.doc.h}, Math.abs(dx) > 4 ? {style: {x: tk.st.x + dx / root.doc.w}} : {})) }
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
            sourceComponent: MediaKlip { gambar: false; path: modelData.src; mulai: modelData.start; dur: modelData.dur; inp: modelData.inp; t: root.ed.t; jalan: root.ed.main; volume: Math.pow(10, modelData.gain_db / 20) }
        }
    }
    Kosong { anchors.centerIn: parent; width: parent.width - 60; visible: !root.doc.video.length; ikon: "gambar"; judul: "Taruh video atau foto di sini"; isi: "Seret berkas ke jendela ini, atau pilih dari komputer."; tombol: "Pilih media"; onKlik: root.ed.pilihMedia() }
}
