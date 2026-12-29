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
    property bool gunting: false
    property bool garisX: false
    property bool garisY: false
    property string panel: "Media"
    property var media: []
    property bool tonton: false
    readonly property var item: { for (const [j, l] of [["video", doc.video], ["overlay", doc.overlay], ["audio", doc.audio], ["text", doc.text]]) { const m = l.find(x => x.id === sel); if (m) return {jenis: j, m: m} } return null }
    readonly property var klipDiJarum: doc.video.find(v => t >= v.start && t < v.start + v.dur) || null
    readonly property var klipVideo: item && item.jenis === "video" ? item.m : klipDiJarum
    focus: visible

    function terima(r) { if (!r || !r.doc) return; doc = r.doc; durasi = r.duration; bisaUrung = r.undo; bisaUlang = r.redo; if (!judul.activeFocus) judul.text = r.title || judul.text; rev++; if (t > durasi) t = durasi }
    function aksi(n, a) { const r = Store.call(n, a); terima(r); return r }
    function muat() { terima(Store.coba("editor.get")) }
    function set(id, p) { aksi("editor.set", {id: id, props: p}) }
    function setFx(id, p) { aksi("editor.set", {id: id, props: {fx: p}}) }
    function lompat(x) { t = Math.max(0, Math.min(durasi, x)) }
    function putar() { if (!main && t >= durasi - 0.03) t = 0; main = !main && durasi > 0 }
    function tambah(p) { if (!media.includes(p)) media = [p].concat(media); aksi("editor.add", {path: p, t: t}) }
    function tambahDi(p, w) { if (!media.includes(p)) media = [p].concat(media); aksi("editor.add", {path: p, t: w}) }
    function pilihMedia() { fd.jenis = "media"; fd.guna = "media"; fd.open() }
    function teksBaru(p) { const lama = doc.text.map(x => x.id); aksi("editor.text", {t: t}); const b = doc.text.find(x => !lama.includes(x.id)); if (b) { sel = b.id; if (p) set(b.id, p) } }
    function hapus() { if (sel) { const s = sel; sel = 0; aksi("editor.delete", {id: s}) } }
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
        else if (e.key === Qt.Key_S || e.key === Qt.Key_B) belah()
        else if (e.key === Qt.Key_Delete || e.key === Qt.Key_Backspace) hapus()
        else if (e.key === Qt.Key_Left) lompat(t - (s ? 1 : f))
        else if (e.key === Qt.Key_Right) lompat(t + (s ? 1 : f))
        else if (e.key === Qt.Key_Home) lompat(0)
        else if (e.key === Qt.Key_End) lompat(durasi)
        else if (e.key === Qt.Key_M) aksi("editor.marker", {t: t})
        else if (e.key === Qt.Key_T) teksBaru()
        else ok = false
        e.accepted = ok
    }
    DropArea { anchors.fill: parent; keys: ["text/uri-list"]; onDropped: d => { for (const u of d.urls) root.tambah(Store.call("file.path", {path: u.toString()})) } }
    PilihBerkas {
        id: fd; property string guna; fileMode: guna === "media" ? FileDialog.OpenFiles : FileDialog.OpenFile
        onDipilih: p => { if (guna === "lapis") root.aksi("editor.overlay", {path: p, t: root.t}); else if (guna === "srt") root.aksi("editor.captions", {path: p}); else if (guna === "lut") root.setFx(root.klipVideo.id, {lut: p}); else root.tambah(p) }
    }

    component Menu2: Menu {
        id: mn
        padding: 5
        background: Rectangle { implicitWidth: 250; color: Theme.raised; radius: 9; border.color: Theme.line }
        delegate: MenuItem {
            id: mi
            implicitHeight: 32
            contentItem: Text { text: mi.text; color: mi.enabled ? Theme.text : Theme.faint; font.pixelSize: 13; leftPadding: mi.checkable ? 20 : 6; verticalAlignment: Text.AlignVCenter }
            indicator: Ikon { visible: mi.checked; name: "cek"; size: 13; x: 8; anchors.verticalCenter: parent.verticalCenter }
            background: Rectangle { radius: 6; color: mi.highlighted ? Theme.hover : "transparent" }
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
                Btn { flat2: true; ikon: "kiri"; tip: "Kembali"; onClicked: Store.page = "Klip" }
                TextField {
                    id: judul
                    Layout.preferredWidth: 210; placeholderText: "Judul video"; placeholderTextColor: Theme.faint; color: Theme.text; font.pixelSize: 15; font.weight: Font.DemiBold; selectByMouse: true
                    background: Rectangle { radius: 6; color: judul.activeFocus || judul.hovered ? Theme.bg : "transparent"; border.color: judul.activeFocus ? Theme.accent : "transparent" }
                    onAccepted: root.forceActiveFocus()
                }
                MenuBtn { text: "Proyek"; isi: Menu2 {
                    Action { text: "Proyek baru"; onTriggered: { root.sel = 0; root.aksi("editor.new"); judul.text = "" } }
                    Action { text: "Tambah media…"; onTriggered: root.pilihMedia() }
                    Action { text: "Impor subtitle SRT…"; onTriggered: { fd.jenis = "teks"; fd.guna = "srt"; fd.open() } }
                    Action { text: "Simpan subtitle SRT"; onTriggered: root.aksi("editor.export_srt") }
                    Action { text: "Simpan gambar di jarum"; onTriggered: root.aksi("editor.save_frame", {t: root.t}) } } }
                MenuBtn { text: "Klip"; isi: Menu2 {
                    Action { text: "Belah di jarum (S)"; onTriggered: root.belah() }
                    Action { text: "Gandakan (Ctrl+D)"; enabled: root.sel > 0; onTriggered: root.aksi("editor.duplicate", {id: root.sel}) }
                    Action { text: "Pisahkan suara"; enabled: !!root.klipVideo && root.klipVideo.has_audio; onTriggered: root.aksi("editor.detach", {id: root.klipVideo.id}) }
                    Action { text: "Bekukan gambar di jarum"; enabled: !!root.klipDiJarum; onTriggered: root.aksi("editor.freeze", {t: root.t}) }
                    Action { text: "Belah di tiap pergantian adegan"; enabled: !!root.klipVideo; onTriggered: root.aksi("editor.scenes", {id: root.klipVideo.id}) }
                    Action { text: "Buang jeda hening"; enabled: !!root.klipVideo; onTriggered: root.aksi("editor.silence", {id: root.klipVideo.id}) }
                    Action { text: "Hapus (Delete)"; enabled: root.sel > 0; onTriggered: root.hapus() } } }
                MenuBtn { text: "Timeline"; isi: Menu2 {
                    Action { text: "Pasang atau cabut penanda (M)"; onTriggered: root.aksi("editor.marker", {t: root.t}) }
                    Action { text: "Tandai ketukan musik"; enabled: !!root.item && root.item.jenis === "audio"; onTriggered: root.aksi("editor.beats", {id: root.sel}) }
                    Action { text: "Hapus semua penanda"; onTriggered: root.aksi("editor.clear_markers") }
                    Action { text: "Menempel ke tepi klip"; checkable: true; checked: root.magnet; onTriggered: root.magnet = !root.magnet }
                    Action { text: "Tampilkan seluruh timeline"; onTriggered: lin.pas() } } }
                Item { Layout.fillWidth: true }
                BusyIndicator { running: Store.preparing; visible: running; implicitWidth: 26; implicitHeight: 26; palette.dark: Theme.accent }
                Txt { visible: Store.preparing || (!!Store.job && Store.job.kind === "export"); dim: true; font.pixelSize: 12; text: Store.job && Store.job.kind === "export" ? Store.job.label : "Menyiapkan…" }
                Pilih { implicitWidth: 150; value: root.doc.w + "x" + root.doc.h; opsi: [{id: "1080x1920", name: "9:16 Shorts, Reels"}, {id: "1080x1080", name: "1:1 Kotak"}, {id: "1080x1350", name: "4:5 Feed"}, {id: "1920x1080", name: "16:9 YouTube"}]; onDipilih: i => { const [w, h] = i.split("x"); root.aksi("editor.canvas", {w: +w, h: +h}) } }
                Btn { flat2: true; ikon: "urung"; tip: "Urungkan (Ctrl+Z)"; enabled: root.bisaUrung; onClicked: root.aksi("editor.undo") }
                Btn { flat2: true; ikon: "ulang"; tip: "Ulangi (Ctrl+Shift+Z)"; enabled: root.bisaUlang; onClicked: root.aksi("editor.redo") }
                Btn { text: "Tonton hasil"; tip: "Render cepat dengan transisi dan teks yang sebenarnya"; enabled: root.durasi > 0 && !Store.preparing; onClicked: root.aksi("editor.preview") }
                Btn { id: eks; text: "Ekspor"; primary: true; ikon: "unduh"; enabled: root.durasi > 0 && !Store.job; onClicked: ekspor.popup(eks, 0, eks.height + 4)
                    Menu2 { id: ekspor
                        Action { text: "Video MP4 ke halaman Klip"; onTriggered: root.keluar("") }
                        Action { text: "GIF"; onTriggered: root.keluar("gif") }
                        Action { text: "Suara saja MP3"; onTriggered: root.keluar("mp3") } } }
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
                            model: [["Media", "gambar"], ["Teks", "teks"], ["Subtitle", "subtitle"], ["Suara", "suara"], ["Lapisan", "lapis"], ["Rekam", "kamera"]]
                            delegate: AbstractButton {
                                id: rb
                                required property var modelData
                                width: 60; height: 52; hoverEnabled: true
                                Accessible.name: modelData[0]
                                onClicked: root.panel = root.panel === modelData[0] ? "" : modelData[0]
                                readonly property bool on: root.panel === modelData[0]
                                background: Rectangle { radius: 8; color: rb.on ? Theme.accentSoft : rb.hovered ? Theme.hover : "transparent"; border.width: rb.visualFocus ? 2 : 0; border.color: Theme.accent }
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
                        Btn { flat2: true; ikon: "kiri"; tip: "Mundur satu gambar"; onClicked: root.lompat(root.t - 1 / 30) }
                        Btn { flat2: true; ikon: root.main ? "jeda" : "main"; tip: "Putar (Spasi)"; onClicked: root.putar() }
                        Btn { flat2: true; ikon: "kanan"; tip: "Maju satu gambar"; onClicked: root.lompat(root.t + 1 / 30) }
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
                        Btn { flat2: true; ikon: "tangan"; tip: "Pilih dan geser"; on: !root.gunting; onClicked: root.gunting = false }
                        Btn { flat2: true; ikon: "gunting"; tip: "Gunting: klik klip untuk memotong"; on: root.gunting; onClicked: root.gunting = true }
                        Btn { flat2: true; ikon: "belah"; tip: "Belah di jarum (S)"; onClicked: root.belah() }
                        Btn { flat2: true; ikon: "salin"; tip: "Gandakan (Ctrl+D)"; enabled: root.sel > 0; onClicked: root.aksi("editor.duplicate", {id: root.sel}) }
                        Btn { flat2: true; ikon: "hapus"; tip: "Hapus (Delete)"; enabled: root.sel > 0; onClicked: root.hapus() }
                        Btn { flat2: true; ikon: "bendera"; tip: "Penanda (M)"; onClicked: root.aksi("editor.marker", {t: root.t}) }
                        Btn { flat2: true; text: "Magnet"; tip: "Klip menempel ke tepi, penanda, dan jarum"; on: root.magnet; onClicked: root.magnet = !root.magnet }
                        Item { Layout.fillWidth: true }
                        Btn { flat2: true; ikon: "kurang"; tip: "Perkecil"; onClicked: lin.perbesar(1 / 1.4, 100) }
                        Btn { flat2: true; ikon: "tambah"; tip: "Perbesar"; onClicked: lin.perbesar(1.4, 100) }
                        Btn { flat2: true; text: "Pas"; tip: "Tampilkan semua"; onClicked: lin.pas() }
                    }
                }
                Linimasa { id: lin; ed: root; Layout.fillWidth: true; Layout.fillHeight: true }
            }
        }
    }
    function keluar(f) { if (!judul.text.trim()) { judul.forceActiveFocus(); Store.gagal("Isi judul videonya dulu"); return } aksi("editor.export", {title: judul.text.trim(), format: f}) }
    Rectangle {
        anchors.fill: parent; visible: root.tonton; color: "#e0000000"; z: 20
        MouseArea { anchors.fill: parent; onClicked: root.tonton = false; onWheel: {} }
        Player { path: root.tonton ? root.jadi || "" : ""; anchors.centerIn: parent; height: Math.min(parent.height - 100, (parent.width - 60) * root.doc.h / root.doc.w); width: height * root.doc.w / root.doc.h; onPathChanged: if (path) Qt.callLater(main) }
        Btn { anchors { right: parent.right; top: parent.top; margins: 20 } text: "Tutup"; ikon: "tutup"; onClicked: root.tonton = false }
    }
}
