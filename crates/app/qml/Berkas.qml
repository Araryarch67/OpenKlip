import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import Qt.labs.folderlistmodel
import Qt.labs.platform as P
import openklip

// Pemilih berkas di dalam jendela OpenKlip, tidak bergantung pada desktop apa pun.
Popup {
    id: root
    property string title
    property var saring: []
    property string namaSaring
    property bool banyak: false
    property var pilihan: []
    property string folder: Store.folderAkhir || P.StandardPaths.writableLocation(P.StandardPaths.DownloadLocation).toString()
    signal dipilih(var daftar)
    readonly property var tempat: [["Downloads", "unduh", P.StandardPaths.DownloadLocation], ["Video", "klip", P.StandardPaths.MoviesLocation], ["Gambar", "gambar", P.StandardPaths.PicturesLocation],
        ["Musik", "suara", P.StandardPaths.MusicLocation], ["Dokumen", "daftar", P.StandardPaths.DocumentsLocation], ["Desktop", "layar", P.StandardPaths.DesktopLocation], ["Home", "rumah", P.StandardPaths.HomeLocation]]
    parent: Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(900, (parent ? parent.width : 900) - 60); height: Math.min(600, (parent ? parent.height : 600) - 60)
    modal: true; focus: true; padding: 0
    onOpened: { pilihan = []; daftar.forceActiveFocus() }
    function ke(u) { folder = u.toString(); pilihan = []; daftar.currentIndex = -1 }
    function jadi(l) { if (!l.length) return; Store.folderAkhir = folder; close(); dipilih(l) }
    function klik(i) { const u = fm.get(i, "fileUrl").toString(); if (banyak) pilihan = pilihan.includes(u) ? pilihan.filter(x => x !== u) : pilihan.concat([u]); else pilihan = [u] }
    function buka(i) { if (i < 0 || i >= fm.count) return; if (fm.isFolder(i)) ke(fm.get(i, "fileUrl")); else jadi(banyak && pilihan.length ? pilihan : [fm.get(i, "fileUrl").toString()]) }
    function ukuran(b) { return b >= 1e9 ? (b / 1e9).toFixed(1).replace(".", ",") + " GB" : b >= 1e6 ? Math.round(b / 1e6) + " MB" : Math.max(1, Math.round(b / 1e3)) + " KB" }
    Overlay.modal: Rectangle { color: "#99000000" }
    background: Rectangle { color: Theme.raised; radius: 28 }
    FolderListModel { id: fm; folder: root.folder; nameFilters: root.saring.length ? root.saring : ["*"]; caseSensitive: false; showDirsFirst: true; sortField: FolderListModel.Time }
    contentItem: ColumnLayout {
        spacing: 0
        RowLayout { Layout.margins: 20; Layout.bottomMargin: 12; spacing: 10
            Txt { text: root.title; bold: true; font.pixelSize: 20; Layout.fillWidth: true }
            Btn { flat2: true; ikon: "tutup"; tip: "Tutup"; onClicked: root.close() } }
        RowLayout { Layout.leftMargin: 20; Layout.rightMargin: 20; spacing: 8
            Btn { ikon: "atas"; tip: "Folder di atasnya"; enabled: fm.parentFolder.toString() !== ""; onClicked: root.ke(fm.parentFolder) }
            Isian { id: alamat; Layout.fillWidth: true; text: { const p = Store.coba("file.path", {path: root.folder}); return p || root.folder }
                onSelesai: t => { const u = Theme.url(t.trim()); if (t.trim() && u !== root.folder) root.ke(u) } } }
        RowLayout { Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 20; Layout.topMargin: 12; Layout.bottomMargin: 12; spacing: 14
            ColumnLayout { Layout.preferredWidth: 150; Layout.fillWidth: false; Layout.alignment: Qt.AlignTop; spacing: 2
                Repeater { model: root.tempat; delegate: Btn { required property var modelData
                    readonly property string u: P.StandardPaths.writableLocation(modelData[2]).toString()
                    Layout.fillWidth: true; flat2: true; on: root.folder === u; ikon: modelData[1]; text: modelData[0]; onClicked: root.ke(u) } } }
            Rectangle { Layout.fillWidth: true; Layout.fillHeight: true; radius: 16; color: Theme.bg
                ListView {
                    id: daftar
                    anchors { fill: parent; margins: 8 }
                    clip: true; model: fm; currentIndex: -1; activeFocusOnTab: true
                    ScrollBar.vertical: ScrollBar {}
                    Keys.onReturnPressed: root.buka(currentIndex)
                    Keys.onSpacePressed: if (currentIndex >= 0 && !fm.isFolder(currentIndex)) root.klik(currentIndex)
                    delegate: AbstractButton {
                        id: br
                        required property int index
                        required property string fileName
                        required property url fileUrl
                        required property bool fileIsDir
                        required property var fileSize
                        required property var fileModified
                        readonly property bool terpilih: root.pilihan.includes(fileUrl.toString())
                        width: ListView.view.width - 10; height: 44; hoverEnabled: true
                        Accessible.name: fileName
                        onClicked: { daftar.currentIndex = index; if (fileIsDir) root.ke(fileUrl); else root.klik(index) }
                        onDoubleClicked: if (!fileIsDir) root.jadi(root.banyak && root.pilihan.length > 1 ? root.pilihan : [fileUrl.toString()])
                        background: Rectangle { radius: 12; color: br.terpilih ? Theme.accentSoft : br.hovered || br.ListView.isCurrentItem && daftar.activeFocus ? Theme.hover : "transparent" }
                        contentItem: RowLayout { spacing: 12
                            Ikon { Layout.leftMargin: 8; name: br.terpilih ? "cek" : br.fileIsDir ? "kotak" : "daftar"; color: br.terpilih || br.fileIsDir ? Theme.accent : Theme.dim; size: 18 }
                            Txt { Layout.fillWidth: true; text: br.fileName; elide: Text.ElideMiddle; wrapMode: Text.NoWrap }
                            Txt { visible: !br.fileIsDir; dim: true; font.pixelSize: 12; text: root.ukuran(br.fileSize) }
                            Txt { Layout.rightMargin: 8; Layout.preferredWidth: 110; horizontalAlignment: Text.AlignRight; dim: true; font.pixelSize: 12; text: Theme.waktu(br.fileModified) } }
                    }
                }
                Txt { visible: fm.status === FolderListModel.Ready && !fm.count; anchors.centerIn: parent; width: parent.width - 60; horizontalAlignment: Text.AlignHCenter; dim: true
                    text: root.saring.length ? "Tidak ada berkas " + root.namaSaring.toLowerCase() + " di folder ini" : "Folder ini kosong" }
            }
        }
        RowLayout { Layout.margins: 20; Layout.topMargin: 0; spacing: 8
            Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; elide: Text.ElideRight; wrapMode: Text.NoWrap
                text: root.pilihan.length > 1 ? root.pilihan.length + " berkas dipilih" : root.pilihan.length ? decodeURIComponent(root.pilihan[0].split("/").pop()) : root.saring.length ? root.namaSaring + ": " + root.saring.join(" ").replace(/\*/g, "") : "" }
            Btn { text: "Batal"; flat2: true; onClicked: root.close() }
            Btn { text: "Pilih"; primary: true; enabled: root.pilihan.length > 0; onClicked: root.jadi(root.pilihan) } }
    }
}
