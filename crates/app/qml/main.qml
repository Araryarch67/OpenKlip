import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Window
import Qt.labs.platform
import openklip

ApplicationWindow {
    id: win
    // Menutup jendela hanya menyembunyikannya; jadwal dan posting tetap jalan.
    readonly property bool latar: tray.available && Store.settings.tray !== false
    property bool keluar: false // Qt.quit() juga menutup jendela lewat onClosing
    onClosing: c => {
        if (!latar || uji || keluar) return
        c.accepted = false
        hide()
        if (!Store.settings.tray_told) { tray.showMessage("OpenKlip masih bekerja", "Klik ikonnya untuk membuka lagi. Untuk berhenti, pilih Keluar."); Store.simpan({tray_told: true}) }
    }
    function tampil() { show(); raise(); requestActivate() }
    Connections { target: Store; property int awal: Store.raise; function onRaiseChanged() { win.tampil() } }
    SystemTrayIcon {
        id: tray
        visible: available && Store.settings.tray !== false && !win.uji
        icon.source: Theme.url(Store.catalog.icon)
        tooltip: "OpenKlip" + (Store.job ? "\n" + Store.job.label : Store.paused ? "\nDijeda" : Store.next_run ? "\nMulai lagi " + Theme.waktu(Store.next_run) : "")
        onActivated: r => { if (r !== SystemTrayIcon.Context) { if (win.visible && win.active) win.hide(); else win.tampil() } }
        menu: Menu {
            MenuItem { text: "Buka OpenKlip"; onTriggered: win.tampil() }
            MenuSeparator {}
            MenuItem { enabled: false; text: Store.job ? Store.job.label : Store.paused ? "Jadwal dijeda" : Store.settings.schedule_enabled ? "Menunggu putaran berikutnya" : "Tidak ada pekerjaan" }
            MenuItem { text: "Jalankan sekarang"; enabled: !Store.job; onTriggered: Store.call("run.now") }
            MenuItem { visible: !!Store.settings.schedule_enabled; text: Store.paused ? "Lanjutkan jadwal" : "Jeda jadwal"; onTriggered: Store.call("run.pause", {paused: !Store.paused}) }
            MenuSeparator {}
            MenuItem { text: "Keluar"; onTriggered: { win.keluar = true; Qt.quit() } }
        }
    }
    width: 1440; height: 900
    minimumWidth: 1024; minimumHeight: 680
    visible: true
    title: "OpenKlip"
    color: Theme.bg
    palette { window: Theme.panel; windowText: Theme.text; base: Theme.bg; text: Theme.text; button: Theme.raised; buttonText: Theme.text; highlight: Theme.accent; highlightedText: "#1a0d05"; mid: Theme.line; dark: Theme.dim }

    FontLoader { source: Theme.url(Store.catalog.fonts + "/Inter-Regular.ttf") }
    FontLoader { source: Theme.url(Store.catalog.fonts + "/Inter-Bold.ttf") }
    FontLoader { source: Theme.url(Store.catalog.fonts + "/Bangers-Regular.ttf") }

    readonly property bool penuh: ["Editor", "Foto"].includes(Store.page)
    readonly property var menu: [
        {n: "Ringkasan", i: "rumah"}, {n: "Alur", t: "Alur kerja", i: "ulang"}, {n: "Kandidat", i: "daftar"}, {n: "Klip", i: "klip"}, {n: "Publikasi", i: "kirim"},
        {h: "Buat"}, {n: "Editor", t: "Editor video", i: "gunting"}, {n: "Foto", t: "Editor foto", i: "gambar"}, {n: "Animasi", i: "kilau"},
        {h: "Medsos"}, {n: "Tulis", t: "Tulis post", i: "pena"}, {n: "Kalender", i: "kalender"}, {n: "Inbox", i: "kotak"}, {n: "Analitik", i: "grafik"}, {n: "Ide", i: "lampu"}, {n: "Pustaka", i: "gambar"},
    ]
    // `--uji berkas.qml` menjalankan skrip uji tampilan dari luar aplikasi.
    readonly property string uji: { const a = Qt.application.arguments, i = a.indexOf("--uji"); return i > 0 && a[i + 1] || "" }
    Loader { source: win.uji ? Theme.url(win.uji) : ""; onLoaded: item.jendela = win }

    property alias akar: akar
    Rectangle { id: akar; anchors.fill: parent; color: Theme.bg
    RowLayout {
        anchors.fill: parent
        spacing: 0
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: win.penuh ? 0 : 210
            visible: !win.penuh
            color: Theme.panel
            Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Theme.line }
            ColumnLayout {
                anchors { fill: parent; margins: 10 }
                spacing: 2
                RowLayout {
                    Layout.margins: 8; Layout.bottomMargin: 12
                    spacing: 9
                    Rectangle { width: 28; height: 28; radius: 8; color: Theme.accent; Ikon { anchors.centerIn: parent; name: "gunting"; color: "#1a0d05"; size: 18 } }
                    Txt { text: "OpenKlip"; bold: true; font.pixelSize: 17 }
                }
                Repeater {
                    model: win.menu
                    delegate: Loader {
                        id: ml
                        required property var modelData
                        Layout.fillWidth: true
                        sourceComponent: modelData.h ? kepala : tombol
                        Component { id: kepala; Txt { text: ml.modelData.h; dim: true; font.pixelSize: 12; topPadding: 12; bottomPadding: 4; leftPadding: 10 } }
                        Component { id: tombol; NavBtn { text: ml.modelData.t || ml.modelData.n; ikon: ml.modelData.i; halaman: ml.modelData.n } }
                    }
                }
                Item { Layout.fillHeight: true }
                NavBtn { Layout.fillWidth: true; text: "Pengaturan"; ikon: "gir"; halaman: "Pengaturan" }
                RowLayout {
                    Layout.margins: 10
                    spacing: 8
                    Rectangle { width: 8; height: 8; radius: 4; color: Store.job ? Theme.accent : Store.adaAkun ? Theme.ok : Theme.faint }
                    Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 12; elide: Text.ElideRight; wrapMode: Text.NoWrap
                        text: Store.job ? Store.job.label : Store.adaAkun ? Store.sendiri ? Store.accounts.length + " akun tersambung" : "OpenPost terhubung" : "Medsos belum terhubung" }
                }
            }
        }
        Item {
            Layout.fillWidth: true; Layout.fillHeight: true
            clip: true
            Repeater {
                model: ["Ringkasan", "Alur", "Kandidat", "Klip", "Publikasi", "Editor", "Foto", "Animasi", "Tulis", "Kalender", "Inbox", "Analitik", "Ide", "Pustaka", "Pengaturan"]
                delegate: Loader {
                    required property string modelData
                    anchors.fill: parent
                    visible: Store.page === modelData
                    active: false
                    focus: visible
                    onVisibleChanged: if (visible) active = true
                    Component.onCompleted: if (visible) active = true
                    source: modelData + ".qml"
                    asynchronous: false
                }
            }
        }
    }
    Loader { anchors.fill: parent; active: !Store.settings.setup_done && Store.settings.setup_done !== undefined && !win.uji; source: "Panduan.qml" }

    Rectangle {
        id: toast
        property var isi: Store.toast
        visible: opacity > 0
        opacity: isi ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 120 } }
        z: 99
        anchors { bottom: parent.bottom; bottomMargin: 24; horizontalCenter: parent.horizontalCenter }
        width: Math.min(tt.implicitWidth + 70, 640); height: tt.height + 24
        radius: 10
        color: Theme.raised
        border.color: isi && isi.kind === "error" ? Theme.bad : Theme.line
        Ikon { x: 14; y: 13; name: toast.isi && toast.isi.kind === "error" ? "tutup" : "cek"; color: toast.isi && toast.isi.kind === "error" ? Theme.bad : Theme.ok; size: 16 }
        Txt { id: tt; x: 40; y: 12; width: Math.min(implicitWidth, 560); text: toast.isi ? toast.isi.text : ""; font.pixelSize: 13 }
        TapHandler { onTapped: Store.toast = null }
        Accessible.role: Accessible.AlertMessage
        Accessible.name: tt.text
        Timer { running: !!toast.isi; interval: toast.isi && toast.isi.kind === "error" ? 9000 : 4500; onTriggered: Store.toast = null }
        onIsiChanged: if (isi) timerUlang.restart()
        Timer { id: timerUlang; interval: 1 }
    }
    }
}
