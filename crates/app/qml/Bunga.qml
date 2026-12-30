import QtQuick
import QtQuick.Shapes
import openklip

// Alas ikon dan angka: bunga M3 berkelopak membulat (5 sampai 7), pengganti lingkaran polos.
Item {
    id: root
    property color color: Theme.accent
    property int kelopak: 6
    property real garis: 0
    property color warnaGaris: Theme.accent
    // Berputar pelan saat sedang bekerja; isinya tetap tegak.
    property bool putar: false
    implicitWidth: 40
    implicitHeight: 40
    Behavior on color { ColorAnimation { duration: Theme.cepat } }
    Shape {
        id: bentuk
        z: -1
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        NumberAnimation on rotation { running: root.putar && root.visible; from: 0; to: 360; duration: 9000; loops: Animation.Infinite }
        ShapePath {
            fillColor: root.color
            strokeColor: root.garis > 0 ? root.warnaGaris : "transparent"; strokeWidth: root.garis > 0 ? root.garis : -1
            joinStyle: ShapePath.RoundJoin
            PathPolyline {
                path: {
                    const n = Math.max(5, Math.min(7, root.kelopak)), r = Math.min(root.width, root.height) / 2 - root.garis / 2, l = []
                    for (let i = 0; i <= 168; i++) {
                        const a = i / 168 * 2 * Math.PI, c = Math.cos(n * a / 2), j = r * (0.8 + 0.2 * Math.sqrt((c * c + 0.05) / 1.05))
                        l.push(Qt.point(root.width / 2 + j * Math.sin(a), root.height / 2 - j * Math.cos(a)))
                    }
                    return l
                }
            }
        }
    }
}
