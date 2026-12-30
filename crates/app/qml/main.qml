import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Window
import Qt.labs.platform
import openklip

ApplicationWindow {
    id: win
    Component.onCompleted: Store.jendela = win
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
    Connections { target: Store; property int awal: Store.raise; function onRaiseChanged() { win.tampil() }
        function onAdaKabar(k) {
            Store.toast = {kind: k.good ? "puji" : "awas", text: k.title + " " + k.body}
            if (tray.visible && !(win.visible && win.active)) tray.showMessage(k.title, k.body + (k.tip ? "\n" + k.tip : ""))
        } }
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
    font.family: Theme.font
    palette { window: Theme.panel; windowText: Theme.text; base: Theme.bg; text: Theme.text; button: Theme.raised; buttonText: Theme.text; highlight: Theme.accent; highlightedText: Theme.diAccent; mid: Theme.line; dark: Theme.line; toolTipBase: Theme.hover; toolTipText: Theme.text }

    FontLoader { source: Theme.url(Store.catalog.fonts + "/Inter-Regular.ttf") }
    FontLoader { source: Theme.url(Store.catalog.fonts + "/Inter-Bold.ttf") }
    FontLoader { source: Theme.url(Store.catalog.fonts + "/SpaceGrotesk-Regular.ttf") }
    FontLoader { source: Theme.url(Store.catalog.fonts + "/SpaceGrotesk-Bold.ttf") }
    FontLoader { source: Theme.url(Store.catalog.fonts + "/Bangers-Regular.ttf") }

    readonly property bool penuh: ["Editor", "Foto"].includes(Store.page)
    // Lima tujuan saja di samping; laman lain jadi tab di dalamnya. Nama laman tetap, supaya semua pintasan lama jalan.
    readonly property var menu: [
        {n: "Ringkasan", t: "Beranda", i: "rumah"},
        {n: "Klip", i: "klip"},
        {n: "Buat", i: "gunting", anak: ["Buat", "Editor", "Foto", "Animasi"]},
        {n: "Unggah", t: "Posting", i: "kirim", tab: [["Unggah", "Unggah video"], ["Tulis", "Tulis post"], ["Kalender", "Kalender"], ["Publikasi", "Terkirim"], ["Analitik", "Analitik"], ["Inbox", "Inbox"], ["Ide", "Ide"], ["Pustaka", "Pustaka"]]},
        {n: "Alur", t: "Automation", i: "putar", tab: [["Alur", "Langkah"], ["Kandidat", "Kandidat"]]},
    ]
    function milik(m, p) { return m.n === p || (m.anak || []).includes(p) || (m.tab || []).some(t => t[0] === p) }
    readonly property var tab: { const m = menu.find(m => milik(m, Store.page)); return m && m.tab || [] }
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
            ColumnLayout {
                anchors { fill: parent; margins: 12 }
                spacing: 4
                RowLayout {
                    Layout.margins: 8; Layout.bottomMargin: 12
                    spacing: 9
                    Rectangle { width: 28; height: 28; radius: 8; color: Theme.accent; Ikon { anchors.centerIn: parent; name: "gunting"; color: Theme.diAccent; size: 18 } }
                    Txt { text: "OpenKlip"; bold: true; font.pixelSize: 17 }
                }
                Repeater {
                    model: win.menu
                    delegate: NavBtn { required property var modelData; Layout.fillWidth: true; text: modelData.t || modelData.n; ikon: modelData.i; halaman: modelData.n; aktif: win.milik(modelData, Store.page) }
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
        ColumnLayout {
            Layout.fillWidth: true; Layout.fillHeight: true
            spacing: 0
            Item {
                visible: win.tab.length > 0
                Layout.fillWidth: true; implicitHeight: 60
                Grup { x: 28; y: 10
                    Repeater { model: win.tab; delegate: Btn { required property var modelData; text: modelData[1]; on: Store.page === modelData[0]; onClicked: Store.page = modelData[0] } } }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
            }
            Item {
                Layout.fillWidth: true; Layout.fillHeight: true
                clip: true
                Repeater {
                    model: ["Ringkasan", "Buat", "Alur", "Kandidat", "Klip", "Publikasi", "Editor", "Foto", "Animasi", "Unggah", "Tulis", "Kalender", "Inbox", "Analitik", "Ide", "Pustaka", "Pengaturan"]
                    delegate: Loader {
                        id: lm
                        required property string modelData
                        // Laman bervideo dilepas saat ditinggalkan: pemutarnya memakan ratusan MB. Isinya tersimpan di mesin.
                        readonly property bool berat: ["Editor", "Klip"].includes(modelData)
                        anchors.fill: parent
                        visible: Store.page === modelData
                        active: false
                        focus: visible
                        onVisibleChanged: if (visible) active = true
                        Component.onCompleted: if (visible) active = true
                        source: modelData + ".qml"
                        asynchronous: false
                        Timer { running: lm.berat && lm.active && (!lm.visible || !win.visible); interval: 15000; onTriggered: { lm.active = false; gc() } }
                        Connections { target: win; function onVisibleChanged() { if (win.visible && lm.visible) lm.active = true } }
                    }
                }
            }
        }
    }
    Loader { anchors.fill: parent; active: !!Store.panduan || !Store.settings.setup_done && Store.settings.setup_done !== undefined && !win.uji; source: "Panduan.qml" }

    Rectangle {
        id: toast
        property var isi: Store.toast
        readonly property bool jelek: !!isi && isi.kind === "error"
        readonly property bool awas: !!isi && isi.kind === "awas"
        visible: opacity > 0
        opacity: isi ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 120 } }
        z: 99
        anchors { bottom: parent.bottom; bottomMargin: 24; horizontalCenter: parent.horizontalCenter }
        width: Math.min(tt.implicitWidth + 70, 640); height: tt.height + 24
        radius: 16
        color: Theme.hover
        border.color: isi && isi.kind === "error" ? Theme.bad : Theme.line
        Ikon { x: 14; y: 13; name: toast.jelek ? "tutup" : toast.awas ? "kurang" : "cek"; color: toast.jelek ? Theme.bad : toast.awas ? Theme.warn : Theme.ok; size: 16 }
        Txt { id: tt; x: 40; y: 12; width: Math.min(implicitWidth, 560); text: toast.isi ? toast.isi.text : ""; font.pixelSize: 13 }
        TapHandler { onTapped: Store.toast = null }
        Accessible.role: Accessible.AlertMessage
        Accessible.name: tt.text
        Timer { running: !!toast.isi; interval: toast.isi && ["error", "awas", "puji"].includes(toast.isi.kind) ? 9000 : 4500; onTriggered: Store.toast = null }
        onIsiChanged: if (isi) timerUlang.restart()
        Timer { id: timerUlang; interval: 1 }
    }
    }
}
