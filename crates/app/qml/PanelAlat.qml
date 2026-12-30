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
                Btn { text: "Tambah video, foto, audio"; ikon: "unggah"; primary: true; Layout.fillWidth: true; onClicked: root.ed.pilihMedia() }
                Txt { visible: !berkasMedia.count; text: "Atau seret berkas langsung ke jendela."; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
                Repeater {
                    id: berkasMedia
                    model: { const s = root.ed.media.slice(); for (const v of root.ed.doc.video) if (v.src && !s.includes(v.src)) s.push(v.src); return s }
                    delegate: RowLayout {
                        required property string modelData
                        Layout.fillWidth: true
                        Txt { text: Theme.berkas(modelData); font.pixelSize: 13; Layout.fillWidth: true; elide: Text.ElideMiddle; wrapMode: Text.NoWrap }
                        Btn { flat2: true; ikon: "tambah"; tip: "Tambah di playhead"; onClicked: root.ed.tambah(modelData) }
                        Btn { flat2: true; ikon: "lapis"; tip: "Tambah sebagai overlay"; visible: !/\.(mp3|wav|m4a|aac|ogg|flac|opus)$/i.test(modelData); onClicked: root.ed.aksi("editor.overlay", {path: modelData, t: root.ed.t}) }
                    }
                }
                Txt { visible: Store.clips.some(c => c.editable); text: "Buka dari klip"; dim: true; font.pixelSize: 13; Layout.topMargin: 10 }
                Repeater { model: Store.clips.filter(c => c.editable).slice(0, 8); delegate: Btn { required property var modelData; Layout.fillWidth: true; flat2: true; text: (modelData.title || "Tanpa judul").slice(0, 34); onClicked: { root.ed.sel = 0; root.ed.aksi("editor.open", {id: modelData.id}) } } }
            }

            ColumnLayout {
                visible: root.ed.panel === "Teks"; spacing: 8; Layout.fillWidth: true
                component Contoh: AbstractButton {
                    id: tb
                    required property var modelData
                    readonly property var p: modelData.props
                    readonly property var g: p.style || ({})
                    Layout.fillWidth: true; implicitHeight: 52; hoverEnabled: true
                    Accessible.name: modelData.name
                    onClicked: root.ed.teksTemplate(modelData.id)
                    background: Rectangle { radius: Theme.r; color: tb.hovered ? Theme.hover : Theme.bg; border.color: tb.visualFocus ? Theme.accent : Theme.line }
                    Rectangle { anchors { fill: tt; margins: -6 } visible: !!tb.g.boxed; color: tb.g.boxed || "transparent"; radius: (tb.g.round || 0) / 100 * height / 2 }
                    Text { id: tt; anchors.centerIn: parent; width: Math.min(implicitWidth, parent.width - 24); elide: Text.ElideRight; text: tb.modelData.name; color: tb.p.color; style: tb.g.glow ? Text.Outline : Text.Normal; styleColor: tb.g.glow_color || "transparent"; font { family: tb.g.font || "Inter"; pixelSize: 19; weight: tb.g.font === "Bangers" ? Font.Normal : Font.Bold } }
                }
                Txt { visible: punya.count > 0; text: "Template kamu"; dim: true; font.pixelSize: 13 }
                Repeater { id: punya; model: Store.settings.text_styles || []
                    delegate: RowLayout { id: pn; required property var modelData; Layout.fillWidth: true; spacing: 6
                        Contoh { modelData: pn.modelData }
                        Btn { flat2: true; ikon: "hapus"; tip: "Hapus template"; onClicked: Store.call("editor.delete_text_style", {template: pn.modelData.id}) } } }
                Txt { visible: punya.count > 0; text: "Bawaan"; dim: true; font.pixelSize: 13 }
                Repeater { model: Store.catalog.text_templates; delegate: Contoh {} }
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
                        Btn { text: "Polos"; onClicked: root.gayaTakarir({color: "#ffffff", outline: true, pop: false, style: {anim: "", boxed: "", font: ""}}) }
                        Btn { text: "Kinetik"; onClicked: root.gayaTakarir({color: "#ffffff", outline: true, pop: false, style: {anim: "kinetik", font: "Bangers", boxed: ""}}) }
                        Btn { text: "Karaoke"; onClicked: root.gayaTakarir({color: "#ffffff", outline: true, pop: false, style: {anim: "karaoke", boxed: ""}}) }
                        Btn { text: "Kotak"; onClicked: root.gayaTakarir({color: "#ffffff", outline: false, pop: false, style: {anim: "", boxed: "#14100d"}}) }
                        Btn { readonly property bool ada: root.takarir.some(t => t.style.accent && t.style.accent.length); text: "Sorot kata penting"; on: ada; onClicked: root.ed.aksi("editor.keywords", {on: !ada}) } }
                    Pilih { Layout.fillWidth: true; value: "-"; opsi: [{id: "-", name: "Pakai template teks"}].concat(Store.catalog.text_templates.filter(x => !x.props.style || !x.props.style.timer), Store.settings.text_styles || []); onDipilih: i => { if (i !== "-") root.ed.aksi("editor.text_style", {template: i}); Qt.callLater(sync) } }
                    Geser { label: "Ukuran"; from: 30; to: 160; value: root.takarir[0] ? root.takarir[0].size : 78; onDipasang: v => root.gayaTakarir({size: v}) }
                    Geser { label: "Posisi"; from: 5; to: 95; value: root.takarir[0] ? Math.round(root.takarir[0].y * 100) : 78; satuan: "%"; onDipasang: v => root.gayaTakarir({y: v / 100}) }
                    Txt { text: "Dua bahasa"; dim: true; font.pixelSize: 13; Layout.topMargin: 6 }
                    Flow { Layout.fillWidth: true; spacing: 6
                        Btn { text: "Terjemahkan"; ikon: "kilau"; enabled: !Store.preparing; tip: "Memakai akun AI yang tersambung di komputermu"; onClicked: root.ed.aksi("editor.translate", {lang: bhs.text || "Inggris"}) }
                        Btn { text: "Impor terjemahan"; onClicked: { root.berkas.jenis = "teks"; root.berkas.guna = "srt2"; root.berkas.open() } } }
                    Isian { id: bhs; placeholder: "Bahasa tujuan, misalnya Inggris" }
                    Txt { text: "Edit lewat transkrip"; dim: true; font.pixelSize: 13; Layout.topMargin: 6 }
                    Txt { text: "Buang satu baris di sini, dan bagian videonya ikut terpotong. Klik jam untuk membuang kata tertentu."; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
                    Flow { Layout.fillWidth: true; spacing: 6
                        Btn { text: "Buang ehm dan hmm"; ikon: "gunting"; enabled: !Store.preparing; onClicked: root.ed.aksi("editor.fillers") } }
                    Repeater {
                        model: root.takarir.length
                        delegate: ColumnLayout {
                            id: br
                            required property int index
                            readonly property var m: root.takarir[index] || ({id: 0, start: 0, text: "", style: {}})
                            readonly property bool pilih: root.ed.sel === m.id
                            property var kata: []
                            onPilihChanged: kata = []
                            onMChanged: kata = []
                            Layout.fillWidth: true; spacing: 4
                            RowLayout { Layout.fillWidth: true; spacing: 6
                                Btn { flat2: true; on: br.pilih; text: Theme.jam(br.m.start); onClicked: { root.ed.sel = br.m.id; root.ed.lompat(br.m.start + 0.02) } }
                                Isian { text: br.m.text; onSelesai: t => { if (t !== br.m.text) root.ed.set(br.m.id, {text: t}) } }
                                Btn { flat2: true; ikon: "hapus"; tip: "Buang baris ini dan videonya"; onClicked: root.ed.aksi("editor.cut_text", {ids: [br.m.id]}) } }
                            Isian { visible: !!br.m.style.second; text: br.m.style.second || ""; onSelesai: t => { if (t !== br.m.style.second) root.ed.set(br.m.id, {style: {second: t}}) } }
                            Flow { visible: br.pilih; Layout.fillWidth: true; spacing: 4
                                Repeater { model: br.pilih ? br.m.text.split(/\s+/).filter(x => x) : []
                                    delegate: Btn { required property string modelData; required property int index; text: modelData; on: br.kata.includes(index); onClicked: br.kata = on ? br.kata.filter(i => i !== index) : br.kata.concat([index]) } }
                                Btn { visible: br.kata.length > 0; primary: true; ikon: "gunting"; text: "Buang " + br.kata.length + " kata"; onClicked: root.ed.aksi("editor.cut_words", {id: br.m.id, words: br.kata}) } }
                        }
                    }
                }
            }

            ColumnLayout {
                visible: root.ed.panel === "Audio"; spacing: 10; Layout.fillWidth: true
                Btn { text: "Tambah musik atau audio"; ikon: "unggah"; primary: true; Layout.fillWidth: true; onClicked: { root.berkas.jenis = "suara"; root.berkas.guna = "media"; root.berkas.open() } }
                Btn { text: "Rekam voice over"; ikon: "mik"; Layout.fillWidth: true; onClicked: root.ed.panel = "Rekam" }
                Txt { text: "Pakai musik yang memang boleh kamu pakai. Klik klip di timeline untuk mengatur volume, equalizer, voice changer, dan efek suaranya."; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
                Txt { text: "Mixer"; bold: true; font.pixelSize: 13 }
                Repeater { model: [["video", "Video"], ["overlay", "Overlay"], ["audio", "Audio"]]
                    delegate: RowLayout { id: mr; required property var modelData; Layout.fillWidth: true; spacing: 4
                        Geser { lebarLabel: 52; label: mr.modelData[1]; from: -40; to: 12; nol: 0; satuan: " dB"; value: root.ed.trek[mr.modelData[0]].gain_db; onDipasang: v => root.ed.aksi("editor.track", {track: mr.modelData[0], gain_db: v}) }
                        Btn { flat2: true; ikon: root.ed.trek[mr.modelData[0]].mute ? "senyap" : "speaker"; tip: "Mute track " + mr.modelData[1]; on: root.ed.trek[mr.modelData[0]].mute; onClicked: root.ed.aksi("editor.track", {track: mr.modelData[0], key: "mute", on: !on}) } } }
                Txt { text: "Volume hasil akhir"; dim: true; font.pixelSize: 13 }
                Pilih { Layout.fillWidth: true; value: root.ed.doc.loudness || ""; opsi: Store.catalog.louds || []; onDipilih: i => root.ed.aksi("editor.loudness", {id: i}) }
                Txt { text: "Text to speech"; bold: true; font.pixelSize: 13 }
                Isian { id: bicara; multi: true; tinggi: 70; placeholder: "Tulis kalimat yang mau dibacakan"; property var mesin: root.ed.panel === "Audio" ? Store.coba("editor.voices", {}) || [] : [] }
                Pilih { id: mesinSuara; visible: bicara.mesin.length > 1; Layout.fillWidth: true; property string kini: bicara.mesin.length ? bicara.mesin[0].id : ""; value: kini; opsi: bicara.mesin; onDipilih: i => kini = i }
                Btn { text: "Bacakan di playhead"; ikon: "mik"; Layout.fillWidth: true; enabled: bicara.mesin.length > 0; onClicked: root.ed.aksi("editor.speak", {text: bicara.text, t: root.ed.t, engine: mesinSuara.kini}) }
                Txt { visible: !bicara.mesin.length; text: "Belum ada pembaca teks di komputer ini. Pasang eSpeak NG (gratis), atau isi perintah VoxCPM2 di Pengaturan."; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
            }

            ColumnLayout {
                visible: root.ed.panel === "Overlay"; spacing: 10; Layout.fillWidth: true
                Btn { text: "Tambah gambar, logo, video"; ikon: "unggah"; primary: true; Layout.fillWidth: true; onClicked: { root.berkas.jenis = "media"; root.berkas.guna = "lapis"; root.berkas.open() } }
                Txt { text: "GIF beranimasi juga bisa. Gerakannya diulang selama klip tampil."; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
                Txt { text: "Emoji"; dim: true; font.pixelSize: 13 }
                Flow { Layout.fillWidth: true; spacing: 2
                    Repeater { model: Store.catalog.emoji; delegate: AbstractButton {
                        id: em
                        required property string modelData
                        width: 34; height: 34; hoverEnabled: true
                        Accessible.name: "Tambah emoji " + modelData
                        onClicked: root.ed.aksi("editor.overlay", {emoji: modelData, t: root.ed.t})
                        background: Rectangle { radius: 6; color: em.hovered || em.visualFocus ? Theme.hover : "transparent" }
                        contentItem: Text { text: em.modelData; font.pixelSize: 21; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter } } } }
                Btn { text: "Adjustment layer"; ikon: "lapis"; Layout.fillWidth: true; onClicked: root.ed.adjustmentBaru() }
                Isian { id: emo; label: "Emoji lain"; placeholder: "Tempel satu emoji"; pilihan: Btn { text: "Tambah"; enabled: emo.text !== ""; onClicked: { root.ed.aksi("editor.overlay", {emoji: emo.text, t: root.ed.t}); emo.text = "" } } }
                Txt { text: "Bentuk"; dim: true; font.pixelSize: 13 }
                Flow { Layout.fillWidth: true; spacing: 6
                    Repeater { model: Store.catalog.shapes; delegate: Btn { required property var modelData; text: modelData.name; onClicked: root.ed.aksi("editor.overlay", {shape: modelData.id, t: root.ed.t}) } } }
            }
            Rekam { visible: root.ed.panel === "Rekam"; Layout.fillWidth: true; aktif: visible && root.visible; onJadi: (p, lapis) => { if (lapis) root.ed.aksi("editor.overlay", {path: p, t: mulai}); else root.ed.tambahDi(p, mulai) } property real mulai: 0; onMulaiRekam: { mulai = root.ed.t; if (mode === "suara") root.ed.main = root.ed.durasi > 0 } onBerhenti: root.ed.main = false }
        }
    }
}
