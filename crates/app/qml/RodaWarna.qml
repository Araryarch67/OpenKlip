import QtQuick
import QtQuick.Layouts
import openklip

// Roda warna: titiknya menentukan arah dan kuatnya warna, penggeser di bawahnya menentukan terang.
ColumnLayout {
    id: root
    property string label
    property var nilai: [0, 0, 0, 0]
    signal jadi(var v)
    spacing: 4
    readonly property real ax: (2 * nilai[0] - nilai[1] - nilai[2]) / 3
    readonly property real ay: (nilai[1] - nilai[2]) / Math.sqrt(3)
    Txt { text: root.label; font.pixelSize: 12; dim: true; Layout.alignment: Qt.AlignHCenter }
    Item {
        id: rd
        Layout.fillWidth: true; Layout.preferredHeight: width; Layout.maximumWidth: 110; Layout.alignment: Qt.AlignHCenter
        readonly property real r: width / 2 - 5
        Accessible.name: "Roda " + root.label
        Canvas {
            anchors.fill: parent
            onWidthChanged: requestPaint(); onHeightChanged: requestPaint()
            onPaint: {
                const g = getContext("2d"), c = width / 2, n = 90; g.reset()
                for (let i = 0; i < n; i++) {
                    const a = -i / n * 2 * Math.PI; g.beginPath(); g.moveTo(c, c); g.arc(c, c, c - 1, a + 0.02, a - 2 * Math.PI / n - 0.02, true); g.closePath(); g.fillStyle = Qt.hsla(i / n, 0.75, 0.55, 1); g.fill()
                }
                const d = g.createRadialGradient(c, c, 0, c, c, c); d.addColorStop(0, "#2b2b2f"); d.addColorStop(0.75, "#d92b2b2f"); d.addColorStop(0.88, "#662b2b2f"); d.addColorStop(1, "#002b2b2f")
                g.fillStyle = d; g.beginPath(); g.arc(c, c, c - 1, 0, 2 * Math.PI); g.fill()
            }
        }
        Rectangle {
            width: 12; height: 12; radius: 6; color: "white"; border { width: 2; color: "#202024" }
            x: rd.width / 2 + (gm.pressed ? gm.gx : root.ax) * rd.r - 6; y: rd.height / 2 - (gm.pressed ? gm.gy : root.ay) * rd.r - 6
        }
        MouseArea {
            id: gm
            anchors.fill: parent; preventStealing: true
            property real gx: 0
            property real gy: 0
            property bool ubah: false
            function baca(e) { let x = (e.x - width / 2) / rd.r, y = -(e.y - height / 2) / rd.r; const n = Math.hypot(x, y); if (n > 1) { x /= n; y /= n } gx = x; gy = y }
            onPressed: e => { ubah = false; baca(e) }
            onPositionChanged: e => { ubah = true; baca(e) }
            onReleased: if (ubah) { const s = Math.sqrt(3) / 2; root.jadi([gx, -gx / 2 + s * gy, -gx / 2 - s * gy, root.nilai[3]]) }
            onDoubleClicked: { ubah = false; root.jadi([0, 0, 0, root.nilai[3]]) }
        }
    }
}
