import QtQuick
import QtQuick.Shapes
import openklip

// Ikon dari Material Symbols Rounded (Google, Apache 2.0) pada kanvas 24×24. `penuh` untuk keadaan terpilih.
Item {
    id: root
    property string name
    property color color: Theme.text
    property real size: 18
    property bool penuh: false
    implicitWidth: size
    implicitHeight: size
    Shape {
        width: 24; height: 24
        anchors.centerIn: parent
        scale: root.size / 24
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: "transparent"; strokeWidth: -1; fillColor: root.color; fillRule: ShapePath.WindingFill
            PathSvg { path: (root.penuh ? BentukIkon.isi : BentukIkon.garis)[root.name] || "" }
        }
    }
}
