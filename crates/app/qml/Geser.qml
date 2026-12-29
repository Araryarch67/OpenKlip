import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import openklip

// Penggeser berlabel dengan angka yang bisa diketik. `dipasang` dipancarkan saat dilepas, `gerak` saat digeser.
RowLayout {
    id: root
    property string label
    property real value: 0
    property real from: 0
    property real to: 100
    property real step: 1
    property real nol: from
    property int desimal: step < 0.1 ? 2 : step < 1 ? 1 : 0
    property string satuan
    signal dipasang(real v)
    signal gerak(real v)
    spacing: 8
    Layout.fillWidth: true
    onValueChanged: if (!sl.pressed) sl.value = value
    Txt { text: root.label; dim: true; font.pixelSize: 13; Layout.preferredWidth: 84; elide: Text.ElideRight; wrapMode: Text.NoWrap }
    Slider {
        id: sl
        Layout.fillWidth: true
        implicitWidth: 60
        from: root.from; to: root.to; stepSize: root.step
        Accessible.name: root.label
        Component.onCompleted: value = root.value
        onMoved: root.gerak(value)
        onPressedChanged: if (!pressed && Math.abs(value - root.value) > 1e-6) root.dipasang(value)
        Keys.onReleased: e => { if ([Qt.Key_Left, Qt.Key_Right, Qt.Key_Up, Qt.Key_Down].includes(e.key) && !e.isAutoRepeat) root.dipasang(value) }
        background: Rectangle {
            x: sl.leftPadding; y: sl.topPadding + sl.availableHeight / 2 - 2; width: sl.availableWidth; height: 4; radius: 2; color: Theme.hover
            readonly property real z0: (root.nol - root.from) / (root.to - root.from)
            Rectangle { x: Math.min(parent.z0, sl.position) * parent.width; width: Math.abs(sl.position - parent.z0) * parent.width; height: 4; radius: 2; color: Theme.accent }
        }
        handle: Rectangle { x: sl.leftPadding + sl.visualPosition * (sl.availableWidth - width); y: sl.topPadding + sl.availableHeight / 2 - 7; width: 14; height: 14; radius: 7; color: Theme.bg; border.width: 2; border.color: sl.visualFocus ? Theme.text : Theme.accent }
        TapHandler { acceptedButtons: Qt.LeftButton; onDoubleTapped: { sl.value = root.nol; root.dipasang(root.nol) } }
    }
    TextField {
        id: num
        Layout.preferredWidth: 62
        text: sl.value.toFixed(root.desimal) + root.satuan
        color: Theme.text; font.pixelSize: 12; padding: 5; horizontalAlignment: Text.AlignRight; selectByMouse: true
        background: Rectangle { color: Theme.bg; radius: 6; border.color: num.activeFocus ? Theme.accent : Theme.line }
        onActiveFocusChanged: if (activeFocus) selectAll()
        onEditingFinished: {
            const v = Math.min(root.to, Math.max(root.from, parseFloat(text.replace(",", "."))))
            if (!isNaN(v) && Math.abs(v - root.value) > 1e-6) { sl.value = v; root.dipasang(v) }
            text = Qt.binding(() => sl.value.toFixed(root.desimal) + root.satuan)
        }
    }
}
