import QtQuick
import QtQuick.Layouts
import openklip

// Satu cara masuk (Google atau Meta): menyiapkan aplikasi, menyambungkan, dan daftar akunnya.
Kartu {
    id: root
    property string aplikasi   // google | meta
    property var platform: []
    property string siapkan    // penjelasan sebelum aplikasi diatur
    readonly property string panduan: aplikasi === "google" ? "youtube" : "meta"
    readonly property bool siap: !!Store.apps[aplikasi]
    readonly property bool menunggu: !!Store.linking && Store.linking.app === aplikasi
    readonly property var akun: Store.accounts.filter(a => platform.includes(a.platform))
    function sambung() { const r = Store.call("accounts.connect", {platform: aplikasi}); if (r) Qt.openUrlExternally(r.url) }
    aksi: [
        Btn { text: root.akun.length ? "Tambah akun" : "Sambungkan"; ikon: "tambah"; primary: !root.akun.length; visible: root.siap && !root.menunggu; onClicked: root.sambung() }
    ]
    Repeater {
        model: root.akun
        delegate: RowLayout {
            id: ak
            required property var modelData
            property bool yakin: false
            readonly property bool dipakai: Store.settings.accounts[modelData.platform] === modelData.id
            Layout.fillWidth: true; spacing: 12
            ColumnLayout {
                Layout.fillWidth: true; spacing: 2
                Txt { Layout.fillWidth: true; text: ak.modelData.name; bold: true; elide: Text.ElideRight; wrapMode: Text.NoWrap }
                Txt { Layout.fillWidth: true; font.pixelSize: 13; dim: ak.modelData.active; color: ak.modelData.active ? Theme.dim : Theme.warn
                    text: ak.modelData.active ? Theme.nama(ak.modelData.platform) + (ak.modelData.followers !== null ? ", " + Theme.angka(ak.modelData.followers) + " pengikut" : "") : ak.modelData.error || "Perlu disambung ulang" }
            }
            Pill { visible: ak.dipakai && ak.modelData.active; text: "Dipakai klip otomatis"; kind: "ok" }
            Btn { visible: !ak.dipakai && ak.modelData.active; text: "Pakai untuk klip"; onClicked: { const m = Object.assign({}, Store.settings.accounts); m[ak.modelData.platform] = ak.modelData.id; Store.simpan({accounts: m}) } }
            Btn { visible: !ak.modelData.active; text: "Sambungkan ulang"; primary: true; onClicked: root.sambung() }
            Btn { text: ak.yakin ? "Putuskan akun ini?" : "Putuskan"; danger: ak.yakin; onClicked: if (ak.yakin) Store.call("accounts.disconnect", {id: ak.modelData.id}); else ak.yakin = true }
        }
    }
    ColumnLayout {
        visible: root.menunggu; spacing: 10; Layout.fillWidth: true
        Txt { Layout.fillWidth: true; text: "Setujui di browser, lalu kembali ke sini. Akunnya muncul sendiri." }
        Row { spacing: 8
            Btn { text: "Buka lagi halamannya"; ikon: "tautan"; onClicked: Qt.openUrlExternally(Store.linking.url) }
            Btn { text: "Batal"; onClicked: Store.call("accounts.cancel") } }
    }
    RowLayout {
        visible: !root.siap; spacing: 14; Layout.fillWidth: true
        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: root.siapkan }
        Denyut { text: "Pandu aku"; tunjuk: false; onClicked: Store.panduan = root.panduan }
    }
    Btn { visible: root.siap && !root.menunggu; flat2: true; text: "Ganti aplikasi " + (root.aplikasi === "google" ? "Google" : "Meta"); onClicked: { Store.gantiKunci = true; Store.panduan = root.panduan } }
}
