import QtQuick
import openklip

// Halaman desain dalam ukuran asli; dipakai kanvas, gambar kecil, dan ekspor.
Rectangle {
    id: root
    property var hal: ({layers: []})
    property int pw: 1080
    property int ph: 1080
    property Component pegangan
    readonly property bool siap: { for (let i = 0; i < rp.count; i++) { const x = rp.itemAt(i); if (!x || !x.lf.siap) return false } return true }
    width: pw; height: ph
    color: hal.bg || "transparent"
    clip: true
    gradient: hal.bg2 ? gr : null
    Gradient { id: gr; GradientStop { position: 0; color: root.hal.bg || "#ffffff" } GradientStop { position: 1; color: root.hal.bg2 || "#ffffff" } }
    Repeater {
        id: rp
        model: root.hal.layers.length
        delegate: Item {
            id: wadah
            // Lewat indeks, supaya mengubah satu nilai tidak membangun ulang semua lapisan.
            required property int index
            readonly property var modelData: root.hal.layers[index] || {type: "", x: 0, y: 0, w: 0, h: 0}
            property alias lf: lf
            property real dx: 0
            property real dy: 0
            width: lf.width; height: lf.height
            x: modelData.x * root.pw - width / 2 + dx; y: modelData.y * root.ph - height / 2 + dy
            LapisFoto { id: lf; m: wadah.modelData; hw: root.pw; hh: root.ph }
            Loader { anchors.fill: parent; rotation: lf.rotation; active: !!root.pegangan && !wadah.modelData.hide; sourceComponent: root.pegangan; onLoaded: { item.m = Qt.binding(() => wadah.modelData); item.w = wadah } }
        }
    }
}
