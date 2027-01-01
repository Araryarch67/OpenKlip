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
        {id: "pindai", n: "Periksa channel", d: "Membaca live yang sudah selesai di tiap channel dan topik", i: "segar"},
        {id: "pilih", n: "Urutkan live", d: "Membuang yang sudah dipakai atau tidak diizinkan", i: "daftar"},
        {id: "momen", n: "Cari momen", d: "Membaca transkrip dan memilih satu kejadian utuh", i: "lampu"},
        {id: "unduh", n: "Ambil video", d: "Hanya bagian momennya", i: "unduh"},
        {id: "teks", n: "Judul dan tagar", d: "Menyusun teks supaya mudah ditemukan", i: "pena"},
        {id: "sunting", n: "Edit otomatis", d: "Wajah di atas, subtitle, zoom, efek suara, penutup", i: "gunting"},
        {id: "cek", n: "Periksa hasil", d: "Ukuran, suara, dan panjang video", i: "cek"},
        {id: "posting", n: "Posting", d: "Mengirim ke medsos dan menunggu bukti terbit", i: "kirim"},
        {id: "riset", n: "Riset SEO", d: "Selama menunggu, mempelajari video yang sedang ramai untuk putaran berikutnya", i: "grafik"},
        {id: "selesai", n: "Ulangi", d: "Menunggu putaran berikutnya", i: "putar"}
    ]
    property string pilihan: ""            // putaran lama yang dibuka; kosong = yang terbaru
    property var lama: []
    property var riwayat: []
    // Putaran yang sedang berjalan; bisa lebih dari satu sekaligus.
    readonly property var serentak: Store.jobs.filter(j => !!j.cycle)
    readonly property string tampil: pilihan || Store.flow.cycle
    readonly property var dilihat: serentak.find(j => j.cycle === tampil) || null
    readonly property bool terkini: !!dilihat || tampil === Store.flow.cycle
    readonly property var baris: dilihat ? dilihat.rows : terkini ? Store.flow.rows : lama
    function namaAuto(id) { const a = (Store.settings.automations || []).find(x => x.id === id); return a ? a.name : "Automation" }
    readonly property bool jalan: terkini && !!Store.job && ["run", "recover", "manual", "url"].includes(Store.job.kind)
    readonly property string kini: { if (!jalan || !baris.length) return ""; const b = baris[baris.length - 1]; return ["selesai", "riset", "tunggu"].includes(b.step) ? "" : b.step }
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
    // Putaran yang sedang dilihat baru saja selesai: catatannya diambil sekali lagi dari riwayat.
    onDilihatChanged: if (!dilihat && !terkini) lama = Store.coba("flow.get", {cycle: pilihan}) || []
    function catatanDari(id) { return baris.filter(b => b.step === id) }
    function keadaan(id) {
        const l = catatanDari(id)
        if (id === "selesai" && terkini && !jalan) return Store.settings.schedule_enabled && !Store.paused ? "tunggu" : l.length ? hasil(l) : ""
        if (id === kini || id === "riset" && terkini && !!Store.learning) return "jalan"
        return l.length ? hasil(l) : ""
    }
    function hasil(l) { const a = l[l.length - 1].level; return a === "salah" ? "salah" : "ok" }
    function warna(k) { return ({ok: Theme.ok, salah: Theme.bad, jalan: Theme.accent, tunggu: Theme.warn})[k] || Theme.faint }
    function lamanya(id) {
        const i = baris.findIndex(b => b.step === id)
        if (i < 0 || ["mulai", "selesai", "posting", "riset"].includes(id)) return ""
        let j = baris.length - 1
        while (baris[j].step !== id) j--
        const akhir = id === kini ? sekarang : new Date((baris[j + 1] || baris[j]).at).getTime()
        const s = Math.max(0, (akhir - new Date(baris[i].at).getTime()) / 1000)
        return s < 1 ? "" : s < 60 ? Math.round(s) + " dtk" : Math.floor(s / 60) + " mnt " + Math.round(s % 60) + " dtk"
    }
    // Langkah yang dibuka atau ditutup pengguna; sisanya mengikuti keadaannya.
    property var buka: ({})
    function terbuka(id) { const k = keadaan(id); return id in buka ? buka[id] : k === "jalan" || k === "salah" }
    function atur(id, on) { const x = Object.assign({}, buka); x[id] = on; buka = x }
    readonly property bool semua: { baris; kini; buka; return langkah.every(l => !catatanDari(l.id).length || terbuka(l.id)) }
    onPilihanChanged: buka = ({})
    // Yang diperagakan: langkah yang sedang jalan, atau contoh yang berputar saat tidak ada pekerjaan.
    property int contoh: 0
    readonly property bool nyata: !!kini || !!Store.learning
    readonly property string panggung: kini || (Store.learning ? "riset" : langkah[contoh].id)
    readonly property var isiPanggung: langkah.find(l => l.id === panggung) || langkah[0]
    Timer { interval: 3200; repeat: true; running: root.visible && !root.nyata; onTriggered: root.contoh = (root.contoh + 1) % root.langkah.length }
    readonly property string berikut: {
        if (Store.job) return "Berjalan sekarang"
        if (Store.paused) return "Dijeda"
        if (!Store.settings.schedule_enabled) return "Manual, tidak berulang sendiri"
        if (!Store.next_run) return "Sebentar lagi"
        const s = Math.max(0, Math.round((new Date(Store.next_run).getTime() - sekarang) / 1000))
        return s > 3 * 3600 ? "Jadwal berikutnya " + Theme.waktu(Store.next_run) : "Mulai lagi dalam " + Theme.jam(s)
    }
    aksi: [
        Btn { text: Store.settings.schedule_enabled ? Store.paused ? "Lanjutkan" : "Jeda" : "Nyalakan pengulangan"; ikon: Store.settings.schedule_enabled && !Store.paused ? "jeda" : "putar"
            onClicked: { if (!Store.settings.schedule_enabled) Store.simpan({schedule_enabled: true}); else Store.call("run.pause", {paused: !Store.paused}) } },
        Btn { text: "Hentikan"; danger: true; visible: !!Store.job && ["run", "url"].includes(Store.job.kind); onClicked: Store.call("run.stop", {automation: root.serentak.length > 1 && root.dilihat ? root.dilihat.automation : ""}) },
        Btn { text: "Jalankan sekarang"; primary: true; ikon: "main"; enabled: { Store.jobs; return Store.bisaJalan("") } onClicked: Store.call("run.now") }
    ]

    // Peta langkah: terlihat sekaligus, berputar kembali ke awal.
    Kartu {
        id: peta
        judul: root.terkini ? root.jalan ? "Sedang berjalan" : root.baris.length ? "Putaran terakhir" : "Belum pernah berjalan" : ({r: "Putaran ", s: "Riset "}[root.pilihan[0]] || "Klip manual ") + root.pilihan.slice(1)
        aksi: GrupAlir { visible: root.serentak.length > 1
            Repeater { model: root.serentak.length
                delegate: Btn { required property int index; readonly property var j: root.serentak[index] || ({cycle: "", automation: ""}); text: root.namaAuto(j.automation); on: j.cycle === root.tampil; ikon: "putar"; onClicked: root.baca(j.cycle) } } }
        info: root.berikut + (Store.settings.schedule_enabled ? ". Berulang tiap " + Store.settings.schedule_minutes + " menit." : "")
        Rectangle {
            Layout.fillWidth: true; radius: 16; color: Theme.bg
            implicitHeight: root.width > 760 ? 220 : 330
            GridLayout {
                anchors { fill: parent; margins: 14 }
                columns: root.width > 760 ? 2 : 1; columnSpacing: 24
                SimulasiAlur { Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 3; langkah: root.panggung; gerak: root.visible
                    sisa: Store.next_run && !Store.paused && !Store.job ? Theme.jam(Math.max(0, (new Date(Store.next_run).getTime() - root.sekarang) / 1000)) : "" }
                ColumnLayout { Layout.fillWidth: true; Layout.preferredWidth: 2; Layout.alignment: Qt.AlignVCenter; spacing: 8
                    Pill { text: root.nyata ? "Sedang dikerjakan" : "Contoh cara kerjanya"; kind: root.nyata ? "accent" : "" }
                    Txt { text: root.isiPanggung.n; bold: true; font.pixelSize: 22; Layout.fillWidth: true }
                    Txt { dim: true; Layout.fillWidth: true; maximumLineCount: 4; elide: Text.ElideRight
                        text: { const l = root.kini ? root.catatanDari(root.kini) : []; return l.length ? l[l.length - 1].message : Store.learning ? "Mempelajari video ramai di sekitar " + Store.learning : root.isiPanggung.d } } } }
        }
        GridLayout {
            Layout.fillWidth: true
            columns: root.width > 900 ? 11 : 6
            columnSpacing: 0; rowSpacing: 14
            Repeater {
                model: root.langkah
                delegate: Item {
                    id: nd
                    required property var modelData
                    required property int index
                    readonly property string k: { root.baris; root.kini; Store.next_run; return root.keadaan(modelData.id) }
                    Layout.fillWidth: true; Layout.preferredWidth: 10; implicitHeight: 74
                    Rectangle { visible: nd.index < 10; x: parent.width / 2 + 22; width: parent.width - 44; y: 19; height: 2; color: ["ok", "salah"].includes(nd.k) ? Qt.alpha(root.warna(nd.k), 0.5) : Theme.hover
                        Rectangle { id: tt; visible: nd.k === "jalan" && root.visible; y: -2; width: 6; height: 6; radius: 3; color: Theme.accent
                            NumberAnimation on x { running: tt.visible; from: 0; to: Math.max(1, nd.width - 50); duration: 1100; loops: Animation.Infinite; easing.type: Easing.InOutQuad } } }
                    TapHandler { enabled: root.catatanDari(nd.modelData.id).length > 0; onTapped: root.atur(nd.modelData.id, !root.terbuka(nd.modelData.id)) }
                    Bunga { id: bl; anchors.horizontalCenter: parent.horizontalCenter; y: -2; width: 46; height: 46; kelopak: 5 + nd.index % 3; putar: nd.k === "jalan" && root.visible
                        color: nd.k ? Qt.alpha(root.warna(nd.k), 0.16) : Theme.raised; garis: nd.k === "jalan" ? 2 : 1; warnaGaris: nd.k ? root.warna(nd.k) : Theme.line
                        Ikon { anchors.centerIn: parent; name: nd.modelData.i; size: 18; color: nd.k ? root.warna(nd.k) : Theme.faint }
                        SequentialAnimation on opacity { running: nd.k === "jalan" && root.visible; loops: Animation.Infinite; onRunningChanged: if (!running) bl.opacity = 1
                            NumberAnimation { to: 0.45; duration: 700; easing.type: Easing.InOutSine } NumberAnimation { to: 1; duration: 700; easing.type: Easing.InOutSine } } }
                    Txt { y: 46; width: parent.width - 6; x: 3; horizontalAlignment: Text.AlignHCenter; text: nd.modelData.n; font.pixelSize: 12; color: nd.k ? Theme.text : Theme.dim; maximumLineCount: 2; elide: Text.ElideRight }
                }
            }
        }
    }
    DaftarAutomation {}
    RowLayout {
        Layout.fillWidth: true; spacing: 16
        Kartu {
            judul: "Yang dilakukan"
            info: root.baris.length ? Theme.waktu(root.baris[0].at) + ", " + root.baris.length + " catatan" : ""
            Layout.alignment: Qt.AlignTop
            jarak: 0
            aksi: Btn { visible: root.baris.length > 0; kecil: true; flat2: true; text: root.semua ? "Tutup semua" : "Buka semua"; ikon: root.semua ? "atas" : "bawah"; onClicked: { const on = !root.semua, x = {}; for (const l of root.langkah) x[l.id] = on; root.buka = x } }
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
                        Rectangle { visible: lk.index < 10; x: 6; y: 16; width: 2; height: parent.height - 8; color: Theme.line }
                        Rectangle { y: 4; width: 14; height: 14; radius: 7; color: lk.k ? root.warna(lk.k) : Theme.panel; border { width: 2; color: lk.k ? root.warna(lk.k) : Theme.line } } }
                    ColumnLayout {
                        id: isi
                        readonly property bool on: { root.baris; root.kini; root.buka; Store.learning; return root.terbuka(lk.modelData.id) }
                        Layout.fillWidth: true; Layout.bottomMargin: 8; spacing: 4
                        AbstractButton {
                            id: kepala
                            Layout.fillWidth: true; Layout.topMargin: -7; leftPadding: 10; rightPadding: 10; topPadding: 7; bottomPadding: 7
                            enabled: lk.catatan.length > 0; hoverEnabled: true
                            Accessible.name: lk.modelData.n + (isi.on ? ", terbuka" : ", tertutup")
                            onClicked: root.atur(lk.modelData.id, !isi.on)
                            HoverHandler { cursorShape: kepala.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
                            background: Rectangle { radius: Theme.r; color: kepala.hovered && kepala.enabled ? Theme.raised : "transparent"; border { width: kepala.visualFocus ? 2 : 0; color: Theme.accent } }
                            contentItem: ColumnLayout { spacing: 3
                                RowLayout { Layout.fillWidth: true; spacing: 10
                                    Txt { text: lk.modelData.n; bold: true; color: lk.k ? Theme.text : Theme.dim }
                                    Pill { visible: !!lk.k; kind: ({ok: "ok", salah: "bad", jalan: "accent", tunggu: "warn"})[lk.k] || ""; text: ({ok: "Selesai", salah: "Gagal", jalan: "Sedang dikerjakan", tunggu: "Menunggu"})[lk.k] || "" }
                                    Item { Layout.fillWidth: true }
                                    Txt { dim: true; font.pixelSize: 12; text: { root.sekarang; const w = root.lamanya(lk.modelData.id), n = lk.catatan.length; return [n > 1 ? n + " catatan" : "", w].filter(x => x).join(", ") } }
                                    Ikon { visible: kepala.enabled; name: "bawah"; size: 16; color: Theme.dim; rotation: isi.on ? 180 : 0; Behavior on rotation { NumberAnimation { duration: 180 } } } }
                                Txt { visible: !isi.on || !lk.catatan.length || lk.modelData.id === "selesai"; dim: true; font.pixelSize: 13; Layout.fillWidth: true; maximumLineCount: 1; elide: Text.ElideRight; wrapMode: Text.NoWrap
                                    text: lk.modelData.id === "selesai" && root.terkini ? root.berikut : lk.catatan.length ? lk.catatan[lk.catatan.length - 1].message : lk.modelData.d } } }
                        Repeater {
                            model: isi.on ? lk.catatan : []
                            delegate: RowLayout {
                                required property var modelData
                                Layout.fillWidth: true; Layout.leftMargin: 10; Layout.rightMargin: 10; spacing: 10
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
                    readonly property bool dipilih: modelData.cycle === root.tampil
                    Layout.fillWidth: true; padding: 9
                    Accessible.name: judulnya.text
                    onClicked: root.baca(modelData.cycle)
                    background: Rectangle { radius: Theme.r; color: rw.dipilih ? Theme.accentSoft : rw.hovered ? Theme.hover : "transparent"; border { width: rw.visualFocus ? 1 : 0; color: Theme.accent } }
                    contentItem: ColumnLayout { spacing: 2
                        Txt { id: judulnya; font.pixelSize: 13; text: ({r: "Putaran ", s: "Riset "}[rw.modelData.cycle[0]] || "Klip manual ") + rw.modelData.cycle.slice(1) + ", " + Theme.waktu(rw.modelData.at) }
                        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 12; text: rw.modelData.message; maximumLineCount: 2; elide: Text.ElideRight } }
                }
            }
        }
    }
}
