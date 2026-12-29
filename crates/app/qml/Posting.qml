import QtQuick
import QtQuick.Layouts
import openklip

ColumnLayout {
    id: root
    spacing: 16
    readonly property var c: Store.openpost
    readonly property bool docker: Store.tools.some(t => t.id === "docker" && t.ok)
    Kartu {
        judul: root.c.connected ? "OpenPost terhubung" : "Hubungkan medsos lewat OpenPost"
        info: root.c.connected ? Store.settings.openpost_url : "OpenPost menyimpan sambungan ke akunmu. OpenKlip tidak pernah melihat kata sandi medsos."
        aksi: [ Btn { text: "Putuskan"; visible: root.c.connected; onClicked: Store.call("openpost.logout") } ]
        ColumnLayout {
            visible: !root.c.connected && root.c.login !== "waiting"
            spacing: 12; Layout.fillWidth: true
            Rectangle {
                Layout.fillWidth: true; implicitHeight: g.implicitHeight + 28; radius: 10; color: Theme.bg; border.color: Theme.line
                ColumnLayout {
                    id: g; x: 14; y: 14; width: parent.width - 28; spacing: 8
                    Txt { text: "Gratis, di komputer ini"; bold: true }
                    Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "OpenPost dijalankan di komputermu memakai Docker. Komputer harus menyala saat post terbit.\n\nCara termudah menyambungkan akun adalah Zernio: tanpa aplikasi pengembang, dan dua akun medsos pertama gratis. Facebook dan Instagram sebaiknya lewat sini, karena Meta tidak bisa mengambil video langsung dari komputermu.\n\nYouTube juga bisa memakai aplikasi Google buatanmu sendiri, gratis, tetapi videonya terkunci pribadi sampai Google menyetujui aplikasi itu." }
                    Row {
                        spacing: 8
                        Btn { text: root.c.local === "starting" ? "Menyiapkan…" : "Siapkan OpenPost"; primary: true; enabled: root.docker && root.c.local !== "starting"; onClicked: Store.call("openpost.local") }
                        Btn { text: "Pasang Docker dulu"; visible: !root.docker; onClicked: { const t = Store.tools.find(t => t.id === "docker"); if (t && t.can_install) Store.call("tools.install", {id: "docker"}); else Qt.openUrlExternally("https://www.docker.com/products/docker-desktop/") } }
                    }
                }
            }
            Isian { id: alamat; label: "Atau pakai OpenPost yang sudah ada"; bantu: "Versi hosted di https://app.openpo.st berbayar"; text: Store.settings.openpost_url || ""
                pilihan: Btn { text: "Masuk"; onClicked: { if (alamat.text !== Store.settings.openpost_url && !Store.simpan({openpost_url: alamat.text})) return; Store.call("openpost.login") } } }
            Txt { visible: !!root.c.message; text: root.c.message || ""; color: root.c.login === "error" ? Theme.bad : Theme.dim; Layout.fillWidth: true }
        }
        ColumnLayout {
            visible: root.c.login === "waiting"
            spacing: 10; Layout.fillWidth: true
            Txt { text: "Setujui di browser, lalu kembali ke sini"; Layout.fillWidth: true }
            Txt { text: root.c.code || ""; font.pixelSize: 30; bold: true; font.letterSpacing: 4 }
            Txt { text: "Pastikan kode di halaman itu sama."; dim: true; font.pixelSize: 13 }
            Row { spacing: 8
                Btn { text: "Buka halaman masuk"; primary: true; ikon: "tautan"; onClicked: Qt.openUrlExternally(root.c.url) }
                Btn { text: "Batal"; onClicked: Store.call("openpost.cancel") } }
        }
        ColumnLayout {
            visible: root.c.connected
            spacing: 12; Layout.fillWidth: true
            RowLayout {
                visible: root.c.workspaces.length > 1
                Txt { text: "Workspace"; dim: true; Layout.preferredWidth: 150 }
                Pilih { implicitWidth: 260; value: Store.settings.openpost_workspace_id; opsi: root.c.workspaces; onDipilih: i => { if (Store.simpan({openpost_workspace_id: i, openpost_accounts: {}})) Store.call("openpost.refresh") } }
            }
            Repeater {
                model: ["youtube", "facebook", "instagram"]
                delegate: RowLayout {
                    id: pl
                    required property string modelData
                    readonly property var ada: root.c.accounts.filter(a => a.platform === modelData && a.is_active && !a.messaging_only)
                    Txt { text: ({youtube: "YouTube Shorts", facebook: "Facebook Reels", instagram: "Instagram Reels"})[pl.modelData]; Layout.preferredWidth: 150 }
                    Pilih { visible: pl.ada.length > 0; implicitWidth: 260; value: Store.settings.openpost_accounts[pl.modelData] || ""
                        opsi: [{id: "", name: "Tidak dipakai"}].concat(pl.ada.map(a => ({id: a.id, name: "@" + a.account_username})))
                        onDipilih: i => { const m = Object.assign({}, Store.settings.openpost_accounts); if (i) m[pl.modelData] = i; else delete m[pl.modelData]; Store.simpan({openpost_accounts: m}) } }
                    Txt { visible: !pl.ada.length; text: "Belum ada akun"; dim: true }
                }
            }
            Row { spacing: 8
                Btn { text: "Tambah akun medsos"; ikon: "tambah"; onClicked: Qt.openUrlExternally(Store.settings.openpost_url + "/accounts") }
                Btn { text: "Muat ulang akun"; ikon: "segar"; onClicked: Store.call("openpost.refresh") } }
        }
    }
    Kartu {
        judul: "Posting otomatis"
        Saklar { text: "Klip yang siap langsung diposting ke akun di atas"; checked: !!Store.settings.publishing_enabled; enabled: checked || Object.keys(Store.settings.openpost_accounts || {}).length > 0; Layout.fillWidth: true; onDiubah: on => { if (!Store.simpan({publishing_enabled: on})) checked = !on } }
        Txt { text: "Biarkan mati dulu sampai kamu puas dengan hasil klipnya."; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
        RowLayout {
            Txt { text: "Privasi YouTube"; dim: true; Layout.preferredWidth: 150 }
            Pilih { value: Store.settings.youtube_privacy; opsi: [{id: "public", name: "Publik"}, {id: "unlisted", name: "Tidak publik"}, {id: "private", name: "Pribadi"}]; onDipilih: i => Store.simpan({youtube_privacy: i}) }
        }
    }
}
