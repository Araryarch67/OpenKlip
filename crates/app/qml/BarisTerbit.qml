import QtQuick
import QtQuick.Layouts
import openklip

// Satu tujuan sebuah post: status, kemajuan unggah, dan apa yang bisa dilakukan.
ColumnLayout {
    id: pd
    required property var modelData
    readonly property var persen: (Store.uploads || {})[modelData.id]
    readonly property bool jalan: persen !== undefined
    Layout.fillWidth: true
    spacing: 4
    RowLayout {
        Layout.fillWidth: true
        spacing: 12
        Txt { text: pd.modelData.platform_label; Layout.preferredWidth: 150 }
        Pill { text: pd.jalan ? "Mengunggah " + pd.persen + "%" : pd.modelData.label; kind: dari(pd.modelData.status) }
        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13
            text: pd.modelData.retry_at && pd.modelData.status !== "published" ? (pd.modelData.status === "queued" ? "Terbit " : "Dicek lagi ") + Theme.waktu(pd.modelData.retry_at) : pd.modelData.confirmed_at ? "Terbit " + Theme.waktu(pd.modelData.confirmed_at) + (pd.modelData.views !== null ? ", " + Theme.angka(pd.modelData.views) + " tayangan" : "") : "" }
        Btn { text: "Buka"; visible: !!pd.modelData.post_url; ikon: "tautan"; onClicked: if (/^https:\/\//.test(pd.modelData.post_url)) Qt.openUrlExternally(pd.modelData.post_url) }
        Btn { text: "Coba lagi"; visible: ["failed", "needs_check", "waiting_quota", "retry_scheduled"].includes(pd.modelData.status); onClicked: Store.call("publication.retry", {id: String(pd.modelData.id)}) }
    }
    Rectangle { visible: pd.jalan; Layout.fillWidth: true; implicitHeight: 8; radius: 4; color: Theme.hover
        Rectangle { width: parent.width * (pd.persen || 0) / 100; height: parent.height; radius: 4; color: Theme.accent; Behavior on width { NumberAnimation { duration: 400 } } } }
    Txt { visible: !!pd.modelData.last_error && pd.modelData.status !== "published"; text: pd.modelData.last_error || ""; color: Theme.warn; font.pixelSize: 13; Layout.fillWidth: true; Layout.leftMargin: 162 }
}
