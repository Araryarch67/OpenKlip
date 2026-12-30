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
    implicitHeight: Math.max(32, contentItem.implicitHeight)
    font.family: Theme.font
    indicator: Rectangle {
        implicitWidth: 52; implicitHeight: 32; radius: 16
        y: (root.height - height) / 2
        color: root.checked ? Theme.accent : Theme.hover
        Behavior on color { ColorAnimation { duration: Theme.cepat } }
        border { width: root.visualFocus || !root.checked ? 2 : 0; color: root.visualFocus ? Theme.text : Theme.faint }
        Rectangle {
            readonly property int d: root.down ? 28 : root.checked ? 24 : 16
            width: d; height: d; radius: d / 2; anchors.verticalCenter: parent.verticalCenter
            x: (root.checked ? 36 : 16) - d / 2; color: root.checked ? Theme.diAccent : Theme.faint
            Behavior on x { NumberAnimation { duration: Theme.cepat; easing.type: Easing.OutCubic } }
            Behavior on width { NumberAnimation { duration: Theme.cepat } }
            Ikon { visible: root.checked; anchors.centerIn: parent; name: "cek"; size: 15; color: Theme.accent }
        }
    }
    contentItem: Text { leftPadding: root.text ? 64 : 52; text: root.text; color: Theme.text; font: root.font; verticalAlignment: Text.AlignVCenter; wrapMode: Text.Wrap }
}
