import QtQuick
import openklip

// Gambar yang diwarnai tabel dari mesin render. Isi `asal` dengan item, atau `tekstur` dengan sumber yang sudah ada.
ShaderEffect {
    id: root
    property var item
    property var grade
    property Item asal
    property rect potongan
    property var tekstur: mentah
    readonly property var data2: item && item.id > 0 && grade && width > 0 ? Store.coba("editor.grade_lut", {id: item.id, aspect: width / height}) || null : null
    readonly property bool aktif: !!grade && !!data2 && tb.status === Image.Ready
    visible: aktif
    readonly property var gambar: tekstur
    readonly property var tabel: tb
    readonly property var luas: data2 && data2.mask ? ls : tb
    readonly property real area: data2 ? data2.areas : 0
    fragmentShader: data2 ? Theme.url(Store.catalog.grade_shader) : ""
    ShaderEffectSource { id: mentah; sourceItem: root.asal; sourceRect: root.potongan; hideSource: true; live: true; visible: false }
    Image { id: tb; visible: false; smooth: false; source: root.data2 ? Theme.url(root.data2.lut) : "" }
    Image { id: ls; visible: false; smooth: true; source: root.data2 && root.data2.mask ? Theme.url(root.data2.mask) : "" }
}
