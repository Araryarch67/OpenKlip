import QtQuick
import QtQuick.Layouts
import openklip

// Sambungan ke Claude, Codex, dan aplikasi AI lain lewat MCP.
Kartu {
    id: root
    judul: "Jalankan lewat Claude atau Codex"
    info: "Minta AI membuat klip, menyunting, atau menyiapkan post di OpenKlip lewat percakapan biasa"
    readonly property var data_: Store.call("mcp.info", {}) || {}
    Flow { Layout.fillWidth: true; spacing: 8
        Btn { text: "Sambungkan Claude Code"; ikon: "tautan"; enabled: !!root.data_.command; onClicked: Store.call("mcp.connect", {app: "claude"}) }
        Btn { text: "Sambungkan Codex"; ikon: "tautan"; enabled: !!root.data_.command; onClicked: Store.call("mcp.connect", {app: "codex"}) }
        Btn { text: "Salin untuk aplikasi lain"; ikon: "salin"; onClicked: { papan.text = root.data_.json; papan.selectAll(); papan.copy(); Store.toast = {kind: "ok", text: "Disalin. Tempel di pengaturan MCP aplikasi AI-mu."} } } }
    Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: root.data_.command ? "AI tetap harus meminta izinmu sebelum memposting, mengirim pesan, menghapus, atau mengubah akun." : "Berkas openklip-cli tidak ada di folder aplikasi, jadi sambungan ini belum bisa dipakai." }
    TextEdit { id: papan; visible: false }
}
