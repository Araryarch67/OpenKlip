import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Pengaturan"
    lebar: 860
    aksi: Btn { text: "Buka panduan"; ikon: "lampu"; onClicked: Store.panduan = "awal" }
    Row {
        spacing: 6
        Repeater { model: ["Kanal", "Posting", "Klip", "Alat"]; delegate: Btn { required property string modelData; text: modelData === "Kanal" ? "Channel" : modelData; on: Store.settingTab === modelData; onClicked: Store.settingTab = modelData } }
    }
    Loader { Layout.fillWidth: true; source: Store.settingTab + (Store.settingTab === "Klip" ? "Atur.qml" : ".qml") }
    Kartu {
        visible: Store.settingTab === "Alat"
        judul: "Saat jendela ditutup"
        Saklar { text: "Tetap bekerja di area ikon sistem"; checked: Store.settings.tray !== false; Layout.fillWidth: true; onDiubah: on => { if (!Store.simpan({tray: on})) checked = !on } }
        Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Jadwal, pembuatan klip, dan posting terus berjalan. Untuk berhenti, klik kanan ikonnya lalu pilih Keluar. Desktop yang tidak punya area ikon akan menutup aplikasinya seperti biasa." }
    }
    Loader { Layout.fillWidth: true; active: Store.settingTab === "Alat"; visible: active; source: "Mcp.qml" }
}
