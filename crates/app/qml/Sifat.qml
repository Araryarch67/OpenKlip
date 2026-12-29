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
    function p(o) { ed.set(m.id, o) }
    function f(k, v) { const o = {}; o[k] = v; ed.setFx(m.id, o) }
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

    component Olah: ColumnLayout { Layout.fillWidth: true; spacing: 9
                Row { spacing: 6; Btn { text: "Buang desis"; on: !!root.fx.denoise; onClicked: root.f("denoise", !root.fx.denoise) } Btn { text: "Perjelas suara"; on: !!root.fx.voice; onClicked: root.f("voice", !root.fx.voice) } }
                Baris { label: "Ekualiser"; Pilih { Layout.fillWidth: true; value: root.fx.eq; opsi: root.kosong(Store.catalog.eqs); onDipilih: i => root.f("eq", i) } } }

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
            Txt { bold: true; Layout.fillWidth: true; elide: Text.ElideMiddle; wrapMode: Text.NoWrap; text: !root.m ? "" : root.j === "text" ? "Teks" : root.m.shape ? "Bentuk" : root.j === "overlay" && !root.m.video ? "Gambar" : (root.m.src || "Layar hitam").split(/[\/\\]/).pop() }
            Txt { dim: true; font.pixelSize: 12; text: root.m ? Theme.jam(root.m.start) + " sampai " + Theme.jam(root.m.start + root.m.dur) + ", " + root.m.dur.toFixed(1).replace(".", ",") + " detik" : "" }

            // ---------- teks ----------
            ColumnLayout {
                visible: root.j === "text"; Layout.fillWidth: true; spacing: 9
                Isian { visible: !root.st.timer; multi: true; tinggi: 70; text: root.tx.text; onSelesai: t => { if (root.j === "text" && t !== root.m.text) root.p({text: t}) } }
                Geser { label: "Ukuran"; from: 20; to: 260; value: root.tx.size; onDipasang: v => root.p({size: v}) }
                Baris { label: "Warna"; Warna { value: root.tx.color; onDipasang: c => root.p({color: c}) } }
                Baris { label: "Kotak latar"; Warna { value: root.st.boxed; bolehKosong: true; onDipasang: c => root.s("boxed", c) } }
                Baris { label: "Font"; Pilih { Layout.fillWidth: true; value: root.st.font; opsi: [{id: "", name: "Bawaan"}].concat(Qt.fontFamilies().filter(x => /^[\w -]+$/.test(x)).map(x => ({id: x, name: x}))); onDipilih: i => root.s("font", i) } }
                Baris { label: "Animasi"; Pilih { Layout.fillWidth: true; value: root.st.anim; opsi: [{id: "", name: "Tidak ada"}, {id: "fade", name: "Muncul pelan"}, {id: "slide", name: "Naik"}, {id: "type", name: "Diketik"}, {id: "karaoke", name: "Kata menyala"}]; onDipilih: i => root.s("anim", i) } }
                Baris { label: "Penghitung"; Pilih { Layout.fillWidth: true; value: root.st.timer; opsi: [{id: "", name: "Tidak"}, {id: "down", name: "Hitung mundur"}, {id: "up", name: "Stopwatch"}]; onDipilih: i => root.s("timer", i) } }
                Geser { label: "Posisi X"; from: 0; to: 100; nol: 50; satuan: "%"; value: Math.round(root.st.x * 100); onDipasang: v => root.s("x", v / 100) }
                Geser { label: "Posisi Y"; from: 5; to: 95; nol: 50; satuan: "%"; value: Math.round(root.tx.y * 100); onDipasang: v => root.p({y: v / 100}) }
                Geser { label: "Putar"; from: -180; to: 180; nol: 0; satuan: "°"; value: root.st.rotation || 0; onDipasang: v => root.s("rotation", v) }
                Geser { label: "Kepekatan"; from: 0; to: 100; satuan: "%"; value: root.tx.opacity; onDipasang: v => root.p({opacity: v}) }
                Flow { Layout.fillWidth: true; spacing: 6
                    Btn { text: "Garis tepi"; on: root.tx.outline; onClicked: root.p({outline: !root.m.outline}) }
                    Btn { text: "Miring"; on: !!root.st.italic; onClicked: root.s("italic", !root.st.italic) }
                    Btn { text: "Membal"; on: root.tx.pop; onClicked: root.p({pop: !root.m.pop}) }
                    Btn { text: "Hilang pelan"; on: !!root.st.fade_out; onClicked: root.s("fade_out", !root.st.fade_out) } }
            }

            // ---------- video ----------
            ColumnLayout {
                visible: root.j === "video"; Layout.fillWidth: true; spacing: 9
                Row { spacing: 6; Repeater { model: ["Edit", "Warna", "Efek"]; delegate: Btn { required property string modelData; text: modelData; on: root.tab === modelData; onClicked: root.tab = modelData } } }
                ColumnLayout {
                    visible: root.tab === "Edit"; Layout.fillWidth: true; spacing: 9
                    Bagian { judul: "Bingkai"
                        Row { spacing: 6; Repeater { model: [["framed", "Pas + blur"], ["cover", "Penuh"], ["blur", "Blur saja"]]; delegate: Btn { required property var modelData; text: modelData[1]; on: root.vd.look === modelData[0]; onClicked: root.p({look: modelData[0]}) } } }
                        Geser { label: "Zoom"; visible: root.vd.look === "framed"; from: 1; to: 4; step: 0.05; nol: 1.2; value: root.vd.zoom; satuan: "×"; onDipasang: v => root.p({zoom: v}) }
                        Baris { label: "Putar"; Pilih { Layout.fillWidth: true; value: root.fx.rotate || 0; opsi: [0, 90, 180, 270].map(i => ({id: i, name: i + "°"})); onDipilih: i => root.f("rotate", i) } }
                        Row { spacing: 6; Btn { text: "Balik datar"; on: !!root.fx.flip_h; onClicked: root.f("flip_h", !root.fx.flip_h) } Btn { text: "Balik tegak"; on: !!root.fx.flip_v; onClicked: root.f("flip_v", !root.fx.flip_v) } } }
                    Bagian { judul: "Potong gambar"; buka: false
                        Repeater { model: ["Kiri", "Atas", "Kanan", "Bawah"]; delegate: Geser { required property string modelData; required property int index; label: modelData; to: 85; satuan: "%"; value: Math.round((root.fx.crop || [0, 0, 0, 0])[index] * 100); onDipasang: v => { const c = root.fx.crop.slice(); c[index] = v / 100; root.f("crop", c) } } } }
                    Bagian { judul: "Waktu"
                        Geser { label: "Kecepatan"; from: 0.25; to: 4; step: 0.05; nol: 1; satuan: "×"; value: root.fx.speed || 1; onDipasang: v => root.f("speed", v) }
                        Btn { text: "Putar mundur"; on: !!root.fx.reverse; onClicked: root.f("reverse", !root.fx.reverse) }
                        Geser { label: "Muncul"; to: 5; step: 0.1; satuan: " dtk"; value: root.fx.fade_in || 0; onDipasang: v => root.f("fade_in", v) }
                        Geser { label: "Hilang"; to: 5; step: 0.1; satuan: " dtk"; value: root.fx.fade_out || 0; onDipasang: v => root.f("fade_out", v) } }
                    Bagian { judul: "Transisi ke klip berikutnya"
                        Pilih { id: tr; Layout.fillWidth: true; value: root.m && root.m.transition ? root.m.transition.kind : ""; opsi: root.kosong(Store.catalog.transitions); onDipilih: i => root.p({transition: i ? {kind: i, dur: root.m.transition ? root.m.transition.dur : 0.6} : null}) }
                        Geser { visible: !!tr.value; label: "Lama"; from: 0.2; to: 3; step: 0.1; satuan: " dtk"; value: root.m && root.m.transition ? root.m.transition.dur : 0.6; onDipasang: v => root.p({transition: {kind: root.m.transition.kind, dur: v}}) }
                        Txt { visible: !!tr.value; text: "Tekan Tonton hasil untuk melihat transisinya."; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
                        Btn { visible: !!tr.value; text: "Pakai di semua sambungan"; onClicked: root.ed.aksi("editor.all", {id: root.m.id, transition: true}) } }
                    Bagian { judul: "Suara"; visible: root.j === "video" && root.vd.has_audio
                        Btn { text: root.vd.muted ? "Bisu" : "Bersuara"; ikon: root.vd.muted ? "senyap" : "speaker"; on: root.vd.muted; onClicked: root.p({muted: !root.m.muted}) }
                        Geser { label: "Volume"; from: -30; to: 20; nol: 0; satuan: " dB"; value: root.vd.gain_db; onDipasang: v => root.p({gain_db: v}) }
                        Olah {} }
                }
                ColumnLayout {
                    visible: root.tab === "Warna"; Layout.fillWidth: true; spacing: 9
                    Baris { label: "Tampilan"; Pilih { Layout.fillWidth: true; value: root.fx.look; opsi: root.kosong(Store.catalog.looks); onDipilih: i => root.f("look", i) } }
                    Btn { text: "Warna otomatis"; ikon: "kilau"; on: !!root.fx.auto_color; onClicked: root.f("auto_color", !root.fx.auto_color) }
                    Repeater {
                        model: [["Terang", "brightness", -1], ["Kontras", "contrast", -1], ["Saturasi", "saturation", -1], ["Suhu", "temperature", -1], ["Tajam", "sharpen", 0], ["Vignette", "vignette", 0], ["Bintik film", "grain", 0], ["Kabur", "blur", 0]]
                        delegate: Geser { required property var modelData; label: modelData[0]; from: modelData[2] * 100; to: 100; nol: 0; value: Math.round((root.fx[modelData[1]] || 0) * 100); onDipasang: v => root.f(modelData[1], v / 100) }
                    }
                    Geser { label: "Rona"; from: -180; to: 180; nol: 0; satuan: "°"; value: root.fx.hue || 0; onDipasang: v => root.f("hue", v) }
                    Row { spacing: 6; Btn { text: root.fx.lut ? "Ganti LUT" : "Pasang LUT .cube"; onClicked: { root.berkas.jenis = "lut"; root.berkas.guna = "lut"; root.berkas.open() } } Btn { visible: !!root.fx.lut; text: "Lepas LUT"; onClicked: root.f("lut", "") } }
                    Btn { text: "Kembalikan warna asli"; onClicked: root.ed.setFx(root.m.id, {look: "", lut: "", auto_color: false, brightness: 0, contrast: 0, saturation: 0, temperature: 0, hue: 0, sharpen: 0, vignette: 0, grain: 0, blur: 0}) }
                    Btn { text: "Pakai di semua klip"; onClicked: root.ed.aksi("editor.all", {id: root.m.id, transition: false}) }
                }
                ColumnLayout {
                    visible: root.tab === "Efek"; Layout.fillWidth: true; spacing: 9
                    Txt { text: "Efek"; dim: true; font.pixelSize: 13 }
                    Flow { Layout.fillWidth: true; spacing: 6; Repeater { model: root.kosong(Store.catalog.effects); delegate: Btn { required property var modelData; text: modelData.name; on: root.fx.effect === modelData.id; onClicked: root.f("effect", modelData.id) } } }
                    Txt { text: "Gerakan kamera"; dim: true; font.pixelSize: 13; Layout.topMargin: 6 }
                    Flow { Layout.fillWidth: true; spacing: 6; Repeater { model: root.kosong(Store.catalog.motions); delegate: Btn { required property var modelData; text: modelData.name; on: root.fx.motion === modelData.id; onClicked: root.f("motion", modelData.id) } } }
                    Btn { text: "Stabilkan video goyang"; on: !!root.fx.stabilize; onClicked: root.f("stabilize", !root.fx.stabilize); Layout.topMargin: 6 }
                }
            }

            // ---------- lapisan ----------
            ColumnLayout {
                visible: root.j === "overlay"; Layout.fillWidth: true; spacing: 9
                readonly property var o: root.jenis("overlay", {shape: "", color: "#ffd60a", aspect: 1, to: null, has_audio: false, muted: false, x: 0.5, y: 0.5, w: 0.4, opacity: 100, rotation: 0, mask: "", key: "", anim: "", gain_db: 0})
                id: lp
                Baris { visible: !!lp.o.shape; label: "Warna"; Warna { value: lp.o.color || "#ffd60a"; onDipasang: c => root.ed.aksi("editor.shape", {id: root.m.id, color: c}) } }
                Geser { label: "Ukuran"; from: 3; to: 200; satuan: "%"; value: Math.round(lp.o.w * 100); onDipasang: v => root.p({w: v / 100}) }
                Geser { label: "Posisi X"; from: -20; to: 120; nol: 50; satuan: "%"; value: Math.round(lp.o.x * 100); onDipasang: v => root.p({x: v / 100}) }
                Geser { label: "Posisi Y"; from: -20; to: 120; nol: 50; satuan: "%"; value: Math.round(lp.o.y * 100); onDipasang: v => root.p({y: v / 100}) }
                Baris { label: "Tempel di"; Grid { columns: 3; spacing: 4; Repeater { model: 9; delegate: Btn { required property int index; implicitWidth: 28; implicitHeight: 24; tip: ["atas", "tengah", "bawah"][Math.floor(index / 3)] + " " + ["kiri", "tengah", "kanan"][index % 3]
                    onClicked: { const hw = lp.o.w / 2, hh = lp.o.w / lp.o.aspect * root.ed.doc.w / root.ed.doc.h / 2; root.p({x: [hw + 0.04, 0.5, 0.96 - hw][index % 3], y: [hh + 0.04, 0.5, 0.96 - hh][Math.floor(index / 3)]}) } } } } }
                Geser { label: "Putar"; from: -180; to: 180; nol: 0; satuan: "°"; value: lp.o.rotation > 180 ? lp.o.rotation - 360 : lp.o.rotation; onDipasang: v => root.p({rotation: v}) }
                Geser { label: "Kepekatan"; to: 100; satuan: "%"; value: lp.o.opacity; onDipasang: v => root.p({opacity: v}) }
                Baris { label: "Bentuk"; Pilih { Layout.fillWidth: true; value: lp.o.mask; opsi: [{id: "", name: "Asli"}, {id: "round", name: "Sudut membulat"}, {id: "circle", name: "Lingkaran"}]; onDipilih: i => root.p({mask: i}) } }
                Baris { label: "Animasi"; Pilih { Layout.fillWidth: true; value: lp.o.anim; opsi: [{id: "", name: "Tidak ada"}, {id: "fade", name: "Muncul pelan"}, {id: "slide", name: "Naik"}]; onDipilih: i => root.p({anim: i}) } }
                Baris { label: "Layar hijau"; Warna { value: lp.o.key; bolehKosong: true; bawaan: "#00ff00"; onDipasang: c => root.p({key: c}) } }
                Txt { visible: !!lp.o.key; text: "Latar yang dihapus terlihat setelah menekan Tonton hasil."; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
                Btn { text: lp.o.to ? "Hentikan gerakan" : "Bergerak ke posisi lain"; on: !!lp.o.to; onClicked: root.p({to: lp.o.to ? null : [lp.o.x, Math.max(0.1, lp.o.y - 0.2), lp.o.w * 1.2]}) }
                ColumnLayout { visible: !!lp.o.to; Layout.fillWidth: true; spacing: 9
                    Repeater { model: [["Akhir X", 0], ["Akhir Y", 1], ["Akhir ukuran", 2]]; delegate: Geser { required property var modelData; label: modelData[0]; from: modelData[1] === 2 ? 3 : -20; to: modelData[1] === 2 ? 200 : 120; satuan: "%"; value: lp.o.to ? Math.round(lp.o.to[modelData[1]] * 100) : 50; onDipasang: v => { const z = lp.o.to.slice(); z[modelData[1]] = v / 100; root.p({to: z}) } } } }
                Geser { visible: !!lp.o.has_audio; label: "Volume"; from: -30; to: 20; nol: 0; satuan: " dB"; value: lp.o.gain_db; onDipasang: v => root.p({gain_db: v}) }
                Btn { visible: !!lp.o.has_audio; text: lp.o.muted ? "Bisu" : "Bersuara"; on: !!lp.o.muted; onClicked: root.p({muted: !lp.o.muted}) }
            }

            // ---------- suara ----------
            ColumnLayout {
                visible: root.j === "audio"; Layout.fillWidth: true; spacing: 9
                Geser { label: "Volume"; from: -40; to: 20; nol: 0; satuan: " dB"; value: root.au.gain_db; onDipasang: v => root.p({gain_db: v}) }
                Geser { label: "Muncul"; to: 10; step: 0.1; satuan: " dtk"; value: root.fx.fade_in || 0; onDipasang: v => root.f("fade_in", v) }
                Geser { label: "Hilang"; to: 10; step: 0.1; satuan: " dtk"; value: root.fx.fade_out || 0; onDipasang: v => root.f("fade_out", v) }
                Saklar { text: "Kecilkan saat ada orang bicara"; Layout.fillWidth: true; checked: root.au.duck; onDiubah: on => root.p({duck: on}) }
                Olah {}
                Btn { text: "Tandai ketukan"; onClicked: root.ed.aksi("editor.beats", {id: root.m.id}) }
                Txt { text: "Efek suara terdengar setelah menekan Tonton hasil."; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
            }
        }
    }
}
