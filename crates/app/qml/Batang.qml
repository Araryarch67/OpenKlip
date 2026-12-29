import QtQuick
import openklip

// Diagram garis kecil dari [{date, value}].
Canvas {
    id: root
    property var data2: []
    property int arah: -1
    implicitHeight: 150
    onData2Changed: requestPaint()
    onWidthChanged: requestPaint()
    onArahChanged: requestPaint()
    readonly property real lo: data2.length ? Math.min(...data2.map(d => d.value)) : 0
    readonly property real hi: data2.length ? Math.max(...data2.map(d => d.value)) : 1
    function px(i) { return 6 + (width - 12) * i / Math.max(1, data2.length - 1) }
    function py(v) { return height - 24 - (height - 40) * (hi === lo ? 0.5 : (v - lo) / (hi - lo)) }
    onPaint: {
        const c = getContext("2d"); c.reset()
        if (!data2.length) return
        c.strokeStyle = Theme.line; c.beginPath(); c.moveTo(0, height - 20.5); c.lineTo(width, height - 20.5); c.stroke()
        c.strokeStyle = Theme.accent; c.lineWidth = 2; c.lineJoin = "round"; c.beginPath()
        data2.forEach((d, i) => i ? c.lineTo(px(i), py(d.value)) : c.moveTo(px(i), py(d.value))); c.stroke()
        if (arah >= 0 && arah < data2.length) { c.fillStyle = Theme.accent; c.beginPath(); c.arc(px(arah), py(data2[arah].value), 4, 0, 7); c.fill() }
    }
    Txt { anchors { left: parent.left; bottom: parent.bottom } dim: true; font.pixelSize: 11; text: root.data2.length ? root.data2[0].date : "" }
    Txt { anchors { right: parent.right; bottom: parent.bottom } dim: true; font.pixelSize: 11; text: root.data2.length > 1 ? root.data2[root.data2.length - 1].date : "" }
    HoverHandler { id: hh; onPointChanged: root.arah = hovered ? Math.round((point.position.x - 6) / (root.width - 12) * (root.data2.length - 1)) : -1; onHoveredChanged: if (!hovered) root.arah = -1 }
    Rectangle {
        visible: root.arah >= 0 && root.arah < root.data2.length
        x: Math.min(root.width - width, Math.max(0, root.px(Math.max(0, root.arah)) - width / 2)); y: 0
        width: tt.implicitWidth + 14; height: 22; radius: 6; color: Theme.raised; border.color: Theme.line
        Txt { id: tt; anchors.centerIn: parent; font.pixelSize: 12; text: parent.visible ? root.data2[root.arah].date + ": " + Theme.angka(root.data2[root.arah].value) : "" }
    }
}
