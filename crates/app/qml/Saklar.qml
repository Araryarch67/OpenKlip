import QtQuick
import QtQuick.Controls.Basic
import openklip

Switch {
    id: root
    signal diubah(bool on)
    font.pixelSize: 14
    padding: 0
    spacing: 10
    onToggled: diubah(checked)
    indicator: Rectangle {
        implicitWidth: 38; implicitHeight: 22; radius: 11
        y: (root.height - height) / 2
        color: root.checked ? Theme.accent : Theme.hover
        border.color: root.visualFocus ? Theme.text : Theme.line
        Rectangle { x: root.checked ? 18 : 2; y: 2; width: 18; height: 18; radius: 9; color: root.checked ? "#1a0d05" : Theme.dim; Behavior on x { NumberAnimation { duration: 100 } } }
    }
    contentItem: Text { leftPadding: root.text ? 48 : 38; text: root.text; color: Theme.text; font: root.font; verticalAlignment: Text.AlignVCenter; wrapMode: Text.Wrap }
}
