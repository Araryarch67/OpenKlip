import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Pengaturan"
    lebar: 860
    Row {
        spacing: 6
        Repeater { model: ["Alat", "Posting", "Kanal", "Klip"]; delegate: Btn { required property string modelData; text: modelData; on: Store.settingTab === modelData; onClicked: Store.settingTab = modelData } }
    }
    Loader { Layout.fillWidth: true; source: Store.settingTab + (Store.settingTab === "Klip" ? "Atur.qml" : ".qml") }
}
