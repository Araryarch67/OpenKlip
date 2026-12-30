import QtQuick
import openklip

// Connected button M3: Btn di dalamnya otomatis menyambung jadi satu deret.
Row {
    id: root
    spacing: 2
    function susun() { Theme.sambung(root) }
    onVisibleChildrenChanged: susun()
    onPositioningComplete: susun()
}
