import QtQuick
import QtQuick.Layouts
import openklip

// Sambungan ke Claude Code, Codex, Antigravity, dan agent AI lain lewat MCP.
Kartu {
    id: root
    judul: "Jalankan lewat agent AI"
    info: "Minta AI membuat klip, menyunting, atau menyiapkan post di OpenKlip lewat percakapan biasa"
    property var data_: ({apps: []})
    function muat() { data_ = Store.coba("mcp.info", {}) || {apps: []} }
    Component.onCompleted: muat()
    // Menyambungkan berjalan di latar; statusnya dibaca ulang begitu selesai.
    readonly property bool sibuk: Store.preparing
    onSibukChanged: if (!sibuk) muat()
    Repeater {
        model: root.data_.apps
        delegate: RowLayout {
            required property var modelData
            Layout.fillWidth: true; spacing: 12
            Txt { text: modelData.name; bold: true; Layout.preferredWidth: 130 }
            Pill { text: modelData.connected ? "Tersambung" : modelData.found ? "Terdeteksi" : "Belum terpasang"; kind: modelData.connected ? "ok" : modelData.found ? "accent" : "" }
            Item { Layout.fillWidth: true }
            Btn { visible: modelData.found; primary: !modelData.connected; ikon: modelData.connected ? "segar" : "tautan"; text: modelData.connected ? "Sambungkan ulang" : "Sambungkan"; enabled: !!root.data_.command && !Store.preparing; onClicked: Store.call("mcp.connect", {app: modelData.id}) }
        }
    }
    Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.line }
    Txt { text: "Pakai agent lain?"; bold: true }
    Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Salin prompt ini, tempel di percakapan agent-mu, lalu kirim. Agent itu akan memasang sambungannya sendiri." }
    Flow { Layout.fillWidth: true; spacing: 8
        Btn { text: "Salin prompt"; ikon: "salin"; primary: true; enabled: !!root.data_.command; onClicked: { Store.salin(root.data_.prompt); Store.toast = {kind: "ok", text: "Prompt disalin. Tempel di agent AI-mu."} } }
        Btn { text: "Salin pengaturan MCP"; ikon: "salin"; enabled: !!root.data_.command; onClicked: { Store.salin(root.data_.json); Store.toast = {kind: "ok", text: "Disalin. Tempel di pengaturan MCP aplikasi AI-mu."} } } }
    Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: root.data_.command ? "AI tetap harus meminta izinmu sebelum memposting, mengirim pesan, menghapus, atau mengubah akun." : "Berkas openklip-cli tidak ada di folder aplikasi, jadi sambungan ini belum bisa dipakai." }
}
