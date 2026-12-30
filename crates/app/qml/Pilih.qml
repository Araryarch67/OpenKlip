import QtQuick
import QtQuick.Controls.Basic
import openklip

// Select M3 dari [{id, name}]; `value` adalah id.
ComboBox {
    id: root
    property var opsi: []
    property var value
    readonly property bool terbuka: popup.visible
    signal dipilih(var id)
    model: opsi
    textRole: "name"
    valueRole: "id"
    font { family: Theme.font; pixelSize: 14 }
    implicitHeight: Theme.tinggi
    readonly property real terlebar: root.opsi.reduce((m, o) => Math.max(m, ukur.advanceWidth(String(o.name))), 0)
    implicitWidth: Math.max(140, Math.min(320, Math.ceil(terlebar) + 84))
    hoverEnabled: true
    function sync() { currentIndex = (opsi || []).findIndex(o => o.id === value) }
    onValueChanged: sync()
    onOpsiChanged: Qt.callLater(sync)
    Component.onCompleted: sync()
    onActivated: i => { const v = opsi[i].id; dipilih(v) }
    FontMetrics { id: ukur; font { family: Theme.font; pixelSize: 14; bold: true } }
    HoverHandler { cursorShape: Qt.PointingHandCursor }
    contentItem: Text { leftPadding: 16; rightPadding: 40; text: root.displayText; color: Theme.text; font: root.font; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight }
    indicator: Ikon { name: "bawah"; size: 20; color: root.terbuka ? Theme.accent : Theme.dim; x: root.width - 32; anchors.verticalCenter: parent.verticalCenter; rotation: root.terbuka ? 180 : 0
        Behavior on rotation { NumberAnimation { duration: Theme.cepat; easing.type: Easing.OutCubic } } }
    background: Rectangle {
        color: root.hovered || root.terbuka ? Theme.hover : Theme.raised; radius: root.terbuka ? Theme.r : height / 2
        Behavior on radius { NumberAnimation { duration: Theme.cepat; easing.type: Easing.OutCubic } }
        border { width: root.visualFocus || root.terbuka ? 2 : 0; color: Theme.accent }
    }
    delegate: ItemDelegate {
        id: del
        required property var modelData
        required property int index
        readonly property bool dipakai: index === root.currentIndex
        width: ListView.view ? ListView.view.width : 0
        height: 44
        padding: 0
        highlighted: root.highlightedIndex === index
        contentItem: Item {
            Ikon { visible: del.dipakai; name: "cek"; size: 20; color: Theme.diSoft; x: 12; anchors.verticalCenter: parent.verticalCenter }
            Text { anchors { left: parent.left; right: parent.right; leftMargin: del.dipakai ? 40 : 16; rightMargin: 14; verticalCenter: parent.verticalCenter }
                text: del.modelData.name; color: del.dipakai ? Theme.diSoft : Theme.text; font { family: Theme.font; pixelSize: 14; bold: del.dipakai } elide: Text.ElideRight }
        }
        background: Rectangle { color: del.dipakai ? Theme.accentSoft : del.highlighted ? Theme.line : "transparent"; radius: del.dipakai ? Theme.r : 10 }
    }
    popup: Popup {
        y: root.height + 6
        margins: 8
        width: Math.max(root.width, Math.min(420, terlebar + 80))
        padding: 6
        implicitHeight: Math.min(list.contentHeight + 12, 364)
        contentItem: ListView { id: list; clip: true; spacing: 2; model: root.popup.visible ? root.delegateModel : null; currentIndex: root.highlightedIndex; ScrollBar.vertical: ScrollBar { policy: list.contentHeight > list.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff } }
        background: AlasMenu {}
        enter: Transition { ParallelAnimation { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 120 } NumberAnimation { property: "scale"; from: 0.96; to: 1; duration: Theme.cepat; easing.type: Easing.OutCubic } } }
        exit: Transition { NumberAnimation { property: "opacity"; from: 1; to: 0; duration: 80 } }
    }
}
