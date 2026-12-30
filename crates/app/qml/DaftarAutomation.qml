import QtQuick
import QtQuick.Layouts
import openklip

// Beberapa automation: tiap satu punya channel sumber dan akun tujuannya sendiri.
Kartu {
    id: root
    readonly property var daftar: Store.settings.automations || []
    readonly property var akun: Store.sendiri ? Store.accounts.filter(a => a.active) : []
    property string hapus: ""
    judul: "Automation kamu"
    info: daftar.length ? "Dijalankan bergantian, satu per satu, supaya komputer tetap ringan." : "Sekarang satu automation: semua channel aktif, diposting ke akun pilihan di Pengaturan."
    function baru(n, ch, ak) { return {id: "a" + Date.now().toString(36) + n, name: "Automation " + n, channels: ch, accounts: ak, enabled: true} }
    function tambah() {
        const l = daftar.slice()
        // Yang sudah berjalan sekarang jadi automation pertama, supaya tidak ada yang berubah diam-diam.
        if (!l.length) l.push(baru(1, Store.settings.channels.filter(c => c.enabled).map(c => c.id), Object.values(Store.settings.accounts || {}).reduce((a, b) => a.concat(b), [])))
        l.push(baru(l.length + 1, [], []))
        Store.simpan({automations: l})
    }
    function ubah(id, x) { return Store.simpan({automations: daftar.map(a => a.id === id ? Object.assign({}, a, x) : a)}) }
    function balik(l, id) { return l.includes(id) ? l.filter(i => i !== id) : l.concat([id]) }
    aksi: Btn { text: "Tambah automation"; ikon: "tambah"; onClicked: root.tambah() }
    Repeater {
        model: root.daftar.length
        delegate: Rectangle {
            id: au
            required property int index
            readonly property var m: root.daftar[index] || ({id: "", name: "", channels: [], accounts: [], enabled: false})
            Layout.fillWidth: true; implicitHeight: isi.implicitHeight + 32; radius: 16; color: Theme.bg
            ColumnLayout {
                id: isi
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16 }
                spacing: 10
                RowLayout { spacing: 8; Layout.fillWidth: true
                    Saklar { checked: au.m.enabled; onDiubah: on => { if (!root.ubah(au.m.id, {enabled: on})) checked = Qt.binding(() => au.m.enabled) } }
                    Isian { Layout.fillWidth: true; Layout.maximumWidth: 320; text: au.m.name; onSelesai: if (text.trim() && text.trim() !== au.m.name) root.ubah(au.m.id, {name: text.trim()}) }
                    Item { Layout.fillWidth: true }
                    Btn { visible: root.hapus !== au.m.id; text: "Jalankan"; ikon: "main"; enabled: !Store.job && au.m.channels.length > 0; onClicked: Store.call("run.now", {automation: au.m.id}) }
                    Btn { visible: root.hapus !== au.m.id; ikon: "hapus"; danger: true; tip: "Hapus automation"; onClicked: root.hapus = au.m.id }
                    Btn { visible: root.hapus === au.m.id; text: "Ya, hapus"; primary: true; danger: true; onClicked: { root.hapus = ""; Store.simpan({automations: root.daftar.filter(a => a.id !== au.m.id)}) } }
                    Btn { visible: root.hapus === au.m.id; text: "Batal"; onClicked: root.hapus = "" } }
                Txt { text: "Ambil dari channel"; dim: true; font.pixelSize: 13 }
                GrupAlir { Layout.fillWidth: true
                    Repeater { model: Store.settings.channels
                        delegate: Btn { required property var modelData; text: modelData.name; on: au.m.channels.includes(modelData.id); ikon: on ? "cek" : "tambah"; onClicked: root.ubah(au.m.id, {channels: root.balik(au.m.channels, modelData.id)}) } } }
                Txt { visible: !au.m.channels.length; text: "Pilih minimal satu channel supaya automation ini jalan."; color: Theme.warn; font.pixelSize: 13; Layout.fillWidth: true }
                Txt { visible: Store.sendiri; text: "Posting ke akun"; dim: true; font.pixelSize: 13 }
                GrupAlir { Layout.fillWidth: true; visible: root.akun.length > 0
                    Repeater { model: root.akun
                        delegate: Btn { required property var modelData; text: modelData.name; tip: Theme.nama(modelData.platform); on: au.m.accounts.includes(modelData.id); ikon: on ? "cek" : "tambah"; onClicked: root.ubah(au.m.id, {accounts: root.balik(au.m.accounts, modelData.id)}) } } }
                Txt { visible: Store.sendiri && root.akun.length > 0 && !au.m.accounts.length; text: "Belum ada akun, jadi klipnya hanya disimpan di komputer."; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
                Btn { visible: Store.sendiri && !root.akun.length; text: "Sambungkan akun"; ikon: "tautan"; onClicked: Store.buka("Pengaturan", "Posting") }
            }
        }
    }
}
