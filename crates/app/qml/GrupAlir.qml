import QtQuick
import openklip

// Seperti Grup, tapi turun ke baris berikutnya bila tidak muat.
Flow {
    id: root
    spacing: 2
    function susun() { Theme.sambung(root) }
    onVisibleChildrenChanged: susun()
    onPositioningComplete: susun()
}
