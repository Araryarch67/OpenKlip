import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import openklip

// Lapisan dan properti editor foto.
Rectangle {
    id: root
    property var ed
    property var berkas
    color: Theme.panel
    readonly property var kosong: ({type: "", x: 0.5, y: 0.5, w: 0.5, h: 0.5, rot: 0, op: 1, size: 0.08, color: "#ffffff", text: ""})
    readonly property var m: Object.assign({}, kosong, ed.m || {})
    readonly property var a: Object.assign({}, Store.catalog.adjust || {}, m.adj || {})
    function p(o) { ed.set(ed.sel, o) }
    component Baris: RowLayout { property string label; Layout.fillWidth: true; spacing: 8; Txt { text: parent.label; dim: true; font.pixelSize: 13; Layout.preferredWidth: 84 } }
    component Judul: Txt { bold: true; font.pixelSize: 13; Layout.topMargin: 6 }
    component Garis: Rectangle { Layout.fillWidth: true; height: 1; color: Theme.line }
    Flickable {
        anchors { fill: parent; margins: 14 }
        contentHeight: kol.implicitHeight + 20; clip: true; boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}
        ColumnLayout {
            id: kol
            width: parent.width - 6; spacing: 9
            Txt { text: "Layer"; bold: true }
            ColumnLayout {
                Layout.fillWidth: true; spacing: 2
                Txt { visible: !root.ed.h || !root.ed.h.layers.length; text: "Belum ada isi"; dim: true; font.pixelSize: 13 }
                Repeater {
                    model: root.ed.h ? root.ed.h.layers.slice().reverse() : []
                    delegate: Rectangle {
                        id: lb
                        required property var modelData
                        Layout.fillWidth: true; implicitHeight: 34; radius: 6
                        color: root.ed.sel === modelData.id ? Theme.accentSoft : hv.hovered ? Theme.hover : "transparent"
                        HoverHandler { id: hv }
                        TapHandler { onTapped: { root.ed.sel = lb.modelData.id; root.ed.alat = "pilih" } }
                        RowLayout {
                            anchors { fill: parent; leftMargin: 8; rightMargin: 2 } spacing: 0
                            Ikon { name: ({image: "gambar", text: "teks", shape: "bentuk", draw: "kuas"})[lb.modelData.type]; size: 15; color: Theme.dim; Layout.rightMargin: 8 }
                            Txt { Layout.fillWidth: true; font.pixelSize: 13; elide: Text.ElideRight; wrapMode: Text.NoWrap; dim: !!lb.modelData.hide
                                text: lb.modelData.type === "text" ? lb.modelData.text.replace(/\n/g, " ") : lb.modelData.type === "image" ? lb.modelData.src.split(/[\/\\]/).pop() : lb.modelData.type === "draw" ? "Coretan" : (Store.catalog.shapes.find(s => s.id === lb.modelData.shape) || {name: "Bentuk"}).name }
                            Btn { flat2: true; kecil: true; visible: hv.hovered || root.ed.sel === lb.modelData.id; ikon: "atas"; tip: "Naikkan"; onClicked: root.ed.urutan(lb.modelData.id, 1) }
                            Btn { flat2: true; kecil: true; visible: hv.hovered || root.ed.sel === lb.modelData.id; ikon: "bawah"; tip: "Turunkan"; onClicked: root.ed.urutan(lb.modelData.id, -1) }
                            Btn { flat2: true; kecil: true; ikon: lb.modelData.lock ? "kunci" : "buka"; tip: "Lock"; visible: hv.hovered || !!lb.modelData.lock; onClicked: root.ed.set(lb.modelData.id, {lock: !lb.modelData.lock}) }
                            Btn { flat2: true; kecil: true; ikon: lb.modelData.hide ? "matatutup" : "mata"; tip: "Tampil atau sembunyi"; visible: hv.hovered || !!lb.modelData.hide; onClicked: root.ed.set(lb.modelData.id, {hide: !lb.modelData.hide}) }
                        }
                    }
                }
            }
            Garis {}

            // ---------- halaman ----------
            ColumnLayout {
                visible: !root.ed.m && !["kuas"].includes(root.ed.alat); Layout.fillWidth: true; spacing: 9
                Judul { text: "Latar halaman" }
                Baris { label: "Warna"; Warna { value: root.ed.h && root.ed.h.bg || ""; bolehKosong: true; onDipasang: c => root.ed.ubah((d, h) => { h.bg = c; if (!c) h.bg2 = "" }) } }
                Baris { label: "Gradasi ke"; Warna { value: root.ed.h && root.ed.h.bg2 || ""; bolehKosong: true; onDipasang: c => root.ed.ubah((d, h) => { h.bg2 = c }) } }
            }
            ColumnLayout {
                visible: root.ed.alat === "kuas" || root.ed.alat === "hapus"; Layout.fillWidth: true; spacing: 9
                Judul { text: root.ed.alat === "kuas" ? "Kuas" : "Hapus objek" }
                Baris { visible: root.ed.alat === "kuas"; label: "Warna"; Warna { value: root.ed.warnaKuas; onDipasang: c => root.ed.warnaKuas = c } }
                Geser { label: "Tebal"; from: 2; to: 100; value: root.ed.tebalKuas * 1000; onDipasang: v => root.ed.tebalKuas = v / 1000 }
                Txt { visible: root.ed.alat === "hapus"; dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Kuas objek kecil di latar yang sederhana. Isinya diambil dari sekelilingnya." }
                Btn { visible: root.ed.alat === "hapus" && (root.a.erase || []).length > 0; text: "Kembalikan semua"; onClicked: root.ed.atur("erase", []) }
                Btn { text: "Selesai"; onClicked: root.ed.alat = "pilih" }
            }

            ColumnLayout {
                visible: !!root.ed.m; Layout.fillWidth: true; spacing: 9
                Flow { Layout.fillWidth: true; spacing: 4
                    Repeater { model: [["Kiri", "x", 0], ["Tengah", "x", 1], ["Kanan", "x", 2], ["Atas", "y", 0], ["Tengah", "y", 1], ["Bawah", "y", 2]]; delegate: Btn { required property var modelData; text: modelData[0]; tip: modelData[1] === "x" ? "Ratakan mendatar" : "Ratakan tegak"; padding: 5; leftPadding: 8
                        onClicked: { const hw = root.m.w / 2, hh = root.m.type === "text" ? root.m.size * 0.6 * root.ed.doc.w / root.ed.doc.h : root.m.h * root.ed.doc.w / root.ed.doc.h / 2, k = modelData[1] === "x" ? hw : hh; const o = {}; o[modelData[1]] = [k, 0.5, 1 - k][modelData[2]]; root.p(o) } } }
                    Btn { ikon: "salin"; tip: "Gandakan (Ctrl+D)"; padding: 5; onClicked: root.ed.gandakan() }
                    Btn { ikon: "hapus"; tip: "Hapus (Delete)"; padding: 5; onClicked: root.ed.hapus() } }

                // teks
                ColumnLayout {
                    visible: root.m.type === "text"; Layout.fillWidth: true; spacing: 9
                    Isian { multi: true; tinggi: 80; text: root.m.text; onSelesai: t => { if (root.ed.m && root.m.type === "text" && t !== root.m.text) root.p({text: t}) } }
                    Baris { label: "Font"; Pilih { Layout.fillWidth: true; value: root.m.font || ""; opsi: [{id: "", name: "Bawaan"}].concat(Qt.fontFamilies().map(x => ({id: x, name: x}))); onDipilih: i => root.p({font: i}) } }
                    Geser { label: "Ukuran"; from: 10; to: 500; value: Math.round(root.m.size * 1000); onDipasang: v => root.p({size: v / 1000}) }
                    Geser { label: "Lebar"; from: 5; to: 150; satuan: "%"; value: Math.round(root.m.w * 100); onDipasang: v => root.p({w: v / 100}) }
                    Baris { label: "Warna"; Warna { value: root.m.color; onDipasang: c => root.p({color: c}) } }
                    Baris { label: "Outline"; Warna { value: root.m.stroke || ""; bolehKosong: true; onDipasang: c => root.p({stroke: c}) } }
                    Baris { label: "Kotak latar"; Warna { value: root.m.box || ""; bolehKosong: true; onDipasang: c => root.p({box: c}) } }
                    GrupAlir { Layout.fillWidth: true
                        Btn { text: "Tebal"; on: root.m.bold !== false; onClicked: root.p({bold: root.m.bold === false}) }
                        Btn { text: "Miring"; on: !!root.m.italic; onClicked: root.p({italic: !root.m.italic}) }
                        Btn { text: "KAPITAL"; on: !!root.m.caps; onClicked: root.p({caps: !root.m.caps}) }
                        Repeater { model: [["left", "Rata kiri"], ["center", "Rata tengah"], ["right", "Rata kanan"]]; delegate: Btn { required property var modelData; text: modelData[1]; on: (root.m.align || "center") === modelData[0]; onClicked: root.p({align: modelData[0]}) } } }
                    Geser { label: "Jarak huruf"; from: -10; to: 50; nol: 0; value: Math.round((root.m.ls || 0) * 100); onDipasang: v => root.p({ls: v / 100}) }
                    Geser { label: "Jarak baris"; from: 70; to: 200; nol: 110; satuan: "%"; value: Math.round((root.m.lh || 1.1) * 100); onDipasang: v => root.p({lh: v / 100}) }
                }
                Baris { visible: root.m.type === "shape" || root.m.type === "draw"; label: "Warna"; Warna { value: root.m.color; onDipasang: c => root.p({color: c}) } }
                Judul { text: "Letak" }
                Geser { visible: root.m.type !== "text"; label: "Lebar"; from: 1; to: 200; satuan: "%"; value: Math.round(root.m.w * 100); onDipasang: v => root.p(root.m.type === "image" || root.m.type === "draw" ? {w: v / 100, h: root.m.h * v / 100 / root.m.w} : {w: v / 100}) }
                Geser { visible: root.m.type === "shape" || root.m.type === "image"; label: "Tinggi"; from: 1; to: 200; satuan: "%"; value: Math.round(root.m.h * 100); onDipasang: v => root.p({h: v / 100}) }
                Geser { label: "Putar"; from: -180; to: 180; nol: 0; satuan: "°"; value: root.m.rot > 180 ? root.m.rot - 360 : root.m.rot; onDipasang: v => root.p({rot: v}) }
                Geser { label: "Opacity"; to: 100; satuan: "%"; value: Math.round(root.m.op * 100); onDipasang: v => root.p({op: v / 100}) }
                Btn { text: "Bayangan"; on: !!root.m.shadow; onClicked: root.p({shadow: !root.m.shadow}) }

                // foto
                ColumnLayout {
                    visible: root.m.type === "image"; Layout.fillWidth: true; spacing: 9
                    Flow { Layout.fillWidth: true; spacing: 6
                        Btn { text: "Penuhi halaman"; onClicked: root.p({x: 0.5, y: 0.5, w: 1, h: root.ed.doc.h / root.ed.doc.w, rot: 0, fit: "cover"}) }
                        Btn { text: "Ganti foto"; onClicked: { root.berkas.guna = "ganti"; root.berkas.open() } }
                        Btn { text: root.m.fit === "contain" ? "Tampilkan utuh" : "Penuhi frame"; tip: "Cara foto mengisi frame"; onClicked: root.p({fit: root.m.fit === "contain" ? "cover" : "contain"}) } }
                    Geser { label: "Sudut bulat"; to: 100; satuan: "%"; value: Math.round((root.m.radius || 0) * 100); onDipasang: v => root.p({radius: v / 100}) }
                    Geser { label: "Border"; to: 50; value: Math.round((root.m.bw || 0) * 1000); onDipasang: v => root.p({bw: v / 1000}) }
                    Baris { visible: !!root.m.bw; label: "Warna border"; Warna { value: root.m.bc || "#ffffff"; onDipasang: c => root.p({bc: c}) } }
                    Judul { text: "Tampilan cepat" }
                    GrupAlir { Layout.fillWidth: true; Repeater { model: [{id: "", name: "Asli"}].concat(Store.catalog.photo_looks || []); delegate: Btn { required property var modelData; text: modelData.name; on: root.a.look === modelData.id; onClicked: root.ed.atur("look", modelData.id) } } }
                    Judul { text: "Latar belakang" }
                    Btn { text: root.a.person ? "Kembalikan latar" : "Hapus latar di belakang orang"; ikon: "gambar"; on: !!root.a.person; onClicked: root.ed.atur("person", !root.a.person) }
                    Geser { label: "Latar polos"; to: 100; value: root.a.cutout || 0; onDipasang: v => root.ed.atur("cutout", v) }
                    Txt { dim: true; font.pixelSize: 12; Layout.fillWidth: true; text: "Untuk latar polos seperti studio atau layar warna. Naikkan sampai latarnya hilang." }
                    Judul { text: "Potong dan arah" }
                    Repeater { model: ["Kiri", "Atas", "Kanan", "Bawah"]; delegate: Geser { required property string modelData; required property int index; label: modelData; to: 90; satuan: "%"; value: Math.round((root.a.crop || [0, 0, 0, 0])[index] * 100)
                        onDipasang: v => { const c = root.a.crop.slice(); c[index] = v / 100; if (c[0] + c[2] < 0.92 && c[1] + c[3] < 0.92) root.ed.atur("crop", c) } } }
                    GrupAlir { Layout.fillWidth: true
                        Btn { text: "Putar 90°"; onClicked: root.ed.ubah((d, h) => { const l = h.layers.find(l => l.id === root.ed.sel); l.adj = Object.assign({}, l.adj || {}, {rotate: ((root.a.rotate || 0) + 90) % 360}); [l.w, l.h] = [l.h, l.w] }) }
                        Btn { text: "Flip horizontal"; on: !!root.a.flip_h; onClicked: root.ed.atur("flip_h", !root.a.flip_h) }
                        Btn { text: "Flip vertikal"; on: !!root.a.flip_v; onClicked: root.ed.atur("flip_v", !root.a.flip_v) } }
                    Judul { text: "Penyesuaian" }
                    Repeater {
                        model: [["Kecerahan", "brightness", -100], ["Eksposur", "exposure", -100], ["Kontras", "contrast", -100], ["Area terang", "highlights", -100], ["Area gelap", "shadows", -100], ["Suhu", "temperature", -100], ["Tint", "tint", -100], ["Kesegaran", "vibrance", -100], ["Saturasi", "saturation", -100], ["Pergeseran", "hue", -100], ["Tajam", "sharpen", 0], ["Kabur", "blur", 0], ["Bintik", "grain", 0], ["Vignette", "vignette", 0]]
                        delegate: Geser { required property var modelData; label: modelData[0]; from: modelData[2]; to: 100; nol: 0; value: root.a[modelData[1]] || 0; onDipasang: v => root.ed.atur(modelData[1], v) }
                    }
                    Btn { text: "Kembalikan foto asli"; onClicked: root.p({adj: {}}) }
                }
            }
        }
    }
}
