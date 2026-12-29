import QtQuick
import QtQuick.Controls.Basic
import openklip

// Daftar pilihan dari [{id, name}]; `value` adalah id.
ComboBox {
    id: root
    property var opsi: []
    property var value
    signal dipilih(var id)
    model: opsi
    textRole: "name"
    valueRole: "id"
    font.pixelSize: 13
    implicitHeight: 34
    implicitWidth: 170
    function sync() { currentIndex = opsi.findIndex(o => o.id === value) }
    onValueChanged: sync()
    onOpsiChanged: Qt.callLater(sync)
    Component.onCompleted: sync()
    onActivated: i => { const v = opsi[i].id; dipilih(v) }
    contentItem: Text { leftPadding: 10; text: root.displayText; color: Theme.text; font: root.font; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight }
    indicator: Ikon { name: "bawah"; size: 13; color: Theme.dim; x: root.width - 22; anchors.verticalCenter: parent.verticalCenter }
    background: Rectangle { color: root.hovered ? Theme.hover : Theme.raised; radius: Theme.r; border.color: root.visualFocus ? Theme.accent : Theme.line }
    delegate: ItemDelegate {
        id: del
        required property var modelData
        required property int index
        width: root.popup.width - 8
        height: 32
        highlighted: root.highlightedIndex === index
        contentItem: Text { text: del.modelData.name; color: del.index === root.currentIndex ? Theme.accent : Theme.text; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight }
        background: Rectangle { color: del.highlighted ? Theme.hover : "transparent"; radius: 6 }
    }
    popup: Popup {
        y: root.height + 4
        width: Math.max(root.width, 190)
        padding: 4
        implicitHeight: Math.min(list.contentHeight + 8, 320)
        contentItem: ListView { id: list; clip: true; model: root.popup.visible ? root.delegateModel : null; currentIndex: root.highlightedIndex; ScrollBar.vertical: ScrollBar {} }
        background: Rectangle { color: Theme.raised; radius: Theme.r; border.color: Theme.line }
    }
}
