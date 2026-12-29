import QtQuick
import QtQuick.Dialogs
import openklip

// Contoh warna, kotak bebas, dan pilihan kosong.
Flow {
    id: root
    property string value
    property bool bolehKosong: false
    property string bawaan: ""
    signal dipasang(string c)
    spacing: 5
    width: 200
    Repeater {
        model: (root.bolehKosong ? [""] : []).concat(root.bawaan ? [root.bawaan] : ["#ffffff", "#14100d", "#ffd60a", "#ff8745", "#d62828", "#3a86ff", "#2dc653"])
        delegate: Rectangle {
            required property string modelData
            width: 22; height: 22; radius: 6; color: modelData || "transparent"
            border { width: root.value === modelData ? 2 : 1; color: root.value === modelData ? Theme.accent : Theme.faint }
            Ikon { visible: !parent.modelData; anchors.centerIn: parent; name: "tutup"; size: 12; color: Theme.dim }
            TapHandler { onTapped: root.dipasang(parent.modelData) }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            Accessible.role: Accessible.Button
            Accessible.name: modelData || "Tanpa warna"
        }
    }
    Rectangle {
        width: 22; height: 22; radius: 6; color: Theme.raised; border.color: Theme.faint
        Ikon { anchors.centerIn: parent; name: "tambah"; size: 13 }
        TapHandler { onTapped: { cd.selectedColor = root.value || root.bawaan || "#ffffff"; cd.open() } }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
    }
    ColorDialog { id: cd; title: "Pilih warna"; onAccepted: root.dipasang(selectedColor.toString().replace(/^#..(......)$/, "#$1")) }
}
