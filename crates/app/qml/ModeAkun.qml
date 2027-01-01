import QtQuick
import QtQuick.Layouts
import openklip

// Kalau satu platform punya lebih dari satu akun: klipnya ke semua, atau digilir.
ColumnLayout {
    spacing: 8; Layout.fillWidth: true
    Txt { text: "Kalau akunnya lebih dari satu"; bold: true }
    Grup {
        Btn { text: "Kirim ke semua"; on: Store.settings.account_mode !== "giliran"; onClicked: Store.simpan({account_mode: "semua"}) }
        Btn { text: "Bergantian"; on: Store.settings.account_mode === "giliran"; onClicked: Store.simpan({account_mode: "giliran"}) } }
    Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: Store.settings.account_mode === "giliran" ? "Satu klip hanya masuk ke satu akun, digilir. Isi tiap akun jadi berbeda." : "Klip yang sama masuk ke semua akun. Video kembar di banyak channel bisa dianggap konten berulang; pilih Bergantian kalau mau lebih aman." }
}
