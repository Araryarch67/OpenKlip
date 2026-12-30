import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import openklip

// Automation otomatis dari awal sampai berulang, dengan catatan rinci tiap langkah.
Laman {
    id: root
    judul: "Automation"
    lebar: 1100
    readonly property var langkah: [
        {id: "mulai", n: "Mulai", d: "Dijalankan jadwal atau tombol", i: "main"},
        {id: "pindai", n: "Periksa channel", d: "Membaca live yang sudah selesai di tiap channel", i: "segar"},
        {id: "pilih", n: "Urutkan live", d: "Membuang yang sudah dipakai atau tidak diizinkan", i: "daftar"},
        {id: "momen", n: "Cari momen", d: "Membaca transkrip dan memilih satu kejadian utuh", i: "lampu"},
        {id: "unduh", n: "Ambil video", d: "Hanya bagian momennya", i: "unduh"},
        {id: "teks", n: "Judul dan tagar", d: "Menyusun teks supaya mudah ditemukan", i: "pena"},
        {id: "sunting", n: "Edit otomatis", d: "Wajah di atas, subtitle, zoom, efek suara, penutup", i: "gunting"},
        {id: "cek", n: "Periksa hasil", d: "Ukuran, suara, dan panjang video", i: "cek"},
        {id: "posting", n: "Posting", d: "Mengirim ke medsos dan menunggu bukti terbit", i: "kirim"},
        {id: "selesai", n: "Ulangi", d: "Menunggu putaran berikutnya", i: "ulang"}
    ]
    property string pilihan: ""            // putaran lama yang dibuka; kosong = yang terbaru
    property var lama: []
    property var riwayat: []
    readonly property bool terkini: !pilihan || pilihan === Store.flow.cycle
    readonly property var baris: terkini ? Store.flow.rows : lama
    readonly property bool jalan: terkini && !!Store.job && ["run", "recover", "manual", "url"].includes(Store.job.kind)
    readonly property string kini: { if (!jalan || !baris.length) return ""; const b = baris[baris.length - 1]; return b.step === "selesai" ? "" : b.step }
    property double sekarang: Date.now()
    Timer { interval: 1000; repeat: true; running: root.visible; triggeredOnStart: true; onTriggered: root.sekarang = Date.now() }
    function muat() { riwayat = Store.coba("flow.list") || [] }
    function baca(c) { pilihan = c; if (c && c !== Store.flow.cycle) lama = Store.coba("flow.get", {cycle: c}) || [] }
    onVisibleChanged: if (visible) muat()
    Component.onCompleted: muat()
    readonly property string siklus: Store.flow.cycle
    readonly property var kerja: Store.job
    onSiklusChanged: { muat(); if (visible) pilihan = "" }
    onKerjaChanged: muat()
    function catatanDari(id) { return baris.filter(b => b.step === id) }
    function keadaan(id) {
        const l = catatanDari(id)
        if (id === "selesai" && terkini && !jalan) return Store.settings.schedule_enabled && !Store.paused ? "tunggu" : l.length ? hasil(l) : ""
        if (id === kini) return "jalan"
        return l.length ? hasil(l) : ""
    }
    function hasil(l) { const a = l[l.length - 1].level; return a === "salah" ? "salah" : "ok" }
    function warna(k) { return ({ok: Theme.ok, salah: Theme.bad, jalan: Theme.accent, tunggu: Theme.warn})[k] || Theme.faint }
    function lamanya(id) {
        const i = baris.findIndex(b => b.step === id)
        if (i < 0 || ["mulai", "selesai", "posting"].includes(id)) return ""
        let j = baris.length - 1
        while (baris[j].step !== id) j--
        const akhir = id === kini ? sekarang : new Date((baris[j + 1] || baris[j]).at).getTime()
        const s = Math.max(0, (akhir - new Date(baris[i].at).getTime()) / 1000)
        return s < 1 ? "" : s < 60 ? Math.round(s) + " dtk" : Math.floor(s / 60) + " mnt " + Math.round(s % 60) + " dtk"
    }
    readonly property string berikut: {
        if (Store.job) return "Berjalan sekarang"
        if (Store.paused) return "Dijeda"
        if (!Store.settings.schedule_enabled) return "Manual, tidak berulang sendiri"
        if (!Store.next_run) return "Sebentar lagi"
        const s = Math.max(0, Math.round((new Date(Store.next_run).getTime() - sekarang) / 1000))
        return "Mulai lagi dalam " + Theme.jam(s)
    }
    aksi: [
        Btn { text: Store.settings.schedule_enabled ? Store.paused ? "Lanjutkan" : "Jeda" : "Nyalakan pengulangan"; ikon: Store.settings.schedule_enabled && !Store.paused ? "jeda" : "ulang"
            onClicked: { if (!Store.settings.schedule_enabled) Store.simpan({schedule_enabled: true}); else Store.call("run.pause", {paused: !Store.paused}) } },
        Btn { text: "Hentikan"; danger: true; visible: !!Store.job && ["run", "url"].includes(Store.job.kind); onClicked: Store.call("run.stop") },
        Btn { text: "Jalankan sekarang"; primary: true; ikon: "main"; enabled: !Store.job; onClicked: Store.call("run.now") }
    ]

    // Peta langkah: terlihat sekaligus, berputar kembali ke awal.
    Kartu {
        id: peta
        judul: root.terkini ? root.jalan ? "Sedang berjalan" : root.baris.length ? "Putaran terakhir" : "Belum pernah berjalan" : "Putaran " + root.pilihan.slice(1)
        info: root.berikut + (Store.settings.schedule_enabled ? ". Berulang tiap " + Store.settings.schedule_minutes + " menit." : "")
        GridLayout {
            Layout.fillWidth: true
            columns: root.width > 900 ? 10 : 5
            columnSpacing: 0; rowSpacing: 14
            Repeater {
                model: root.langkah
                delegate: Item {
                    id: nd
                    required property var modelData
                    required property int index
                    readonly property string k: { root.baris; root.kini; Store.next_run; return root.keadaan(modelData.id) }
                    Layout.fillWidth: true; Layout.preferredWidth: 10; implicitHeight: 74
                    Rectangle { visible: nd.index < 9; x: parent.width / 2 + 22; width: parent.width - 44; y: 19; height: 2; color: ["ok", "salah"].includes(nd.k) ? Theme.line : Theme.hover }
                    Rectangle { id: bl; anchors.horizontalCenter: parent.horizontalCenter; width: 40; height: 40; radius: 20
                        color: nd.k ? Qt.alpha(root.warna(nd.k), 0.16) : Theme.raised; border { width: nd.k === "jalan" ? 2 : 1; color: nd.k ? root.warna(nd.k) : Theme.line }
                        Ikon { anchors.centerIn: parent; name: nd.modelData.i; size: 18; color: nd.k ? root.warna(nd.k) : Theme.faint }
                        SequentialAnimation on opacity { running: nd.k === "jalan" && root.visible; loops: Animation.Infinite; onRunningChanged: if (!running) bl.opacity = 1
                            NumberAnimation { to: 0.45; duration: 700; easing.type: Easing.InOutSine } NumberAnimation { to: 1; duration: 700; easing.type: Easing.InOutSine } } }
                    Txt { y: 46; width: parent.width - 6; x: 3; horizontalAlignment: Text.AlignHCenter; text: nd.modelData.n; font.pixelSize: 12; color: nd.k ? Theme.text : Theme.dim; maximumLineCount: 2; elide: Text.ElideRight }
                }
            }
        }
    }
    RowLayout {
        Layout.fillWidth: true; spacing: 16
        Kartu {
            judul: "Yang dilakukan"
            info: root.baris.length ? Theme.waktu(root.baris[0].at) + ", " + root.baris.length + " catatan" : ""
            Layout.alignment: Qt.AlignTop
            jarak: 0
            Kosong { visible: !root.baris.length; ikon: "main"; judul: "Belum ada catatan"; isi: "Tekan Jalankan sekarang. Setiap langkah muncul di sini saat dikerjakan." }
            Repeater {
                model: root.baris.length ? root.langkah : []
                delegate: RowLayout {
                    id: lk
                    required property var modelData
                    required property int index
                    readonly property var catatan: root.catatanDari(modelData.id)
                    readonly property string k: { root.baris; root.kini; Store.next_run; return root.keadaan(modelData.id) }
                    Layout.fillWidth: true; spacing: 14
                    Item { Layout.fillHeight: true; Layout.preferredWidth: 14
                        Rectangle { visible: lk.index < 9; x: 6; y: 16; width: 2; height: parent.height - 8; color: Theme.line }
                        Rectangle { y: 4; width: 14; height: 14; radius: 7; color: lk.k ? root.warna(lk.k) : Theme.panel; border { width: 2; color: lk.k ? root.warna(lk.k) : Theme.line } } }
                    ColumnLayout {
                        Layout.fillWidth: true; Layout.bottomMargin: 18; spacing: 5
                        RowLayout { Layout.fillWidth: true; spacing: 10
                            Txt { text: lk.modelData.n; bold: true; color: lk.k ? Theme.text : Theme.dim }
                            Pill { visible: !!lk.k; kind: ({ok: "ok", salah: "bad", jalan: "accent", tunggu: "warn"})[lk.k] || ""; text: ({ok: "Selesai", salah: "Gagal", jalan: "Sedang dikerjakan", tunggu: "Menunggu"})[lk.k] || "" }
                            Item { Layout.fillWidth: true }
                            Txt { dim: true; font.pixelSize: 12; text: { root.sekarang; return root.lamanya(lk.modelData.id) } } }
                        Txt { visible: !lk.catatan.length || lk.modelData.id === "selesai"; dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: lk.modelData.id === "selesai" && root.terkini ? root.berikut : lk.modelData.d }
                        Repeater {
                            model: lk.catatan
                            delegate: RowLayout {
                                required property var modelData
                                Layout.fillWidth: true; spacing: 10
                                Txt { text: { const d = new Date(modelData.at); return Theme.pad(d.getHours()) + ":" + Theme.pad(d.getMinutes()) + ":" + Theme.pad(d.getSeconds()) } color: Theme.faint; font.pixelSize: 12; font.features: ({tnum: 1}); Layout.preferredWidth: 58; Layout.alignment: Qt.AlignTop }
                                Txt { text: modelData.message; font.pixelSize: 13; Layout.fillWidth: true; color: modelData.level === "salah" ? Theme.bad : modelData.level === "info" ? Theme.dim : Theme.text; wrapMode: Text.Wrap }
                            }
                        }
                    }
                }
            }
        }
        Kartu {
            judul: "Putaran sebelumnya"
            Layout.alignment: Qt.AlignTop; Layout.fillWidth: false; Layout.preferredWidth: 290
            visible: root.riwayat.length > 1
            jarak: 4
            Repeater {
                model: root.riwayat
                delegate: AbstractButton {
                    id: rw
                    required property var modelData
                    readonly property bool dipilih: root.terkini ? modelData.cycle === Store.flow.cycle : modelData.cycle === root.pilihan
                    Layout.fillWidth: true; padding: 9
                    Accessible.name: judulnya.text
                    onClicked: root.baca(modelData.cycle)
                    background: Rectangle { radius: 8; color: rw.dipilih ? Theme.accentSoft : rw.hovered ? Theme.hover : "transparent"; border { width: rw.visualFocus ? 1 : 0; color: Theme.accent } }
                    contentItem: ColumnLayout { spacing: 2
                        Txt { id: judulnya; font.pixelSize: 13; text: (rw.modelData.cycle[0] === "r" ? "Putaran " : "Klip manual ") + rw.modelData.cycle.slice(1) + ", " + Theme.waktu(rw.modelData.at) }
                        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: rw.modelData.message; maximumLineCount: 2; elide: Text.ElideRight } }
                }
            }
        }
    }
}
