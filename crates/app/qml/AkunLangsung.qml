import QtQuick
import QtQuick.Layouts
import openklip

// Satu platform: menyiapkan aplikasinya, menyambungkan, dan daftar akunnya. Facebook dan Instagram memakai aplikasi Meta yang sama, tapi disambungkan sendiri-sendiri.
Kartu {
    id: root
    property string aplikasi   // google | meta
    property var platform: []
    property string siapkan    // penjelasan sebelum aplikasi diatur
    readonly property string panduan: platform[0] || ""
    readonly property bool siap: !!Store.apps[aplikasi]
    readonly property bool menunggu: !!Store.linking && Store.linking.app === panduan
    readonly property var akun: Store.accounts.filter(a => platform.includes(a.platform))
    function sambung() { const r = Store.call("accounts.connect", {platform: panduan}); if (r) Store.web(r.url) }
    // Akun yang dipakai klip otomatis; boleh lebih dari satu.
    function pakai(a, on) {
        const m = Object.assign({}, Store.settings.accounts), l = (m[a.platform] || []).filter(i => i !== a.id)
        if (on) l.push(a.id)
        if (l.length) m[a.platform] = l; else delete m[a.platform]
        return Store.simpan({accounts: m})
    }
    readonly property bool banyak: platform.some(p => (Store.settings.accounts[p] || []).length > 1)
    aksi: [
        Btn { text: root.akun.length ? "Tambah akun" : "Sambungkan"; ikon: "tambah"; primary: !root.akun.length; visible: root.siap && !root.menunggu; onClicked: root.sambung() }
    ]
    Repeater {
        model: root.akun
        delegate: RowLayout {
            id: ak
            required property var modelData
            property bool yakin: false
            readonly property bool dipakai: (Store.settings.accounts[modelData.platform] || []).includes(modelData.id)
            Layout.fillWidth: true; spacing: 12
            ColumnLayout {
                Layout.fillWidth: true; spacing: 2
                Txt { Layout.fillWidth: true; text: ak.modelData.name; bold: true; elide: Text.ElideRight; wrapMode: Text.NoWrap }
                Txt { Layout.fillWidth: true; font.pixelSize: 13; dim: ak.modelData.active; color: ak.modelData.active ? Theme.dim : Theme.warn
                    text: ak.modelData.active ? Theme.nama(ak.modelData.platform) + (ak.modelData.followers !== null ? ", " + Theme.angka(ak.modelData.followers) + " pengikut" : "") : ak.modelData.error || "Perlu disambung ulang" }
            }
            Saklar { visible: ak.modelData.active; text: "Pakai untuk klip"; checked: ak.dipakai; onDiubah: on => { if (!root.pakai(ak.modelData, on)) checked = Qt.binding(() => ak.dipakai) } }
            Btn { visible: !ak.modelData.active; text: "Sambungkan ulang"; primary: true; onClicked: root.sambung() }
            Btn { text: ak.yakin ? "Putuskan akun ini?" : "Putuskan"; danger: ak.yakin; onClicked: if (ak.yakin) Store.call("accounts.disconnect", {id: ak.modelData.id}); else ak.yakin = true }
        }
    }
    ColumnLayout {
        visible: root.banyak; spacing: 8; Layout.fillWidth: true
        Txt { text: "Kalau akunnya lebih dari satu"; bold: true }
        Grup {
            Btn { text: "Kirim ke semua"; on: Store.settings.account_mode !== "giliran"; onClicked: Store.simpan({account_mode: "semua"}) }
            Btn { text: "Bergantian"; on: Store.settings.account_mode === "giliran"; onClicked: Store.simpan({account_mode: "giliran"}) } }
        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: Store.settings.account_mode === "giliran" ? "Satu klip hanya masuk ke satu akun, digilir. Isi tiap akun jadi berbeda." : "Klip yang sama masuk ke semua akun. Video kembar di banyak channel bisa dianggap konten berulang; pilih Bergantian kalau mau lebih aman." }
    }
    ColumnLayout {
        visible: root.menunggu; spacing: 10; Layout.fillWidth: true
        Txt { Layout.fillWidth: true; text: "Setujui di browser, lalu kembali ke sini. Akunnya muncul sendiri." }
        Row { spacing: 8
            Btn { text: "Buka lagi halamannya"; ikon: "tautan"; onClicked: Store.web(Store.linking.url) }
            Btn { text: "Batal"; onClicked: Store.call("accounts.cancel") } }
    }
    Txt { visible: root.siap && !!Store.apps.in_file; Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Komputer ini tidak punya penyimpan sandi, jadi kuncinya disimpan di berkas biasa yang hanya bisa dibaca akunmu. Mau lebih aman? Pasang GNOME Keyring, nanti dipindahkan sendiri." }
    RowLayout {
        visible: !root.siap; spacing: 14; Layout.fillWidth: true
        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: root.siapkan }
        Denyut { text: "Pandu aku"; tunjuk: false; onClicked: Store.panduan = root.panduan }
    }
    Btn { visible: root.siap && !root.menunggu; flat2: true; text: "Ganti aplikasi " + (root.aplikasi === "google" ? "Google" : "Meta"); onClicked: { Store.gantiKunci = true; Store.panduan = root.panduan } }
}
