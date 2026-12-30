import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import openklip

// Panel properti kanan editor video.
Rectangle {
    id: root
    property var ed
    property var berkas
    color: Theme.panel
    readonly property string j: ed.item ? ed.item.jenis : ""
    readonly property var m: ed.item ? ed.item.m : null
    // Nilai aman per jenis, supaya tampilan tidak membaca item yang baru berganti jenis.
    function jenis(n, d) { return ed.item && ed.item.jenis === n ? ed.item.m : d }
    readonly property var vd: jenis("video", {look: "", zoom: 1, gain_db: 0, muted: false, has_audio: false})
    readonly property var tx: jenis("text", {text: "", size: 90, color: "#ffffff", y: 0.5, opacity: 100, outline: false, pop: false})
    readonly property var au: jenis("audio", {gain_db: 0, duck: false})
    readonly property var kosongFx: Store.catalog.fx || {}
    readonly property var fx: Object.assign({}, kosongFx, j === "audio" ? Store.catalog.audio_fx : {}, m && m.fx || {})
    readonly property var st: Object.assign({}, Store.catalog.text_style, m && m.style || {})
    property string tab: "Edit"
    function p(o) { ed.setBanyak(o) }
    function f(k, v) { const o = {}; o[k] = v; p({fx: o}) }
    function s(k, v) { const o = {}; o[k] = v; p({style: o}) }
    function kosong(l) { return [{id: "", name: "Tidak ada"}].concat(l || []) }

    component Bagian: ColumnLayout {
        id: bg
        property string judul
        property bool buka: true
        default property alias isi: dalam.data
        Layout.fillWidth: true; spacing: 8
        Rectangle { Layout.fillWidth: true; height: 1; color: Theme.line }
        AbstractButton {
            Layout.fillWidth: true; implicitHeight: 26
            Accessible.name: bg.judul
            onClicked: bg.buka = !bg.buka
            contentItem: Row { spacing: 7; Ikon { name: bg.buka ? "bawah" : "kanan"; size: 12; color: Theme.dim; anchors.verticalCenter: parent.verticalCenter } Txt { text: bg.judul; bold: true; font.pixelSize: 13; anchors.verticalCenter: parent.verticalCenter } }
        }
        ColumnLayout { id: dalam; visible: bg.buka; Layout.fillWidth: true; Layout.bottomMargin: 6; spacing: 9 }
    }
    component Baris: RowLayout { property string label; Layout.fillWidth: true; spacing: 8; Txt { text: parent.label; dim: true; font.pixelSize: 13; Layout.preferredWidth: 84 } }

    component Persen: Geser { property string k; satuan: "%"; value: Math.round((root.fx[k] || 0) * 100); onDipasang: v => root.f(k, v / 100) }
    component Olah: ColumnLayout {
        id: ol
        Layout.fillWidth: true; spacing: 9
        readonly property real di: root.m ? root.ed.t - root.m.start : 0
        readonly property var titik: root.fx.curve || []
        readonly property bool adaTitik: titik.some(p => Math.abs(p[0] - di) <= 0.05)
        Geser { label: "Pan"; from: -100; to: 100; nol: 0; value: Math.round((root.fx.pan || 0) * 100); onDipasang: v => root.f("pan", v / 100) }
        Grup { Btn { text: "Noise reduction"; on: !!root.fx.denoise; onClicked: root.f("denoise", !root.fx.denoise) } Btn { text: "Perjelas suara"; on: !!root.fx.voice; onClicked: root.f("voice", !root.fx.voice) } }
        Baris { label: "Normalisasi"; Pilih { Layout.fillWidth: true; value: String(root.fx.lufs || 0); opsi: [{id: "0", name: "Tidak"}, {id: "-14", name: "-14 LUFS (medsos)"}, {id: "-16", name: "-16 LUFS (podcast)"}, {id: "-20", name: "-20 LUFS"}, {id: "-28", name: "-28 LUFS (latar)"}].concat([0, -14, -16, -20, -28].includes(root.fx.lufs || 0) ? [] : [{id: String(root.fx.lufs), name: root.fx.lufs + " LUFS"}]); onDipilih: i => root.f("lufs", Number(i)) } }
        Baris { label: "Isi suara"; Pilih { Layout.fillWidth: true; value: root.fx.stem || ""; opsi: [{id: "", name: "Semua"}, {id: "vokal", name: "Vokal saja"}, {id: "musik", name: "Musik saja"}]; onDipilih: i => root.f("stem", i) } }
        Txt { visible: !!root.fx.stem; Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: "Memisahkan lewat posisi stereo. Paling bagus untuk lagu yang vokalnya di tengah; rekaman mono tidak bisa dipisah." }
        Bagian { judul: "Keyframe volume"; buka: ol.titik.length > 0
            GrafikVolume { Layout.fillWidth: true; ed: root.ed; m: root.m; titik: ol.titik }
            Row { spacing: 6
                Btn { ikon: "ketupat"; text: ol.adaTitik ? "Hapus titik" : "Tambah titik"; on: ol.adaTitik; onClicked: root.ed.aksi("editor.volume_key", {id: root.m.id, t: root.ed.t, action: ol.adaTitik ? "delete" : "add"}) }
                Btn { visible: ol.titik.length > 0; text: "Hapus semua"; onClicked: root.ed.aksi("editor.volume_key", {id: root.m.id, t: root.ed.t, action: "clear"}) } }
            Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: "Klik dua kali pada grafik untuk menambah titik, lalu geser naik atau turun." } }
        Bagian { judul: "Equalizer"; buka: false
            Baris { label: "Preset"; Pilih { Layout.fillWidth: true; value: root.fx.eq; opsi: root.kosong(Store.catalog.eqs); onDipilih: i => root.f("eq", i) } }
            Repeater { model: Store.catalog.bands || []
                delegate: Geser { required property real modelData; required property int index; label: modelData < 1000 ? modelData + " Hz" : modelData / 1000 + " kHz"; from: -18; to: 18; nol: 0; satuan: " dB"; value: (root.fx.bands || [])[index] || 0; onDipasang: v => { const l = root.fx.bands.slice(); l[index] = v; root.f("bands", l) } } }
            Btn { visible: (root.fx.bands || []).some(b => b !== 0); text: "Reset band"; onClicked: root.f("bands", [0, 0, 0, 0, 0, 0]) } }
        Bagian { judul: "Dinamika"; buka: false
            Persen { label: "Compressor"; k: "comp" }
            Persen { label: "Noise gate"; k: "gate" }
            Persen { label: "De-esser"; k: "deess" }
            Saklar { text: "Limiter"; Layout.fillWidth: true; checked: !!root.fx.limiter; onDiubah: on => root.f("limiter", on) } }
        Bagian { judul: "Ruang"; buka: false
            Persen { label: "Reverb"; k: "reverb" }
            Persen { label: "Delay"; k: "delay" }
            Persen { label: "Dereverb"; k: "dereverb" }
            Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: "Dereverb mengurangi gema ruangan di rekaman." } }
        Bagian { judul: "Pitch dan voice changer"; buka: false
            Geser { label: "Pitch"; from: -12; to: 12; nol: 0; satuan: " st"; value: root.fx.pitch || 0; onDipasang: v => root.f("pitch", v) }
            Baris { label: "Voice changer"; Pilih { Layout.fillWidth: true; value: root.fx.character || ""; opsi: root.kosong(Store.catalog.characters); onDipilih: i => root.f("character", i) } } }
    }

    readonly property var ps: m && (j === "video" || j === "overlay") ? ed.pose(m, ed.t) : ({x: 0.5, y: 0.5, s: 1, r: 0, o: 100})
    readonly property var kunci: m && m.keys || []
    readonly property var cut: m && m.cut || null

    component Keyframe: ColumnLayout {
        Layout.fillWidth: true; spacing: 9
        readonly property var di: root.ed.titikDi(root.m, root.ed.t)
        readonly property var ruas: { const u = root.m ? root.ed.t - root.m.start + 0.02 : 0; return root.kunci.filter(k => k.t <= u).pop() || null }
        id: kf
        function ease(e) { root.ed.aksi("editor.key", {id: root.m.id, t: root.ed.t, action: "ease", ease: e}) }
        Row { spacing: 6
            Btn { ikon: "kiri"; tip: "Keyframe sebelumnya"; enabled: root.kunci.length > 0; onClicked: { const l = root.kunci.filter(k => root.m.start + k.t < root.ed.t - 0.02); if (l.length) root.ed.lompat(root.m.start + l[l.length - 1].t) } }
            Btn { ikon: "ketupat"; text: kf.di ? "Hapus keyframe" : "Tambah keyframe"; on: !!kf.di; onClicked: root.ed.kunci() }
            Btn { ikon: "kanan"; tip: "Keyframe berikutnya"; enabled: root.kunci.length > 0; onClicked: { const l = root.kunci.filter(k => root.m.start + k.t > root.ed.t + 0.02); if (l.length) root.ed.lompat(root.m.start + l[0].t) } } }
        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: root.kunci.length ? "Pindahkan playhead, lalu ubah posisi atau nilainya. Keyframe baru dibuat otomatis." : "Tambah keyframe, pindahkan playhead, lalu ubah posisi atau ukurannya. Gerakan di antaranya dibuat otomatis." }
        Baris { visible: root.kunci.length > 1 && !!kf.ruas; label: "Easing"; Pilih { Layout.fillWidth: true
            readonly property string e: kf.ruas ? kf.ruas.ease || "" : ""
            readonly property var baku: [{id: "", name: "Linear"}, {id: "halus", name: "Smooth"}, {id: "b:0.42,0,1,1", name: "Ease in"}, {id: "b:0,0,0.58,1", name: "Ease out"}, {id: "b:0.42,0,0.58,1", name: "Ease in out"}, {id: "b:0.34,1.56,0.64,1", name: "Overshoot"}, {id: "diam", name: "Hold"}]
            value: e; opsi: baku.some(x => x.id === e) ? baku : baku.concat([{id: e, name: "Bezier sendiri"}]); onDipilih: i => kf.ease(i) } }
        KurvaBezier { visible: root.kunci.length > 1 && !!kf.ruas && kf.ruas.ease !== "diam"; Layout.fillWidth: true; ease: kf.ruas ? kf.ruas.ease || "" : ""; onJadi: e => kf.ease(e) }
        ColumnLayout { visible: root.kunci.length > 1; Layout.fillWidth: true; spacing: 6
            GrupAlir { Layout.fillWidth: true; Repeater { model: [["x", "X"], ["y", "Y"], ["s", root.j === "video" ? "Skala" : "Ukuran"], ["r", "Rotasi"], ["o", "Opacity"]]; delegate: Btn { required property var modelData; text: modelData[1]; on: gk.sifat === modelData[0]; onClicked: gk.sifat = modelData[0] } } }
            GrafikKunci { id: gk; Layout.fillWidth: true; ed: root.ed; m: root.j === "video" || root.j === "overlay" ? root.m : null }
            Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: "Geser titik untuk mengubah waktu atau nilainya. Di preview, tarik titik putih di garis biru untuk melengkungkan jalur gerak." } }
        Btn { visible: root.kunci.length > 0; text: "Hapus semua keyframe"; onClicked: root.ed.aksi("editor.key", {id: root.m.id, t: root.ed.t, action: "clear"}) }
    }
    component Animasi: ColumnLayout {
        id: an
        Layout.fillWidth: true; spacing: 9
        readonly property var a: Object.assign({}, Store.catalog.anims, root.m && root.m.anims || {})
        // Animasi lama dari proyek sebelumnya tetap terbaca di sini.
        readonly property string lama: root.j === "overlay" && !(root.m && root.m.anims) ? ({fade: "fade", slide: "naik"})[root.m && root.m.anim || ""] || "" : ""
        function pasang(k, v) { const o = {}; o[k] = v; const p = {anims: o}; if (root.j === "overlay" && root.m.anim) { p.anim = ""; if (k !== "enter") o.enter = lama } root.p(p) }
        Baris { label: "Masuk"; Pilih { Layout.fillWidth: true; value: an.a.enter || an.lama; opsi: root.kosong(Store.catalog.edge_anims); onDipilih: i => an.pasang("enter", i) } }
        Geser { visible: !!an.a.enter; label: "Lama masuk"; from: 0.1; to: 3; step: 0.1; satuan: " dtk"; value: an.a.enter_dur; onDipasang: v => an.pasang("enter_dur", v) }
        Baris { label: "Keluar"; Pilih { Layout.fillWidth: true; value: an.a.exit; opsi: root.kosong(Store.catalog.edge_anims); onDipilih: i => an.pasang("exit", i) } }
        Geser { visible: !!an.a.exit; label: "Lama keluar"; from: 0.1; to: 3; step: 0.1; satuan: " dtk"; value: an.a.exit_dur; onDipasang: v => an.pasang("exit_dur", v) }
        Baris { label: "Loop"; Pilih { Layout.fillWidth: true; value: an.a.looped; opsi: root.kosong(Store.catalog.loop_anims); onDipilih: i => an.pasang("looped", i) } }
    }
    // Speed ramp: titiknya kecepatan sebenarnya, jadi rata-ratanya menentukan panjang klip.
    component Ramp: ColumnLayout {
        id: rp
        Layout.fillWidth: true; spacing: 9
        readonly property var l: root.fx.ramp || []
        function luas(l) { let a = 0; for (let i = 1; i < l.length; i++) a += (l[i][0] - l[i - 1][0]) * (l[i][1] + l[i - 1][1]) / 2; return a }
        readonly property var nyata: { const a = luas(l); return l.map(p => [p[0], p[1] * (root.fx.speed || 1) / Math.max(1e-6, a)]) }
        function pasang(l) { root.p({fx: {ramp: l, speed: Math.max(0.1, Math.min(10, luas(l)))}}) }
        Baris { label: "Speed ramp"; Pilih { Layout.fillWidth: true
            readonly property var cocok: Store.catalog.ramps.find(r => JSON.stringify(r.points) === JSON.stringify(rp.l))
            value: !rp.l.length ? "" : cocok ? cocok.id : "sendiri"
            opsi: root.kosong(Store.catalog.ramps).concat([{id: "sendiri", name: "Kurva sendiri"}])
            onDipilih: i => { if (!i) root.p({fx: {ramp: [], speed: 1}}); else if (i === "sendiri") { if (!rp.l.length) rp.pasang([[0, 1], [0.35, 1], [0.65, 1], [1, 1]]) } else rp.pasang(Store.catalog.ramps.find(r => r.id === i).points) } } }
        KurvaSpeed { visible: rp.l.length > 1; Layout.fillWidth: true; titik: rp.nyata; jarum: root.m ? (root.ed.t - root.m.start) / root.m.dur : -1; onJadi: l => rp.pasang(l) }
        Txt { visible: rp.l.length > 1; Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: "Atas lebih cepat, bawah lebih lambat. Klik dua kali untuk menambah atau menghapus titik. Panjang klip ikut menyesuaikan." }
    }
    component Masking: ColumnLayout {
        Layout.fillWidth: true; spacing: 9
        function c(k, v) { const o = {}; o[k] = v; root.p({cut: o}) }
        id: mg
        GrupAlir { Layout.fillWidth: true; Repeater { model: [["", "Tanpa"], ["kotak", "Kotak"], ["bulat", "Lingkaran"], ["belah", "Split"], ["pita", "Strip"], ["hati", "Hati"], ["bintang", "Bintang"]]; delegate: Btn { required property var modelData; text: modelData[1]; on: (root.cut ? root.cut.shape : "") === modelData[0]; onClicked: root.p({cut: modelData[0] ? {shape: modelData[0]} : null}) } } }
        Repeater {
            model: !root.cut ? [] : [["Posisi X", "x", -20, 120, 50], ["Posisi Y", "y", -20, 120, 50], ["Lebar", "w", 2, 200, 70], ["Tinggi", "h", 2, 200, 70]].filter(x => !(root.cut.shape === "belah" && "wh".includes(x[1])) && !(root.cut.shape === "pita" && x[1] === "w"))
            delegate: Geser { required property var modelData; label: modelData[0]; from: modelData[2]; to: modelData[3]; nol: modelData[4]; satuan: "%"; value: root.cut ? Math.round(root.cut[modelData[1]] * 100) : 50; onDipasang: v => mg.c(modelData[1], v / 100) }
        }
        ColumnLayout { visible: !!root.cut; Layout.fillWidth: true; spacing: 9
            Geser { label: "Rotasi"; from: -180; to: 180; nol: 0; satuan: "°"; value: root.cut ? root.cut.r : 0; onDipasang: v => mg.c("r", v) }
            Geser { label: "Feather"; satuan: "%"; value: root.cut ? root.cut.feather : 0; onDipasang: v => mg.c("feather", v) }
            Geser { visible: !!root.cut && root.cut.shape === "kotak"; label: "Radius sudut"; satuan: "%"; value: root.cut ? root.cut.round : 0; onDipasang: v => mg.c("round", v) }
            Btn { text: "Invert mask"; on: !!root.cut && root.cut.invert; onClicked: mg.c("invert", !root.cut.invert) } }
    }

    // Warna lanjutan untuk klip video dan adjustment layer.
    component Lanjutan: ColumnLayout {
        id: lj
        property var g: ({})
        property bool kunciLapis: false
        property int warna: 0
        property string kanal: "curve"
        readonly property var kedua: g.second || []
        function k(n, v) { const o = {}; o[n] = v; root.p(kunciLapis ? {grade: o} : {fx: {grade: o}}) }
        function hsl(i, v) { k("hsl", g.hsl.map((b, n) => n === warna ? b.map((x, m) => m === i ? v : x) : b)) }
        function dua(i, o) { k("second", kedua.map((s, n) => n === i ? Object.assign({}, s, o) : s)) }
        Layout.fillWidth: true; spacing: 9
        Bagian { judul: "Terang dan warna"
            Repeater {
                model: [["Highlight", "highlights"], ["Shadow", "shadows"], ["White", "whites"], ["Black", "blacks"], ["Tint", "tint"], ["Vibrance", "vibrance"]]
                delegate: Geser { required property var modelData; label: modelData[0]; from: -100; nol: 0; value: Math.round((lj.g[modelData[1]] || 0) * 100); onDipasang: v => lj.k(modelData[1], v / 100) }
            } }
        Bagian { judul: "Kurva RGB"; buka: false
            Grup { Repeater { model: [["Semua", "curve"], ["Red", "curve_r"], ["Green", "curve_g"], ["Blue", "curve_b"]]; delegate: Btn { required property var modelData; text: modelData[0]; on: lj.kanal === modelData[1]; onClicked: lj.kanal = modelData[1] } } }
            KurvaWarna { Layout.fillWidth: true; titik: lj.g[lj.kanal] || []; garis: ({curve: Theme.text, curve_r: "#ff6b6b", curve_g: "#5fd38a", curve_b: "#6ba4ff"})[lj.kanal]; onJadi: l => lj.k(lj.kanal, l) }
            Txt { text: "Klik dua kali di garis untuk menambah titik, klik dua kali di titik untuk membuangnya."; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
            Btn { visible: (lj.g[lj.kanal] || []).length > 0; text: "Reset kurva"; onClicked: lj.k(lj.kanal, []) } }
        Bagian { judul: "Color wheels"; buka: false
            RowLayout { Layout.fillWidth: true; spacing: 8
                Repeater { model: [["Lift", "lift"], ["Gamma", "gamma"], ["Gain", "gain"]]; delegate: RodaWarna { required property var modelData; Layout.fillWidth: true; Layout.preferredWidth: 1; label: modelData[0]; nilai: lj.g[modelData[1]] || [0, 0, 0, 0]; onJadi: v => lj.k(modelData[1], v) } } }
            Repeater { model: [["Terang lift", "lift"], ["Terang gamma", "gamma"], ["Terang gain", "gain"]]; delegate: Geser { required property var modelData; label: modelData[0]; lebarLabel: 100; from: -100; nol: 0; readonly property var w: lj.g[modelData[1]] || [0, 0, 0, 0]; value: Math.round(w[3] * 100); onDipasang: v => lj.k(modelData[1], [w[0], w[1], w[2], v / 100]) } }
            Btn { text: "Reset wheels"; onClicked: root.p(lj.kunciLapis ? {grade: {lift: [0, 0, 0, 0], gamma: [0, 0, 0, 0], gain: [0, 0, 0, 0]}} : {fx: {grade: {lift: [0, 0, 0, 0], gamma: [0, 0, 0, 0], gain: [0, 0, 0, 0]}}}) } }
        Bagian { judul: "HSL per warna"; buka: false
            RowLayout { Layout.fillWidth: true; spacing: 4
                Repeater { model: Store.catalog.hsl_bands; delegate: Rectangle { required property var modelData; required property int index; Layout.fillWidth: true; implicitHeight: 28; radius: 8; color: modelData.color; border { width: lj.warna === index ? 3 : 0; color: Theme.text }
                    Accessible.name: modelData.name; Accessible.role: Accessible.Button
                    TapHandler { onTapped: lj.warna = index } HoverHandler { cursorShape: Qt.PointingHandCursor } } } }
            Txt { text: (Store.catalog.hsl_bands[lj.warna] || {name: ""}).name; font.pixelSize: 13 }
            Repeater { model: ["Hue", "Saturasi", "Luminance"]; delegate: Geser { required property string modelData; required property int index; label: modelData; from: -100; nol: 0; value: Math.round(((lj.g.hsl || [])[lj.warna] || [0, 0, 0])[index] * 100); onDipasang: v => lj.hsl(index, v / 100) } } }
        Bagian { judul: "Secondary"; buka: lj.kedua.length > 0
            Txt { text: "Ubah satu warna atau satu area saja, misalnya langit atau wajah."; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
            Repeater {
                model: lj.kedua.length
                delegate: ColumnLayout {
                    id: sk
                    required property int index
                    readonly property var s: lj.kedua[index] || Store.catalog.second
                    Layout.fillWidth: true; spacing: 9
                    RowLayout { Layout.fillWidth: true; Txt { text: "Koreksi " + (sk.index + 1); bold: true; font.pixelSize: 13; Layout.fillWidth: true } Btn { flat2: true; ikon: "hapus"; tip: "Hapus koreksi"; onClicked: lj.k("second", lj.kedua.filter((_, n) => n !== sk.index)) } }
                    Grup { Btn { text: "Warna tertentu"; on: sk.s.by_color; onClicked: lj.dua(sk.index, {by_color: !sk.s.by_color}) } Btn { text: "Area tertentu"; on: !!sk.s.area; onClicked: lj.dua(sk.index, {area: sk.s.area ? null : {shape: "bulat", x: 0.5, y: 0.5, w: 0.5, h: 0.5, r: 0, feather: 40, round: 0, invert: false}}) } }
                    ColumnLayout { visible: sk.s.by_color; Layout.fillWidth: true; spacing: 9
                        Rectangle { Layout.fillWidth: true; implicitHeight: 10; radius: 5; gradient: Gradient { orientation: Gradient.Horizontal; GradientStop { position: 0; color: "#e04040" } GradientStop { position: 0.167; color: "#e0e040" } GradientStop { position: 0.333; color: "#40e040" } GradientStop { position: 0.5; color: "#40e0e0" } GradientStop { position: 0.667; color: "#4040e0" } GradientStop { position: 0.833; color: "#e040e0" } GradientStop { position: 1; color: "#e04040" } }
                            Rectangle { width: 4; height: 18; radius: 2; y: -4; x: sk.s.hue / 360 * (parent.width - 4); color: Theme.text } }
                        Geser { label: "Warna"; to: 360; satuan: "°"; value: Math.round(sk.s.hue); onDipasang: v => lj.dua(sk.index, {hue: v}) }
                        Geser { label: "Lebar warna"; from: 5; to: 180; nol: 50; satuan: "°"; value: Math.round(sk.s.range); onDipasang: v => lj.dua(sk.index, {range: v}) } }
                    ColumnLayout { visible: !!sk.s.area; Layout.fillWidth: true; spacing: 9
                        readonly property var a: sk.s.area || {shape: "bulat", x: 0.5, y: 0.5, w: 0.5, h: 0.5, feather: 40, invert: false}
                        id: ar
                        function c(k, v) { const o = Object.assign({}, a); o[k] = v; lj.dua(sk.index, {area: o}) }
                        Grup { Repeater { model: [["bulat", "Lingkaran"], ["kotak", "Kotak"], ["belah", "Split"]]; delegate: Btn { required property var modelData; text: modelData[1]; on: ar.a.shape === modelData[0]; onClicked: ar.c("shape", modelData[0]) } } }
                        Repeater { model: [["Posisi X", "x", -20, 120], ["Posisi Y", "y", -20, 120], ["Lebar", "w", 2, 200], ["Tinggi", "h", 2, 200]]; delegate: Geser { required property var modelData; label: modelData[0]; from: modelData[2]; to: modelData[3]; nol: 50; satuan: "%"; value: Math.round(ar.a[modelData[1]] * 100); onDipasang: v => ar.c(modelData[1], v / 100) } }
                        Geser { label: "Rotasi"; from: -180; to: 180; nol: 0; satuan: "°"; value: ar.a.r || 0; onDipasang: v => ar.c("r", v) }
                        Geser { label: "Feather"; satuan: "%"; value: ar.a.feather; onDipasang: v => ar.c("feather", v) }
                        Btn { text: "Balik area"; on: ar.a.invert; onClicked: ar.c("invert", !ar.a.invert) } }
                    Geser { label: "Geser hue"; from: -180; to: 180; nol: 0; satuan: "°"; value: Math.round(sk.s.shift); onDipasang: v => lj.dua(sk.index, {shift: v}) }
                    Repeater { model: [["Saturasi", "saturation"], ["Luminance", "light"], ["Kontras", "contrast"], ["Temperature", "temperature"]]; delegate: Geser { required property var modelData; label: modelData[0]; from: -100; nol: 0; value: Math.round(sk.s[modelData[1]] * 100); onDipasang: v => lj.dua(sk.index, Object.fromEntries([[modelData[1], v / 100]])) } }
                }
            }
            Btn { visible: lj.kedua.length < 4; text: "Tambah koreksi"; ikon: "tambah"; onClicked: lj.k("second", lj.kedua.concat([Store.catalog.second])) } }
        Bagian { judul: "Scope"; buka: false
            Skop { Layout.fillWidth: true; ed: root.ed } }
        Geser { label: "Kekuatan"; nol: 100; satuan: "%"; value: Math.round((lj.g.strength === undefined ? 1 : lj.g.strength) * 100); onDipasang: v => lj.k("strength", v / 100) }
    }

    Kosong { anchors.centerIn: parent; width: parent.width - 40; visible: !root.m; ikon: "tangan"; judul: "Pilih klip"; isi: "Klik klip di timeline atau item di pratinjau untuk mengaturnya." }
    Flickable {
        anchors { fill: parent; margins: 14 }
        visible: !!root.m
        contentHeight: kol.implicitHeight + 20; clip: true; boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}
        ColumnLayout {
            id: kol
            width: parent.width - 6
            spacing: 9
            Txt { bold: true; Layout.fillWidth: true; elide: Text.ElideMiddle; wrapMode: Text.NoWrap; text: !root.m ? "" : root.j === "text" ? "Teks" : root.m.adjust ? "Adjustment layer" : root.m.shape ? "Bentuk" : root.j === "overlay" && !root.m.video ? "Gambar" : root.m.src ? Theme.berkas(root.m.src) : "Layar hitam" }
            Txt { dim: true; font.pixelSize: 12; text: root.m ? Theme.jam(root.m.start) + " sampai " + Theme.jam(root.m.start + root.m.dur) + ", " + root.m.dur.toFixed(1).replace(".", ",") + " detik" : "" }

            Txt { visible: root.ed.pilih.length > 1; Layout.fillWidth: true; color: Theme.accent; font.pixelSize: 12; text: root.ed.pilih.length + " klip dipilih. Perubahan di sini berlaku untuk semua yang sejenis." }
            Txt { visible: !!root.m && root.ed.trek[root.j || "video"].lock; Layout.fillWidth: true; color: Theme.warn; font.pixelSize: 12; text: "Track ini di-lock. Klik ikon gemboknya di timeline untuk mengubah klip." }

            // ---------- teks ----------
            ColumnLayout {
                visible: root.j === "text"; Layout.fillWidth: true; spacing: 9
                Isian { visible: !root.st.timer; multi: true; tinggi: 70; text: root.tx.text; onSelesai: t => { if (root.j === "text" && t !== root.m.text) root.p({text: t}) } }
                Geser { label: "Ukuran"; from: 20; to: 260; value: root.tx.size; onDipasang: v => root.p({size: v}) }
                Baris { label: "Warna"; Warna { value: root.tx.color; onDipasang: c => root.p({color: c}) } }
                Baris { label: "Font"; Pilih { Layout.fillWidth: true; value: root.st.font; opsi: [{id: "", name: "Inter"}, {id: "Inter Regular", name: "Inter Regular"}].concat(Qt.fontFamilies().filter(x => /^[\w -]+$/.test(x) && x !== "Inter").map(x => ({id: x, name: x}))); onDipilih: i => root.s("font", i) } }
                Baris { label: "Template"; Pilih { Layout.fillWidth: true; value: "-"; opsi: [{id: "-", name: "Pilih gaya"}].concat(Store.catalog.text_templates.filter(x => !x.props.style || !x.props.style.timer), Store.settings.text_styles || []); onDipilih: i => { if (i !== "-") root.ed.aksi("editor.text_style", {template: i, ids: root.ed.pilih.filter(x => root.ed.jenisDari(x) === "text").concat(root.ed.pilih.length ? [] : [root.m.id])}); Qt.callLater(sync) } } }
                Baris { label: "Animasi"; Pilih { Layout.fillWidth: true; value: root.st.anim; opsi: root.kosong(Store.catalog.text_anims); onDipilih: i => root.s("anim", i) } }
                Baris { label: "Penghitung"; Pilih { Layout.fillWidth: true; value: root.st.timer; opsi: [{id: "", name: "Tidak"}, {id: "down", name: "Countdown"}, {id: "up", name: "Stopwatch"}]; onDipilih: i => root.s("timer", i) } }
                Geser { label: "Posisi X"; from: 0; to: 100; nol: 50; satuan: "%"; value: Math.round(root.st.x * 100); onDipasang: v => root.s("x", v / 100) }
                Geser { label: "Posisi Y"; from: 5; to: 95; nol: 50; satuan: "%"; value: Math.round(root.tx.y * 100); onDipasang: v => root.p({y: v / 100}) }
                Geser { label: "Rotasi"; from: -180; to: 180; nol: 0; satuan: "°"; value: root.st.rotation || 0; onDipasang: v => root.s("rotation", v) }
                Geser { label: "Opacity"; from: 0; to: 100; satuan: "%"; value: root.tx.opacity; onDipasang: v => root.p({opacity: v}) }
                GrupAlir { Layout.fillWidth: true
                    Btn { text: "Italic"; on: !!root.st.italic; onClicked: root.s("italic", !root.st.italic) }
                    Btn { text: "Pop"; on: root.tx.pop; onClicked: root.p({pop: !root.m.pop}) }
                    Btn { text: "Fade out"; on: !!root.st.fade_out; onClicked: root.s("fade_out", !root.st.fade_out) } }
                Bagian { judul: "Sorot kata"; visible: !root.st.timer
                    Txt { text: "Klik kata yang mau diberi warna."; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
                    Flow { Layout.fillWidth: true; spacing: 4
                        Repeater { model: root.tx.text.split(/\s+/).filter(x => x)
                            delegate: Btn { required property string modelData; required property int index; text: modelData; on: (root.st.accent || []).includes(index); onClicked: { const l = (root.st.accent || []).filter(i => i !== index); if (!on) l.push(index); root.ed.set(root.m.id, {style: {accent: l}}) } } } }
                    Baris { label: "Warna sorot"; Warna { value: root.st.accent_color; bawaan: "#ff1f1f"; onDipasang: c => root.s("accent_color", c) } } }
                Bagian { judul: "Outline dan gradasi"; buka: false
                    Btn { text: "Outline"; on: root.tx.outline; onClicked: root.p({outline: !root.m.outline}) }
                    Geser { visible: root.tx.outline; label: "Tebal"; from: 1; to: 30; nol: 7; value: root.st.stroke; onDipasang: v => root.s("stroke", v) }
                    Baris { visible: root.tx.outline; label: "Warna outline"; Warna { value: root.st.stroke_color; bolehKosong: true; onDipasang: c => root.s("stroke_color", c) } }
                    Baris { label: "Gradasi ke"; Warna { value: root.st.color2; bolehKosong: true; onDipasang: c => root.s("color2", c) } } }
                Bagian { judul: "Background"; buka: false
                    Baris { label: "Warna"; Warna { value: root.st.boxed; bolehKosong: true; onDipasang: c => root.s("boxed", c) } }
                    Geser { visible: !!root.st.boxed; label: "Sudut bulat"; satuan: "%"; value: root.st.round; onDipasang: v => root.s("round", v) } }
                Bagian { judul: "Shadow dan glow"; buka: false
                    Geser { label: "Shadow"; to: 40; value: root.st.shadow; onDipasang: v => root.s("shadow", v) }
                    Geser { visible: root.st.shadow > 0; label: "Blur shadow"; value: root.st.shadow_blur; onDipasang: v => root.s("shadow_blur", v) }
                    Baris { visible: root.st.shadow > 0; label: "Warna shadow"; Warna { value: root.st.shadow_color; bawaan: "#000000"; onDipasang: c => root.s("shadow_color", c) } }
                    Geser { label: "Glow"; value: root.st.glow; onDipasang: v => root.s("glow", v) }
                    Baris { visible: root.st.glow > 0; label: "Warna glow"; Warna { value: root.st.glow_color; bawaan: "#36c5f0"; onDipasang: c => root.s("glow_color", c) } } }
                Bagian { judul: "Jarak dan lengkungan"; buka: false
                    Geser { label: "Jarak huruf"; from: -10; to: 100; nol: 0; value: root.st.spacing; onDipasang: v => root.s("spacing", v) }
                    Geser { label: "Jarak baris"; from: 0.5; to: 3; step: 0.1; nol: 1; value: root.st.line; onDipasang: v => root.s("line", v) }
                    Geser { label: "Lengkungan"; from: -100; to: 100; nol: 0; value: root.st.curve; onDipasang: v => root.s("curve", v) } }
                Bagian { judul: "Bahasa kedua"; buka: false; visible: !root.st.timer
                    Isian { placeholder: "Terjemahan di bawah teks"; text: root.st.second; onSelesai: t => { if (root.j === "text" && t !== root.st.second) root.ed.set(root.m.id, {style: {second: t}}) } }
                    Baris { label: "Warna"; Warna { value: root.st.second_color; bolehKosong: true; onDipasang: c => root.s("second_color", c) } } }
                Bagian { judul: "Simpan sebagai template"; buka: false
                    Isian { id: nt; placeholder: "Nama template"; pilihan: Btn { text: "Simpan"; enabled: nt.text.trim() !== ""; onClicked: { if (Store.call("editor.save_text_style", {id: root.m.id, name: nt.text}) !== undefined) { Store.toast = {kind: "ok", text: "Template tersimpan di panel Teks"}; nt.text = "" } } } } }
            }

            // ---------- video ----------
            ColumnLayout {
                visible: root.j === "video"; Layout.fillWidth: true; spacing: 9
                Grup { Repeater { model: ["Edit", "Warna", "Efek"]; delegate: Btn { required property string modelData; text: modelData; on: root.tab === modelData; onClicked: root.tab = modelData } } }
                ColumnLayout {
                    visible: root.tab === "Edit"; Layout.fillWidth: true; spacing: 9
                    Bagian { judul: "Layout"
                        GrupAlir { Layout.fillWidth: true; Repeater { model: [["framed", "Pas + blur"], ["cover", "Penuh"], ["blur", "Blur saja"], ["stacked", "Wajah + game"]]; delegate: Btn { required property var modelData; text: modelData[1]; on: root.vd.look === modelData[0]; onClicked: root.p({look: modelData[0]}) } } }
                        Repeater { model: root.vd.look === "stacked" && root.vd.cam ? ["Wajah: kiri", "Wajah: atas", "Wajah: lebar", "Wajah: tinggi"] : []
                            delegate: Geser { required property string modelData; required property int index; label: modelData; from: index > 1 ? 5 : 0; to: index > 1 ? 100 : 95; satuan: "%"; value: Math.round((root.vd.cam || [0, 0, 1, 1])[index] * 100)
                                onDipasang: v => { const c = root.vd.cam.slice(); c[index] = v / 100; if (index < 2) c[index] = Math.min(c[index], 1 - c[index + 2]); else c[index] = Math.min(c[index], 1 - c[index - 2]); root.p({cam: c}) } } }
                        Geser { label: "Zoom"; visible: root.vd.look === "framed" || root.vd.look === "stacked"; from: 1; to: 4; step: 0.05; nol: 1.2; value: root.vd.zoom; satuan: "×"; onDipasang: v => root.p({zoom: v}) }
                        Baris { label: "Rotasi"; Pilih { Layout.fillWidth: true; value: root.fx.rotate || 0; opsi: [0, 90, 180, 270].map(i => ({id: i, name: i + "°"})); onDipilih: i => root.f("rotate", i) } }
                        Grup { Btn { text: "Flip horizontal"; on: !!root.fx.flip_h; onClicked: root.f("flip_h", !root.fx.flip_h) } Btn { text: "Flip vertikal"; on: !!root.fx.flip_v; onClicked: root.f("flip_v", !root.fx.flip_v) } } }
                    Bagian { judul: "Posisi dan keyframe"
                        Repeater { model: [["Posisi X", "x", -50, 150, 50, 100], ["Posisi Y", "y", -50, 150, 50, 100], ["Skala", "s", 5, 400, 100, 100]]
                            delegate: Geser { required property var modelData; label: modelData[0]; from: modelData[2]; to: modelData[3]; nol: modelData[4]; satuan: "%"; value: Math.round(root.ps[modelData[1]] * 100); onDipasang: v => { const o = {}; o[modelData[1]] = v / 100; root.p({pose: o}) } } }
                        Geser { label: "Rotasi"; from: -360; to: 360; nol: 0; satuan: "°"; value: Math.round(root.ps.r); onDipasang: v => root.p({pose: {r: v}}) }
                        Geser { label: "Opacity"; to: 100; nol: 100; satuan: "%"; value: Math.round(root.ps.o); onDipasang: v => root.p({pose: {o: v}}) }
                        Keyframe {} }
                    Bagian { judul: "Animasi"; buka: !!(root.m && root.m.anims)
                        Animasi {} }
                    Bagian { judul: "Mask"; buka: !!root.cut
                        Masking {} }
                    Bagian { judul: "Crop"; buka: false
                        Repeater { model: ["Kiri", "Atas", "Kanan", "Bawah"]; delegate: Geser { required property string modelData; required property int index; label: modelData; to: 85; satuan: "%"; value: Math.round((root.fx.crop || [0, 0, 0, 0])[index] * 100); onDipasang: v => { const c = root.fx.crop.slice(); c[index] = v / 100; root.f("crop", c) } } } }
                    Bagian { judul: "Speed"
                        Geser { label: root.fx.ramp && root.fx.ramp.length ? "Rata-rata" : "Speed"; from: 0.1; to: 10; step: 0.05; nol: 1; satuan: "×"; value: root.fx.speed || 1; onDipasang: v => root.f("speed", v) }
                        Ramp {}
                        Btn { text: "Reverse"; on: !!root.fx.reverse; onClicked: root.f("reverse", !root.fx.reverse) }
                        Geser { label: "Fade in"; to: 5; step: 0.1; satuan: " dtk"; value: root.fx.fade_in || 0; onDipasang: v => root.f("fade_in", v) }
                        Geser { label: "Fade out"; to: 5; step: 0.1; satuan: " dtk"; value: root.fx.fade_out || 0; onDipasang: v => root.f("fade_out", v) } }
                    Bagian { judul: "Transisi ke klip berikutnya"
                        Pilih { id: tr; Layout.fillWidth: true; value: root.m && root.m.transition ? root.m.transition.kind : ""; opsi: root.kosong(Store.catalog.transitions); onDipilih: i => root.p({transition: i ? {kind: i, dur: root.m.transition ? root.m.transition.dur : 0.6} : null}) }
                        Geser { visible: !!tr.value; label: "Lama"; from: 0.2; to: 3; step: 0.1; satuan: " dtk"; value: root.m && root.m.transition ? root.m.transition.dur : 0.6; onDipasang: v => root.p({transition: {kind: root.m.transition.kind, dur: v}}) }
                        Txt { visible: !!tr.value; text: "Tekan Tonton hasil untuk melihat transisinya."; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
                        Btn { visible: !!tr.value; text: "Pakai di semua transisi"; onClicked: root.ed.aksi("editor.all", {id: root.m.id, transition: true}) } }
                    Bagian { judul: "J-cut / L-cut"; buka: false; visible: { const n = root.ed.klipSetelah(root.m); return root.j === "video" && !!n && root.vd.has_audio && n.has_audio }
                        Geser { label: "Offset"; from: -3; to: 3; step: 0.1; nol: 0; satuan: " dtk"; value: root.j === "video" ? root.ed.geserSuara(root.m) : 0; onDipasang: v => root.ed.aksi("editor.split_edit", {id: root.m.id, d: v}) }
                        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: "Ke kiri: suara klip berikutnya terdengar lebih dulu. Ke kanan: suara klip ini berlanjut di atas gambar berikutnya." } }
                    Bagian { judul: "Audio"; visible: root.j === "video" && root.vd.has_audio
                        Btn { text: root.vd.muted ? "Mute" : "Audio aktif"; ikon: root.vd.muted ? "senyap" : "speaker"; on: root.vd.muted; onClicked: root.p({muted: !root.m.muted}) }
                        Geser { label: "Volume"; from: -30; to: 20; nol: 0; satuan: " dB"; value: root.vd.gain_db; onDipasang: v => root.p({gain_db: v}) }
                        Olah {} }
                }
                ColumnLayout {
                    visible: root.tab === "Warna"; Layout.fillWidth: true; spacing: 9
                    Baris { label: "Filter"; Pilih { Layout.fillWidth: true; value: root.fx.look; opsi: root.kosong(Store.catalog.looks); onDipilih: i => root.f("look", i) } }
                    Btn { text: "Auto color"; ikon: "kilau"; on: !!root.fx.auto_color; onClicked: root.f("auto_color", !root.fx.auto_color) }
                    Repeater {
                        model: [["Brightness", "brightness", -1], ["Kontras", "contrast", -1], ["Saturasi", "saturation", -1], ["Temperature", "temperature", -1], ["Sharpen", "sharpen", 0], ["Vignette", "vignette", 0], ["Grain", "grain", 0], ["Blur", "blur", 0]]
                        delegate: Geser { required property var modelData; label: modelData[0]; from: modelData[2] * 100; to: 100; nol: 0; value: Math.round((root.fx[modelData[1]] || 0) * 100); onDipasang: v => root.f(modelData[1], v / 100) }
                    }
                    Geser { label: "Hue"; from: -180; to: 180; nol: 0; satuan: "°"; value: root.fx.hue || 0; onDipasang: v => root.f("hue", v) }
                    Row { spacing: 6; Btn { text: root.fx.lut ? "Ganti LUT" : "Pasang LUT .cube"; onClicked: { root.berkas.jenis = "lut"; root.berkas.guna = "lut"; root.berkas.open() } } Btn { visible: !!root.fx.lut; text: "Lepas LUT"; onClicked: root.f("lut", "") } }
                    Lanjutan { g: root.fx.grade || Store.catalog.grade; kunciLapis: false }
                    Btn { text: "Kembalikan warna asli"; onClicked: root.ed.setFx(root.m.id, {grade: null, look: "", lut: "", auto_color: false, brightness: 0, contrast: 0, saturation: 0, temperature: 0, hue: 0, sharpen: 0, vignette: 0, grain: 0, blur: 0}) }
                    Btn { text: "Pakai di semua klip"; onClicked: root.ed.aksi("editor.all", {id: root.m.id, transition: false}) }
                    Bagian { judul: "Samakan warna"; visible: root.ed.doc.video.filter(v => !!v.src).length > 1
                        Baris { label: "Tiru klip"; Pilih { Layout.fillWidth: true; value: ""; opsi: [{id: "", name: "Pilih klip acuan"}].concat(root.ed.doc.video.map((v, i) => ({id: String(v.id), name: "Klip " + (i + 1), src: v.src})).filter(v => v.src && (!root.m || v.id !== String(root.m.id)))); onDipilih: i => { if (i) root.ed.aksi("editor.match_color", {from: Number(i), ids: [root.m.id]}) } } }
                        Btn { text: "Samakan semua klip dengan ini"; onClicked: root.ed.aksi("editor.match_color", {from: root.m.id}) }
                        Btn { visible: !!root.fx.grade && !!root.fx.grade.matched; text: "Lepas penyamaan"; onClicked: root.f("grade", {matched: []}) } }
                }
                ColumnLayout {
                    visible: root.tab === "Efek"; Layout.fillWidth: true; spacing: 9
                    Txt { text: "Efek"; dim: true; font.pixelSize: 13 }
                    GrupAlir { Layout.fillWidth: true; Repeater { model: root.kosong(Store.catalog.effects); delegate: Btn { required property var modelData; text: modelData.name; on: root.fx.effect === modelData.id; onClicked: root.f("effect", modelData.id) } } }
                    Geser { visible: !!root.fx.effect; label: "Kekuatan"; from: 0; to: 100; nol: 100; satuan: "%"; value: Math.round((root.fx.effect_amount === undefined ? 1 : root.fx.effect_amount) * 100); onDipasang: v => root.f("effect_amount", v / 100) }
                    Repeater {
                        model: [["Glow", "glow"], ["RGB split", "rgb"], ["Shake", "shake"], ["Zoom blur", "zoom_blur"], ["Motion blur", "motion_blur"]]
                        delegate: Geser { required property var modelData; label: modelData[0]; satuan: "%"; value: Math.round((root.fx[modelData[1]] || 0) * 100); onDipasang: v => root.f(modelData[1], v / 100) }
                    }
                    Txt { text: "Gerakan kamera"; dim: true; font.pixelSize: 13; Layout.topMargin: 6 }
                    GrupAlir { Layout.fillWidth: true; Repeater { model: root.kosong(Store.catalog.motions); delegate: Btn { required property var modelData; text: modelData.name; on: root.fx.motion === modelData.id; onClicked: root.f("motion", modelData.id) } } }
                    Btn { text: "Stabilize"; on: !!root.fx.stabilize; onClicked: root.f("stabilize", !root.fx.stabilize); Layout.topMargin: 6 }
                }
            }

            // ---------- lapisan ----------
            ColumnLayout {
                visible: root.j === "overlay" && !lp.o.adjust; Layout.fillWidth: true; spacing: 9
                readonly property var o: root.jenis("overlay", {shape: "", color: "#ffd60a", aspect: 1, to: null, has_audio: false, muted: false, x: 0.5, y: 0.5, w: 0.4, opacity: 100, rotation: 0, mask: "", key: "", anim: "", gain_db: 0})
                id: lp
                Baris { visible: !!lp.o.shape; label: "Warna"; Warna { value: lp.o.color || "#ffd60a"; onDipasang: c => root.ed.aksi("editor.shape", {id: root.m.id, color: c}) } }
                Geser { label: "Ukuran"; from: 3; to: 200; satuan: "%"; value: Math.round(root.ps.s * 100); onDipasang: v => root.p({w: v / 100}) }
                Geser { label: "Posisi X"; from: -20; to: 120; nol: 50; satuan: "%"; value: Math.round(root.ps.x * 100); onDipasang: v => root.p({x: v / 100}) }
                Geser { label: "Posisi Y"; from: -20; to: 120; nol: 50; satuan: "%"; value: Math.round(root.ps.y * 100); onDipasang: v => root.p({y: v / 100}) }
                Baris { label: "Tempel di"; Grid { columns: 3; spacing: 4; Repeater { model: 9; delegate: Btn { required property int index; implicitWidth: 28; implicitHeight: 24; tip: ["atas", "tengah", "bawah"][Math.floor(index / 3)] + " " + ["kiri", "tengah", "kanan"][index % 3]
                    onClicked: { const c = lp.o.crop || [0, 0, 0, 0], hw = lp.o.w / 2, hh = lp.o.w / (lp.o.aspect * (1 - c[0] - c[2]) / (1 - c[1] - c[3])) * root.ed.doc.w / root.ed.doc.h / 2; root.p({x: [hw + 0.04, 0.5, 0.96 - hw][index % 3], y: [hh + 0.04, 0.5, 0.96 - hh][Math.floor(index / 3)]}) } } } } }
                Geser { label: "Rotasi"; from: root.kunci.length ? -360 : -180; to: root.kunci.length ? 360 : 180; nol: 0; satuan: "°"; value: Math.round(root.kunci.length || root.ps.r <= 180 ? root.ps.r : root.ps.r - 360); onDipasang: v => root.p({rotation: v}) }
                Geser { label: "Opacity"; to: 100; satuan: "%"; value: Math.round(root.ps.o); onDipasang: v => root.p({opacity: v}) }
                Baris { label: "Blend mode"; Pilih { Layout.fillWidth: true; value: lp.o.blend || ""; opsi: [{id: "", name: "Normal"}].concat(Store.catalog.blends); onDipilih: i => root.p({blend: i}) } }
                Bagian { judul: "Animasi"
                    Animasi {} }
                Bagian { judul: "Keyframe"
                    Keyframe {} }
                Bagian { judul: "Mask"; buka: !!root.cut
                    Masking {} }
                Bagian { judul: "Crop dan flip"; buka: false; visible: !lp.o.shape
                    Repeater { model: ["Kiri", "Atas", "Kanan", "Bawah"]; delegate: Geser { required property string modelData; required property int index; label: modelData; to: 85; satuan: "%"; value: Math.round((lp.o.crop || [0, 0, 0, 0])[index] * 100); onDipasang: v => { const c = (lp.o.crop || [0, 0, 0, 0]).slice(); c[index] = Math.min(v / 100, 0.9 - c[(index + 2) % 4]); root.p({crop: c}) } } }
                    Grup { Btn { text: "Flip horizontal"; on: !!lp.o.flip_h; onClicked: root.p({flip_h: !lp.o.flip_h}) } Btn { text: "Flip vertikal"; on: !!lp.o.flip_v; onClicked: root.p({flip_v: !lp.o.flip_v}) } } }
                Baris { label: "Bentuk"; Pilih { Layout.fillWidth: true; value: lp.o.mask; opsi: [{id: "", name: "Asli"}, {id: "round", name: "Rounded"}, {id: "circle", name: "Lingkaran"}]; onDipilih: i => root.p({mask: i}) } }
                Baris { label: "Green screen"; Warna { value: lp.o.key; bolehKosong: true; bawaan: "#00ff00"; onDipasang: c => root.p({key: c}) } }
                Txt { visible: !!lp.o.key; text: "Latar yang dihapus terlihat setelah menekan Tonton hasil."; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
                Btn { visible: !root.kunci.length; text: lp.o.to ? "Hentikan gerakan" : "Bergerak ke posisi lain"; on: !!lp.o.to; onClicked: root.p({to: lp.o.to ? null : [lp.o.x, Math.max(0.1, lp.o.y - 0.2), lp.o.w * 1.2]}) }
                ColumnLayout { visible: !!lp.o.to && !root.kunci.length; Layout.fillWidth: true; spacing: 9
                    Repeater { model: [["Akhir X", 0], ["Akhir Y", 1], ["Akhir ukuran", 2]]; delegate: Geser { required property var modelData; label: modelData[0]; from: modelData[1] === 2 ? 3 : -20; to: modelData[1] === 2 ? 200 : 120; satuan: "%"; value: lp.o.to ? Math.round(lp.o.to[modelData[1]] * 100) : 50; onDipasang: v => { const z = lp.o.to.slice(); z[modelData[1]] = v / 100; root.p({to: z}) } } } }
                Geser { visible: !!lp.o.has_audio; label: "Volume"; from: -30; to: 20; nol: 0; satuan: " dB"; value: lp.o.gain_db; onDipasang: v => root.p({gain_db: v}) }
                Btn { visible: !!lp.o.has_audio; text: lp.o.muted ? "Mute" : "Audio aktif"; on: !!lp.o.muted; onClicked: root.p({muted: !lp.o.muted}) }
            }

            // ---------- adjustment layer ----------
            ColumnLayout {
                visible: root.j === "overlay" && !!lp.o.adjust; Layout.fillWidth: true; spacing: 9
                Txt { text: "Mewarnai semua klip di bawahnya selama layer ini tampil."; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
                Geser { label: "Opacity"; to: 100; nol: 100; satuan: "%"; value: Math.round(lp.o.opacity); onDipasang: v => root.p({opacity: v}) }
                Lanjutan { g: lp.o.grade || Store.catalog.grade; kunciLapis: true }
                Bagian { judul: "Mask"; buka: !!root.cut
                    Masking {} }
                Btn { text: "Kembalikan warna asli"; onClicked: root.p({grade: null}) }
            }

            // ---------- suara ----------
            ColumnLayout {
                visible: root.j === "audio"; Layout.fillWidth: true; spacing: 9
                Geser { label: "Volume"; from: -40; to: 20; nol: 0; satuan: " dB"; value: root.au.gain_db; onDipasang: v => root.p({gain_db: v}) }
                Geser { label: "Fade in"; to: 10; step: 0.1; satuan: " dtk"; value: root.fx.fade_in || 0; onDipasang: v => root.f("fade_in", v) }
                Geser { label: "Fade out"; to: 10; step: 0.1; satuan: " dtk"; value: root.fx.fade_out || 0; onDipasang: v => root.f("fade_out", v) }
                Saklar { text: "Auto ducking saat ada yang bicara"; Layout.fillWidth: true; checked: root.au.duck; onDiubah: on => root.p({duck: on}) }
                Olah {}
                Bagian { judul: "Beat"; id: bt
                    property string tiap: "4"
                    Btn { text: "Beri marker di tiap beat"; onClicked: root.ed.aksi("editor.beats", {id: root.m.id}) }
                    Baris { label: "Potong tiap"; Pilih { Layout.fillWidth: true; value: bt.tiap; opsi: [1, 2, 4, 8, 16].map(n => ({id: String(n), name: n + " beat"})); onDipilih: i => bt.tiap = i } }
                    GrupAlir { Layout.fillWidth: true
                        Btn { text: "Belah video di beat"; ikon: "gunting"; onClicked: root.ed.aksi("editor.beat_cut", {id: root.m.id, every: Number(bt.tiap), fit: false}) }
                        Btn { text: "Paskan ujung klip ke beat"; onClicked: root.ed.aksi("editor.beat_cut", {id: root.m.id, every: Number(bt.tiap), fit: true}) } } }
            }
        }
    }
}
