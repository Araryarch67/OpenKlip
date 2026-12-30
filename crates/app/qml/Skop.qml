import QtQuick
import QtQuick.Layouts
import openklip

// Scope frame di playhead, dihitung dari klip yang sudah diberi efek dan warna.
ColumnLayout {
    id: root
    property var ed
    property string jenis: "histogram"
    property var hasil: null
    property bool sibuk: false
    property bool lagi: false
    readonly property bool hidup: visible && ed.visible
    spacing: 8
    function minta() {
        if (!hidup) return
        if (sibuk) { lagi = true; return }
        sibuk = true; lagi = false
        const selesai = r => { root.sibuk = false; if (r) root.hasil = r; if (root.lagi) jeda.restart() }
        Store.ask("editor.scopes", {t: ed.t, kind: jenis, quick: true}, selesai, () => { root.hasil = null; selesai(null) })
    }
    Timer { id: jeda; interval: root.ed.main ? 400 : 120; onTriggered: root.minta() }
    Connections { target: root.ed; function onTChanged() { if (!jeda.running) jeda.start() } function onRevChanged() { jeda.restart() } }
    onHidupChanged: if (hidup) jeda.restart()
    onJenisChanged: minta()
    Component.onCompleted: jeda.start()
    GrupAlir { Layout.fillWidth: true; Repeater { model: Store.catalog.scopes; delegate: Btn { required property var modelData; text: modelData.name; on: root.jenis === modelData.id; onClicked: root.jenis = modelData.id } } }
    Rectangle {
        Layout.fillWidth: true; Layout.preferredHeight: root.jenis === "vectorscope" ? Math.min(width, 220) : width / 2
        color: "#101010"; radius: 8; clip: true
        Image { anchors { fill: parent; margins: 4 } source: root.hasil ? Theme.url(root.hasil.gambar) : ""; fillMode: root.jenis === "vectorscope" ? Image.PreserveAspectFit : Image.Stretch; smooth: true }
        Txt { visible: !root.hasil; anchors.centerIn: parent; text: "Letakkan playhead di atas klip video"; color: "#a0a0a0"; font.pixelSize: 12 }
    }
    Txt {
        visible: !!root.hasil; Layout.fillWidth: true; font.pixelSize: 12; dim: true
        text: { if (!root.hasil) return ""; const i = root.hasil.info; return "Rata-rata terang " + i.rata_terang + "%" + (i.persen_hitam > 5 ? ", " + i.persen_hitam + "% gambar hitam pekat" : "") + (i.persen_putih > 5 ? ", " + i.persen_putih + "% terlalu terang" : "") }
    }
}
