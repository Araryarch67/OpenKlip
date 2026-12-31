import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Pengaturan"
    lebar: 860
    aksi: Btn { text: "Buka panduan"; ikon: "lampu"; onClicked: Store.panduan = "awal" }
    Grup {
        Repeater { model: ["Kanal", "Posting", "Klip", "AI", "Alat"]; delegate: Btn { required property string modelData; text: modelData === "Kanal" ? "Channel" : modelData; on: Store.settingTab === modelData; onClicked: Store.settingTab = modelData } }
    }
    Loader { Layout.fillWidth: true; source: ({Klip: "KlipAtur.qml", AI: "Mcp.qml"})[Store.settingTab] || Store.settingTab + ".qml" }
    Loader { Layout.fillWidth: true; active: Store.settingTab === "Alat"; visible: active; source: "Pembaruan.qml" }
    Kartu {
        visible: Store.settingTab === "Alat"
        judul: "Warna tampilan"
        Flow { Layout.fillWidth: true; spacing: 12
            Repeater { model: Theme.warna
                delegate: Bunga { id: wr; required property var modelData; readonly property bool dipakai: (Store.settings.accent || "oranye") === modelData.id
                    width: 48; height: 48; kelopak: 7; color: Theme.tone(78, 52, modelData.h); activeFocusOnTab: true; garis: activeFocus ? 3 : 0; warnaGaris: Theme.text
                    Accessible.role: Accessible.RadioButton; Accessible.name: modelData.name
                    function pakai() { Store.simpan({accent: modelData.id}) }
                    Keys.onSpacePressed: pakai(); Keys.onReturnPressed: pakai()
                    TapHandler { onTapped: wr.pakai() } HoverHandler { cursorShape: Qt.PointingHandCursor }
                    Ikon { visible: wr.dipakai; anchors.centerIn: parent; name: "cek"; size: 20; color: Theme.tone(18, 36, wr.modelData.h) } } } }
    }
    Kartu {
        visible: Store.settingTab === "Alat"
        judul: "Saat jendela ditutup"
        Saklar { text: "Tetap bekerja di area ikon sistem"; checked: Store.settings.tray !== false; Layout.fillWidth: true; onDiubah: on => { if (!Store.simpan({tray: on})) checked = !on } }
        Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Jadwal, pembuatan klip, dan posting terus berjalan. Untuk berhenti, klik kanan ikonnya lalu pilih Keluar. Desktop yang tidak punya area ikon akan menutup aplikasinya seperti biasa." }
    }
    Loader { Layout.fillWidth: true; active: Store.settingTab === "Alat"; visible: active; source: "Ponsel.qml" }
}
