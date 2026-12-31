import QtQuick
import openklip

Rectangle {
    property alias text: t.text
    property string kind // ok | warn | bad | accent
    readonly property color c: ({ok: Theme.ok, warn: Theme.warn, bad: Theme.bad, accent: Theme.accent})[kind] || Theme.dim
    // Warna status dari mesin.
    function dari(s) {
        return ["ready", "published", "clip_ready", "exported", "queued", "done"].includes(s) ? "ok" : ["failed", "needs_check", "interrupted", "publish_failed", "partially_failed"].includes(s) ? "bad"
            : ["waiting_quota", "waiting_ai", "retry_scheduled", "exhausted", "scheduled", "cancelled"].includes(s) ? "warn" : ["rendering", "scanning", "selecting", "planning", "writing", "publishing", "submitting", "submitted"].includes(s) ? "accent" : ""
    }
    implicitWidth: t.implicitWidth + 16
    implicitHeight: 24
    radius: 8
    color: Qt.alpha(c, 0.15)
    Text { id: t; anchors.centerIn: parent; color: parent.c; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.Medium }
}
