import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import openklip

// Isi panel kiri editor video.
Rectangle {
    id: root
    property var ed
    property var berkas
    color: Theme.panel
    readonly property var takarir: ed.doc.text.filter(t => t.style && t.style.caption)
    function gayaTakarir(p) { ed.aksi("editor.caption_style", {props: p}) }
    Flickable {
        anchors { fill: parent; margins: 14 }
        contentHeight: isi.implicitHeight; clip: true; boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}
        ColumnLayout {
            id: isi
            width: parent.width
            spacing: 10
            Txt { text: root.ed.panel; bold: true; font.pixelSize: 15 }

            ColumnLayout {
                visible: root.ed.panel === "Media"; spacing: 10; Layout.fillWidth: true
                Btn { text: "Tambah video, foto, suara"; ikon: "unggah"; primary: true; Layout.fillWidth: true; onClicked: root.ed.pilihMedia() }
                Txt { visible: !berkasMedia.count; text: "Atau seret berkas langsung ke jendela."; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
                Repeater {
                    id: berkasMedia
                    model: { const s = root.ed.media.slice(); for (const v of root.ed.doc.video) if (v.src && !s.includes(v.src)) s.push(v.src); return s }
                    delegate: RowLayout {
                        required property string modelData
                        Layout.fillWidth: true
                        Txt { text: modelData.split(/[\/\\]/).pop(); font.pixelSize: 13; Layout.fillWidth: true; elide: Text.ElideMiddle; wrapMode: Text.NoWrap }
                        Btn { flat2: true; ikon: "tambah"; tip: "Tambah di jarum"; onClicked: root.ed.tambah(modelData) }
                        Btn { flat2: true; ikon: "lapis"; tip: "Tumpuk di atas video"; visible: !/\.(mp3|wav|m4a|aac|ogg|flac|opus)$/i.test(modelData); onClicked: root.ed.aksi("editor.overlay", {path: modelData, t: root.ed.t}) }
                    }
                }
                Txt { visible: Store.clips.some(c => c.editable); text: "Buka dari klip"; dim: true; font.pixelSize: 13; Layout.topMargin: 10 }
                Repeater { model: Store.clips.filter(c => c.editable).slice(0, 8); delegate: Btn { required property var modelData; Layout.fillWidth: true; flat2: true; text: (modelData.title || "Tanpa judul").slice(0, 34); onClicked: { root.ed.sel = 0; root.ed.aksi("editor.open", {id: modelData.id}) } } }
            }

            ColumnLayout {
                visible: root.ed.panel === "Teks"; spacing: 8; Layout.fillWidth: true
                Repeater {
                    model: [
                        {n: "Judul", p: {text: "Judul di sini", size: 120, y: 0.3, pop: true}, c: "#ffffff", s: 22}, {n: "Teks kuning", p: {text: "Kata penting", size: 100, color: "#ffd60a", pop: true}, c: "#ffd60a", s: 20},
                        {n: "Label merah", p: {text: "BREAKING", size: 74, style: {boxed: "#d62828", anim: "slide"}}, c: "#ffffff", s: 16, b: "#d62828"}, {n: "Label putih", p: {text: "Tahukah kamu", size: 70, color: "#14100d", style: {boxed: "#ffffff", anim: "fade"}}, c: "#14100d", s: 16, b: "#ffffff"},
                        {n: "Efek ketik", p: {text: "Muncul satu per satu", size: 80, style: {anim: "type"}}, c: "#ffffff", s: 16}, {n: "Kata menyala", p: {text: "kata demi kata menyala", size: 84, style: {anim: "karaoke"}}, c: "#ffd60a", s: 16},
                        {n: "Hitung mundur", p: {text: "", size: 130, style: {timer: "down"}}, c: "#ffffff", s: 20}, {n: "Stopwatch", p: {text: "", size: 100, style: {timer: "up"}}, c: "#ffffff", s: 18}]
                    delegate: AbstractButton {
                        id: tb
                        required property var modelData
                        Layout.fillWidth: true; implicitHeight: 52; hoverEnabled: true
                        Accessible.name: modelData.n
                        onClicked: root.ed.teksBaru(modelData.p)
                        background: Rectangle { radius: 8; color: tb.hovered ? Theme.hover : Theme.bg; border.color: tb.visualFocus ? Theme.accent : Theme.line }
                        Rectangle { anchors { fill: tt; margins: -6 } visible: !!tb.modelData.b; color: tb.modelData.b || "transparent" }
                        Text { id: tt; anchors.centerIn: parent; text: tb.modelData.n; color: tb.modelData.c; font { pixelSize: tb.modelData.s; weight: Font.Bold } }
                    }
                }
            }

            ColumnLayout {
                visible: root.ed.panel === "Subtitle"; spacing: 10; Layout.fillWidth: true
                readonly property bool bisa: Store.tools.some(t => t.id === "whisper" && t.ok)
                Btn { text: "Buat dari ucapan"; primary: true; ikon: "kilau"; Layout.fillWidth: true; enabled: parent.bisa && root.ed.durasi > 0 && !Store.preparing; onClicked: root.ed.aksi("editor.transcribe") }
                Btn { visible: !parent.bisa; text: "Pasang Teks otomatis"; Layout.fillWidth: true; onClicked: Store.buka("Pengaturan", "Alat") }
                Btn { text: "Impor SRT atau VTT"; Layout.fillWidth: true; onClicked: { root.berkas.jenis = "teks"; root.berkas.guna = "srt"; root.berkas.open() } }
                ColumnLayout {
                    visible: root.takarir.length > 0; Layout.fillWidth: true; spacing: 8
                    Txt { text: "Gaya semua subtitle"; dim: true; font.pixelSize: 13; Layout.topMargin: 6 }
                    Flow { Layout.fillWidth: true; spacing: 6
                        Btn { text: "Polos"; onClicked: root.gayaTakarir({color: "#ffffff", outline: true, pop: false, style: {anim: "", boxed: ""}}) }
                        Btn { text: "Kuning"; onClicked: root.gayaTakarir({color: "#ffd60a", outline: true, pop: true, style: {anim: "", boxed: ""}}) }
                        Btn { text: "Menyala"; onClicked: root.gayaTakarir({color: "#ffffff", outline: true, pop: false, style: {anim: "karaoke", boxed: ""}}) }
                        Btn { text: "Kotak"; onClicked: root.gayaTakarir({color: "#ffffff", outline: false, pop: false, style: {anim: "", boxed: "#14100d"}}) } }
                    Geser { label: "Ukuran"; from: 30; to: 160; value: root.takarir[0] ? root.takarir[0].size : 78; onDipasang: v => root.gayaTakarir({size: v}) }
                    Geser { label: "Posisi"; from: 5; to: 95; value: root.takarir[0] ? Math.round(root.takarir[0].y * 100) : 78; satuan: "%"; onDipasang: v => root.gayaTakarir({y: v / 100}) }
                    Txt { text: "Transkrip"; dim: true; font.pixelSize: 13; Layout.topMargin: 6 }
                    Repeater {
                        model: root.takarir
                        delegate: RowLayout {
                            required property var modelData
                            Layout.fillWidth: true; spacing: 6
                            Btn { flat2: true; text: Theme.jam(modelData.start); onClicked: { root.ed.sel = modelData.id; root.ed.lompat(modelData.start + 0.02) } }
                            Isian { text: modelData.text; onSelesai: t => { if (t !== modelData.text) root.ed.set(modelData.id, {text: t}) } }
                        }
                    }
                }
            }

            ColumnLayout {
                visible: root.ed.panel === "Suara"; spacing: 10; Layout.fillWidth: true
                Btn { text: "Tambah musik atau suara"; ikon: "unggah"; primary: true; Layout.fillWidth: true; onClicked: { root.berkas.jenis = "suara"; root.berkas.guna = "media"; root.berkas.open() } }
                Btn { text: "Rekam sulih suara"; ikon: "mik"; Layout.fillWidth: true; onClicked: root.ed.panel = "Rekam" }
                Txt { text: "Pakai musik yang memang boleh kamu pakai. Klik klip suara di timeline untuk mengatur volume, fade, dan musik yang mengecil saat ada orang bicara."; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
            }

            ColumnLayout {
                visible: root.ed.panel === "Lapisan"; spacing: 10; Layout.fillWidth: true
                Btn { text: "Tambah gambar, logo, video"; ikon: "unggah"; primary: true; Layout.fillWidth: true; onClicked: { root.berkas.jenis = "media"; root.berkas.guna = "lapis"; root.berkas.open() } }
                Txt { text: "Bentuk"; dim: true; font.pixelSize: 13 }
                Flow { Layout.fillWidth: true; spacing: 6
                    Repeater { model: Store.catalog.shapes; delegate: Btn { required property var modelData; text: modelData.name; onClicked: root.ed.aksi("editor.overlay", {shape: modelData.id, t: root.ed.t}) } } }
            }
            Rekam { visible: root.ed.panel === "Rekam"; Layout.fillWidth: true; aktif: visible && root.visible; onJadi: (p, lapis) => { if (lapis) root.ed.aksi("editor.overlay", {path: p, t: mulai}); else root.ed.tambahDi(p, mulai) } property real mulai: 0; onMulaiRekam: { mulai = root.ed.t; if (mode === "suara") root.ed.main = root.ed.durasi > 0 } onBerhenti: root.ed.main = false }
        }
    }
}
