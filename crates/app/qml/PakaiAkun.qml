import QtQuick
import QtQuick.Layouts
import openklip

// Langkah terakhir menambah akun: akun barunya dipakai untuk apa.
ColumnLayout {
    id: root
    property var akun: []
    signal keAutomation()
    readonly property bool punyaAutomation: (Store.settings.automations || []).length > 0
    spacing: 12; Layout.fillWidth: true
    Repeater {
        model: root.punyaAutomation ? [] : root.akun
        delegate: Saklar {
            id: sk
            required property var modelData
            readonly property bool dipakai: (Store.settings.accounts[modelData.platform] || []).includes(modelData.id)
            Layout.fillWidth: true; text: "Kirim klip otomatis ke " + modelData.name; checked: dipakai
            onDiubah: on => { if (!Store.pakaiAkun(modelData, on)) checked = Qt.binding(() => sk.dipakai) }
        }
    }
    ModeAkun { visible: !root.punyaAutomation && root.akun.some(a => (Store.settings.accounts[a.platform] || []).length > 1) }
    Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 14; text: root.punyaAutomation ? "Pilih automation mana yang mengirim klip ke akun ini." : "Mau akun ini punya channel sumber dan jadwalnya sendiri? Buat automation terpisah." }
    Btn { text: "Atur automation"; ikon: "kanan"; onClicked: root.keAutomation() }
}
