import QtQuick
import QtQuick.Layouts
import openklip

// Sambungan ke ChatGPT, Claude, Antigravity, dan agent AI lain lewat MCP.
Kartu {
    id: root
    judul: "Hubungkan AI"
    info: "Minta AI membuat klip, mengedit, atau menyiapkan post di OpenKlip lewat percakapan biasa"
    property var data_: ({apps: []})
    readonly property var ada: data_.apps.filter(a => a.found || a.connected)
    readonly property var belum: data_.apps.filter(a => !a.found && !a.connected)
    readonly property var habis: Object.values(data_.quota || {})
    property bool lain: false
    function muat() { data_ = Store.coba("mcp.info", {}) || {apps: []} }
    Component.onCompleted: muat()
    // Menyambungkan berjalan di latar; statusnya dibaca ulang begitu selesai.
    readonly property bool sibuk: Store.preparing
    onSibukChanged: if (!sibuk) muat()
    aksi: Btn { text: "Cari lagi"; ikon: "segar"; tip: "Baru memasang aplikasi AI? Pencet ini"; onClicked: root.muat() }

    Txt { visible: !root.data_.command; Layout.fillWidth: true; color: Theme.warn; font.pixelSize: 13; text: "Berkas openklip-cli tidak ada di folder aplikasi, jadi sambungan ini belum bisa dipakai. Pasang ulang OpenKlip." }
    Txt { visible: !root.ada.length; Layout.fillWidth: true; text: "Belum ada aplikasi AI yang ditemukan di komputer ini. Pasang salah satu di bawah, lalu pencet Cari lagi." }
    Repeater {
        model: root.ada
        delegate: Rectangle {
            id: ap
            required property var modelData
            readonly property bool beres: modelData.connected && !modelData.stale
            Layout.fillWidth: true; implicitHeight: br.implicitHeight + 24; radius: 16; color: Theme.bg
            RowLayout {
                id: br
                anchors { left: parent.left; right: parent.right; leftMargin: 16; rightMargin: 12; verticalCenter: parent.verticalCenter }
                spacing: 12
                ColumnLayout {
                    Layout.fillWidth: true; spacing: 3
                    Txt { Layout.fillWidth: true; text: ap.modelData.name; bold: true; font.pixelSize: 15 }
                    Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: ap.beres ? (ap.modelData.chat ? "Siap dipakai" : "Siap dipakai. Buka percakapan baru di sana, lalu sebut OpenKlip") : ap.modelData.stale ? "OpenKlip pindah tempat, jadi perlu disambungkan ulang" : "Ada di komputer ini, tinggal disambungkan" }
                }
                Pill { visible: ap.beres || ap.modelData.stale; text: ap.beres ? "Tersambung" : "Perlu diperbarui"; kind: ap.beres ? "ok" : "warn" }
                Btn { visible: ap.beres && !!ap.modelData.chat; text: "Coba sekarang"; ikon: "kanan"; primary: true; tip: "Membuka percakapan baru dengan pesan yang sudah terisi"
                    onClicked: Store.ask("link.open", {target: ap.modelData.chat}, () => { Store.toast = {kind: "ok", text: ap.modelData.name + " dibuka. Pencet kirim di sana."} }, e => Store.gagal(e)) }
                Btn { visible: ap.beres; ikon: "segar"; tip: "Sambungkan ulang"; enabled: !!root.data_.command && !Store.preparing; onClicked: Store.call("mcp.connect", {app: ap.modelData.id}) }
                Btn { visible: !ap.beres; primary: true; ikon: "tautan"; text: ap.modelData.stale ? "Sambungkan ulang" : "Sambungkan"; enabled: !!root.data_.command && !Store.preparing; onClicked: Store.call("mcp.connect", {app: ap.modelData.id}) }
            }
        }
    }
    ColumnLayout {
        visible: root.belum.length > 0; Layout.fillWidth: true; spacing: 8
        Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Belum ada di komputer ini. Pencet untuk mengunduhnya:" }
        Flow { Layout.fillWidth: true; spacing: 8
            Repeater { model: root.belum; delegate: Btn { required property var modelData; text: modelData.name; ikon: "unduh"; onClicked: Store.web(modelData.link) } } }
    }
    Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.line }
    RowLayout { Layout.fillWidth: true; spacing: 12
        ColumnLayout { Layout.fillWidth: true; spacing: 2
            Txt { text: "AI yang dipakai OpenKlip"; bold: true; Layout.fillWidth: true }
            Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Memilih momen, mengedit klip, dan menulis judul serta caption. Kalau kuotanya habis, OpenKlip pindah ke AI lain yang terpasang, atau menunggu sampai terisi lagi." } }
        Pilih { value: Store.settings.ai_tool; opsi: [{id: "auto", name: "Pilih otomatis"}, {id: "codex", name: "ChatGPT atau Codex"}, {id: "claude", name: "Claude desktop atau Claude Code"}, {id: "antigravity", name: "Antigravity CLI"}]; onDipilih: i => Store.simpan({ai_tool: i}) } }
    Repeater { model: root.habis; delegate: Txt { required property string modelData; Layout.fillWidth: true; color: Theme.warn; font.pixelSize: 13; text: modelData } }
    Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.line }
    Btn { flat2: true; text: "Pakai agent lain?"; ikon: root.lain ? "atas" : "bawah"; onClicked: root.lain = !root.lain }
    ColumnLayout { visible: root.lain; Layout.fillWidth: true; spacing: 10
        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Salin prompt ini, tempel di percakapan agent-mu, lalu kirim. Agent itu akan memasang sambungannya sendiri." }
        Flow { Layout.fillWidth: true; spacing: 8
            Btn { text: "Salin prompt"; ikon: "salin"; primary: true; enabled: !!root.data_.command; onClicked: { Store.salin(root.data_.prompt); Store.toast = {kind: "ok", text: "Prompt disalin. Tempel di agent AI-mu."} } }
            Btn { text: "Salin pengaturan MCP"; ikon: "salin"; enabled: !!root.data_.command; onClicked: { Store.salin(root.data_.json); Store.toast = {kind: "ok", text: "Disalin. Tempel di pengaturan MCP aplikasi AI-mu."} } } } }
    Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "AI tetap harus meminta izinmu sebelum memposting, mengirim pesan, menghapus, atau mengubah akun." }
}
