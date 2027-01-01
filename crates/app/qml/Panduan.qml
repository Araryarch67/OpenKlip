import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import openklip

// Panduan awal: satu hal per layar, dan selalu jelas tombol mana yang dipencet.
// `Store.panduan` membukanya lagi langsung di bagian tertentu: awal, youtube, facebook, atau instagram.
Rectangle {
    id: root
    color: Theme.bg
    readonly property string bagian: Store.panduan
    readonly property bool sendirian: ["youtube", "facebook", "instagram"].includes(bagian)
    property string tujuan: sendirian ? bagian : ""
    readonly property var ytLayar: ["yt1", "yt2", "yt3"]
    readonly property var metaLayar: ["fb1", "fb2", "fb3", "fb4", "fb5"]
    readonly property var layar: {
        if (tambah) return tujuan === "youtube" ? ["ytTambah"].concat(punya === "lain" ? ytLayar : ["yt3"]) : ["fbTambah"].concat(punya === "lain" ? ["fbPeran"] : [], ["fb5"])
        const l = tujuan === "youtube" ? ytLayar : tujuan ? metaLayar : []
        return sendirian ? l : ["halo", "alat", "ai", "kanal", "izin", "posting"].concat(l, ["selesai"])
    }
    property int n: 0
    // Menambah akun: ditanya dulu akunnya milik siapa, karena kunci Google hanya berlaku untuk akun pembuatnya.
    property bool tambah: false
    property bool ganti: false
    property string punya          // sama | lain
    property string seperti        // akun yang kuncinya dipakai lagi
    property var awal: []          // akun yang sudah ada sebelum panduan dibuka
    property bool masuk: false     // baru saja selesai masuk di browser
    readonly property var ytJadi: tambah ? baruSaja(kanalYt) : ganti && !masuk ? [] : kanalYt
    readonly property var fbJadi: tambah ? baruSaja(halamanFb) : ganti && !masuk ? [] : halamanFb
    readonly property bool kembar: tambah && masuk && !(tujuan === "youtube" ? ytJadi : fbJadi).length
    function baruSaja(l) { return l.filter(a => !awal.includes(a.id)) }
    function pilihPunya(p, id) { punya = p; seperti = id || ""; maju() }
    readonly property string kini: layar[Math.min(n, layar.length - 1)]
    property string galat
    property bool caraLama: false
    property var berkas: null

    readonly property var wajib: Store.tools.filter(t => t.required || t.id === "whisper" && (t.ok || t.can_install))
    readonly property bool alatSiap: Store.tools.length > 0 && !Store.tools.some(t => t.required && !t.ok)
    readonly property bool memasang: Store.tools.some(t => t.installing)
    readonly property var aktif: Store.settings.channels.filter(c => c.enabled)
    function akun(p) { return Store.accounts.filter(a => p.includes(a.platform) && a.active) }
    readonly property var kanalYt: akun(["youtube"])
    readonly property bool ig: tujuan === "instagram"
    readonly property var halamanFb: akun([ig ? "instagram" : "facebook"])
    function sebut(p) { return akun([p]).map(a => a.name).join(", ") }
    // Layar yang selesai dengan sendirinya langsung lanjut setelah centangnya sempat terlihat.
    readonly property bool beres: kini === "alat" && alatSiap
    onBeresChanged: if (beres && !diam.running) lanjutSendiri.restart()
    Timer { id: diam; interval: 400 }
    Timer { id: lanjutSendiri; interval: 1500; onTriggered: if (root.beres) root.maju() }
    onKanalYtChanged: if (kanalYt.length) galat = ""
    onHalamanFbChanged: if (halamanFb.length) galat = ""
    onKiniChanged: { galat = ""; diam.restart(); lanjutSendiri.stop(); gulir.contentY = 0 }

    function maju() { if (n + 1 < layar.length) n++; else tutup() }
    function mundur() { if (n > 0) n--; else if (sendirian) tutup() }
    function tutup() { Store.panduan = ""; Store.tambahAkun = false; if (!Store.settings.setup_done) Store.simpan({setup_done: true}) }
    function kanal(i, p) { const l = JSON.parse(JSON.stringify(Store.settings.channels)); Object.assign(l[i], p); return Store.simpan({channels: l}) }
    function sambung(a) { galat = ""; masuk = false; const r = Store.call("accounts.connect", seperti ? {platform: a, id: seperti} : {platform: a}); if (r) Store.web(r.url) }
    function pakai(p) { if (Store.call("accounts.google_app", {path: p, new: tambah}) !== undefined) { galat = ""; berkas = null; if (kini === "yt1") maju() } }
    Connections { target: Store; function onToastChanged() { if (Store.toast && Store.toast.kind === "error") root.galat = Store.toast.text; else if (Store.toast && Store.toast.text.startsWith("Tersambung:")) { root.galat = ""; root.masuk = true } } }
    Component.onCompleted: { ganti = Store.gantiKunci; tambah = sendirian && Store.tambahAkun; awal = Store.accounts.map(a => a.id); if (!tambah && !Store.gantiKunci && sendirian) n = bagian === "youtube" ? (Store.apps.google ? 2 : 0) : Store.apps.meta ? 4 : 0; Store.gantiKunci = false }

    Timer { running: root.kini === "yt1" && !Store.apps.google || root.kini === "yt1" && root.sendirian; interval: 2000; repeat: true; triggeredOnStart: true; onTriggered: root.berkas = Store.coba("accounts.google_find", {new: root.tambah}) || null }
    PilihBerkas { id: klien; jenis: "data"; onDipilih: p => root.pakai(p) }
    PilihBerkas { id: cari; property string alat; title: "Pilih " + (alat === "ffmpeg" ? "ffmpeg" : "yt-dlp"); onDipilih: p => Store.call("tools.locate", {id: alat, path: p}) }

    MouseArea { anchors.fill: parent }

    component Judul: Txt { bold: true; font.pixelSize: 28; Layout.fillWidth: true }
    component Ket: Txt { dim: true; font.pixelSize: 16; lineHeight: 1.25; Layout.fillWidth: true }
    component Layar: ColumnLayout { property string nama; visible: root.kini === nama; spacing: 18; Layout.fillWidth: true }
    component Kotak: Rectangle { default property alias dalam: kl.data; Layout.fillWidth: true; implicitHeight: kl.implicitHeight + 28; radius: Theme.rKartu; color: Theme.panel
        ColumnLayout { id: kl; x: 14; y: 14; width: parent.width - 28; spacing: 10 } }
    component Beres: RowLayout { property string text; spacing: 10; Bunga { Layout.preferredWidth: 32; Layout.preferredHeight: 32; color: Theme.ok; Ikon { anchors.centerIn: parent; name: "cek"; size: 17; color: Theme.diOk } } Txt { text: parent.text; font.pixelSize: 16; bold: true; Layout.fillWidth: true } }
    component Tunggu: RowLayout { property string text; spacing: 12; BusyIndicator { running: parent.visible; Layout.preferredWidth: 26; Layout.preferredHeight: 26; palette.dark: Theme.accent } Txt { text: parent.text; font.pixelSize: 15; Layout.fillWidth: true } }
    component Pilihan: AbstractButton {
        id: pl
        property string judul; property string ket; property string ikon; property bool utama
        Layout.fillWidth: true; implicitHeight: 84; hoverEnabled: true; Accessible.name: judul
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        background: Rectangle { radius: Theme.rKartu; color: pl.hovered ? Theme.hover : Theme.panel; border.width: pl.utama || pl.visualFocus ? 2 : 1; border.color: pl.utama || pl.visualFocus ? Theme.accent : Theme.line }
        contentItem: RowLayout { spacing: 16; Ikon { name: pl.ikon; size: 26; color: pl.utama ? Theme.accent : Theme.dim; Layout.leftMargin: 18 }
            ColumnLayout { spacing: 3; Layout.fillWidth: true; Txt { text: pl.judul; bold: true; font.pixelSize: 17 } Txt { text: pl.ket; dim: true; font.pixelSize: 14; Layout.fillWidth: true } }
            Ikon { name: "kanan"; color: Theme.dim; Layout.rightMargin: 16 } }
    }

    Row {
        id: jejak
        anchors { top: parent.top; topMargin: 28; horizontalCenter: parent.horizontalCenter }
        spacing: 6
        Repeater { model: root.layar.length; delegate: Rectangle { required property int index; width: index === root.n ? 34 : 18; height: 6; radius: 3; color: index <= root.n ? Theme.accent : Theme.line; Behavior on width { NumberAnimation { duration: 150 } } } }
    }
    Flickable {
        id: gulir
        anchors { fill: parent; topMargin: 60; bottomMargin: 76 }
        contentHeight: Math.max(height, col.implicitHeight + 50)
        clip: true
        ScrollBar.vertical: ScrollBar {}
        ColumnLayout {
            id: col
            width: Math.min(parent.width - 60, 680)
            x: (parent.width - width) / 2
            y: Math.max(20, (gulir.height - implicitHeight) / 2 - 20)
            spacing: 18

            // ---------- mulai ----------
            Layar { nama: "halo"
                Judul { text: "Halo! Yuk siapkan OpenKlip" }
                Ket { text: "Kupandu satu per satu. Tiap layar cuma minta satu hal, dan tombol yang harus dipencet selalu yang paling menyala. Semuanya bisa diubah lagi nanti." }
                Denyut { text: "Mulai"; onClicked: root.maju() }
            }
            Layar { nama: "alat"
                Judul { text: root.alatSiap ? "Alatnya sudah lengkap" : "Pasang alatnya dulu" }
                Ket { text: root.alatSiap ? "OpenKlip menemukan semua yang dibutuhkan di komputermu." : "OpenKlip butuh beberapa alat gratis untuk mengambil dan memotong video. Yang sudah kamu punya langsung dipakai." }
                Tunggu { visible: !Store.tools.length; text: "Memeriksa komputermu…" }
                Repeater { model: root.wajib
                    delegate: Kotak { id: at; required property var modelData
                        RowLayout { spacing: 12; Layout.fillWidth: true
                            Ikon { name: at.modelData.ok ? "cek" : at.modelData.installing ? "unduh" : "kurang"; color: at.modelData.ok ? Theme.ok : Theme.accent; size: 20 }
                            ColumnLayout { spacing: 2; Layout.fillWidth: true
                                Txt { text: at.modelData.name + (at.modelData.required ? "" : " (disarankan)"); font.pixelSize: 15; bold: true }
                                Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: at.modelData.ok ? "Siap dipakai" : at.modelData.installing ? "Sedang dipasang. Tunggu sebentar, jangan ditutup." : at.modelData.why } }
                            Btn { visible: !at.modelData.ok && !at.modelData.installing && at.modelData.required; text: "Sudah punya"; tip: "Tunjukkan berkas programnya"; onClicked: { cari.alat = at.modelData.id; cari.open() } }
                            Btn { visible: !at.modelData.ok && !at.modelData.can_install; text: "Cara pasang"; ikon: "tautan"; onClicked: Store.web(at.modelData.link) }
                        } } }
                Txt { visible: root.wajib.some(t => t.id === "ffmpeg" && !t.ok && !t.can_install); font.pixelSize: 14; Layout.fillWidth: true; text: "FFmpeg dipasang lewat toko aplikasi atau pengelola paket sistemmu. Di Ubuntu dan Debian, buka Terminal lalu jalankan: sudo apt install ffmpeg. Setelah selesai, layar ini tahu sendiri." }
                Tunggu { visible: root.memasang; text: "Sedang memasang…" }
                Denyut { visible: !root.memasang && root.wajib.some(t => !t.ok && t.can_install); tunjuk: !root.alatSiap; text: root.alatSiap ? "Pasang yang disarankan" : "Pasang semuanya"; onClicked: { root.galat = ""; for (const t of root.wajib) if (!t.ok && t.can_install) Store.call("tools.install", {id: t.id}) } }
                Denyut { visible: root.alatSiap && !root.memasang; text: "Lanjut"; onClicked: root.maju() }
                Timer { running: root.kini === "alat" && Store.tools.length > 0 && !root.alatSiap && !root.memasang; interval: 8000; repeat: true; onTriggered: Store.call("tools.check") }
            }
            Layar { nama: "ai"
                readonly property var ada: Store.ai.found
                readonly property bool siap: Store.ai.ok === true && !!Store.settings.ai_planner
                Judul { text: parent.siap ? "AI-mu siap bekerja" : parent.ada.length ? "Sambungkan AI-mu" : "Punya ChatGPT atau Claude?" }
                Ket { text: "AI yang memilih momen, mengedit klip, dan menulis judul serta caption dengan riset SEO. OpenKlip memakai langganan yang sudah kamu punya, tanpa biaya tambahan." }
                Kotak { visible: parent.ada.length > 0
                    Repeater { model: Store.ai.found; delegate: Beres { required property var modelData; text: modelData.name + " ditemukan" } } }
                Kotak { visible: !parent.ada.length
                    Txt { text: "Pasang salah satu, masuk dengan akunmu di sana, lalu kembali ke sini. OpenKlip menemukannya sendiri."; font.pixelSize: 15; Layout.fillWidth: true }
                    Flow { Layout.fillWidth: true; spacing: 8
                        Btn { text: "ChatGPT"; ikon: "unduh"; onClicked: Store.web("https://chatgpt.com/download") }
                        Btn { text: "Claude desktop"; ikon: "unduh"; onClicked: Store.web("https://claude.com/download") }
                        Btn { text: "Antigravity"; ikon: "unduh"; onClicked: Store.web("https://antigravity.google/download") } } }
                Tunggu { visible: !parent.ada.length; text: "Menunggu aplikasi AI terpasang…" }
                Tunggu { visible: parent.ada.length > 0 && Store.preparing; text: Store.ai.login ? "Selesaikan masuknya di browser…" : "Bertanya ke AI-mu…" }
                Txt { visible: !!Store.ai.login; font.pixelSize: 15; Layout.fillWidth: true; text: "AI-nya ketemu, tinggal masuk sekali supaya OpenKlip boleh memakainya. Pakai akun yang sama dengan aplikasinya." }
                Denyut { visible: !!Store.ai.login && !Store.preparing; text: Store.ai.login === "claude" ? "Masuk ke Claude" : "Masuk ke ChatGPT"; ikon: "tautan"; onClicked: { root.galat = ""; Store.call("ai.login") } }
                Denyut { visible: parent.ada.length > 0 && !parent.siap && !Store.preparing && !Store.ai.login; text: Store.ai.ok === false ? "Coba lagi" : "Coba AI-nya"; onClicked: { root.galat = ""; if (Store.simpan({ai_planner: true})) Store.call("ai.test") } }
                Denyut { visible: parent.siap; text: "Lanjut"; onClicked: root.maju() }
                Btn { visible: Store.ai.ok === false && !Store.ai.login && !parent.siap && !Store.preparing; text: "Tetap pakai AI ini, lanjut"; onClicked: root.maju() }
                Btn { visible: !parent.siap; flat2: true; text: "Pakai tanpa AI"; onClicked: { if (Store.simpan({ai_planner: false})) root.maju() } }
                Txt { visible: !parent.siap; dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Tanpa AI klip tetap jadi, dengan template dan subtitle, tanpa teks judul di videonya. Judul postingannya memakai judul live aslinya. Bisa dinyalakan kapan saja di Pengaturan, bagian AI." }
                Timer { running: root.kini === "ai" && !Store.ai.found.length; interval: 5000; repeat: true; onTriggered: Store.call("tools.check") }
            }
            Layar { nama: "kanal"
                Judul { text: "Mau ambil klip dari siapa?" }
                Ket { text: "Pencet nama channelnya. Yang menyala yang dipakai." }
                Flow { Layout.fillWidth: true; spacing: 10
                    Repeater { model: Store.settings.channels
                        delegate: Btn { required property var modelData; required property int index; text: modelData.name; ikon: modelData.enabled ? "cek" : "tambah"; on: modelData.enabled; onClicked: root.kanal(index, {enabled: !modelData.enabled}) } } }
                Isian { id: al; label: "Channel lain? Tempel alamat YouTube-nya di sini"; placeholder: "https://www.youtube.com/@nama"
                    pilihan: Btn { text: "Tambah"; enabled: Store.kanalSah(al.text); onClicked: if (Store.tambahKanal(al.text)) al.text = "" } }
                Isian { id: tp; label: "Atau ikuti topik yang sedang ramai"; placeholder: "Misalnya Prabowo"; bantu: "OpenKlip mencari live yang sudah selesai tentang topik itu"
                    pilihan: Btn { text: "Tambah"; enabled: tp.text.trim().length > 2; onClicked: if (Store.tambahTopik(tp.text)) tp.text = "" } }
                Denyut { text: "Lanjut"; enabled: root.aktif.length > 0; onClicked: root.maju() }
            }
            Layar { nama: "izin"
                readonly property bool ada: root.aktif.some(c => c.media_policy === "yt_dlp_allowed")
                Judul { text: "Channel mana yang membolehkan?" }
                Ket { text: "Nyalakan hanya channel yang memang mengizinkan videonya dijadikan klip, atau channelmu sendiri. OpenKlip cuma mengambil video dari channel yang kamu nyalakan." }
                Kotak { Repeater { model: Store.settings.channels.length
                    delegate: Saklar { required property int index; readonly property var c: Store.settings.channels[index] || ({}); visible: !!c.enabled; Layout.fillWidth: true; font.pixelSize: 15; text: c.name || ""; checked: c.media_policy === "yt_dlp_allowed"; onDiubah: on => root.kanal(index, {media_policy: on ? "yt_dlp_allowed" : "local_only"}) } } }
                Txt { visible: !parent.ada; Layout.fillWidth: true; font.pixelSize: 14; color: Theme.warn; text: "Belum ada yang dinyalakan. OpenKlip belum bisa mengambil video sendiri, tapi kamu tetap bisa mengedit videomu di Editor." }
                Denyut { text: parent.ada ? "Lanjut" : "Lanjut tanpa izin"; tunjuk: parent.ada; primary: parent.ada; onClicked: root.maju() }
            }
            Layar { nama: "posting"
                Judul { text: "Mau posting ke mana?" }
                Ket { text: "Boleh dilewati. Klipnya tetap jadi dan tersimpan di komputermu." }
                Pilihan { judul: "YouTube Shorts"; ikon: "klip"; utama: !root.kanalYt.length; ket: root.kanalYt.length ? "Tersambung: " + root.kanalYt.map(a => a.name).join(", ") : "Paling gampang, sekitar lima menit"; onClicked: { root.tujuan = "youtube"; root.n = Store.apps.google ? 8 : 6 } }
                Pilihan { judul: "Facebook Reels"; ikon: "gambar"; ket: root.sebut("facebook") ? "Tersambung: " + root.sebut("facebook") : "Lebih panjang. Butuh Halaman Facebook"; onClicked: { root.tujuan = "facebook"; root.n = Store.apps.meta ? 10 : 6 } }
                Pilihan { judul: "Instagram Reels"; ikon: "gambar"; ket: root.sebut("instagram") ? "Tersambung: " + root.sebut("instagram") : Store.apps.meta ? "Kuncinya sudah ada, tinggal masuk" : "Butuh akun profesional yang terhubung ke Halaman Facebook"; onClicked: { root.tujuan = "instagram"; root.n = Store.apps.meta ? 10 : 6 } }
                Pilihan { judul: "Nanti saja"; ikon: "kalender"; utama: root.akun(["youtube", "facebook", "instagram"]).length > 0; ket: "Lanjut dan coba buat klip dulu"; onClicked: { root.tujuan = ""; root.n = 6 } }
            }

            // ---------- menambah akun ----------
            Layar { nama: "ytTambah"
                Judul { text: "Tambah channel YouTube" }
                Ket { text: "Channel barunya ada di akun Google yang mana? Ini menentukan langkah berikutnya, karena tiap akun Google butuh kuncinya sendiri." }
                Pilihan { judul: "Akun Google lain"; ikon: "tambah"; utama: true; ket: "Kupandu dari awal: buat kunci, nyalakan YouTube, lalu masuk. Sekitar lima menit"; onClicked: root.pilihPunya("lain") }
                Repeater { model: Store.accounts.filter(a => a.platform === "youtube" && root.awal.includes(a.id))
                    delegate: Pilihan { required property var modelData; judul: "Akun Google yang sama dengan " + modelData.name; ikon: "klip"; ket: "Kuncinya sudah ada, tinggal masuk dan pilih channelnya"; onClicked: root.pilihPunya("sama", modelData.id) } }
                Btn { flat2: true; text: "Belum punya channel kedua? Buat dulu di YouTube"; ikon: "tautan"; onClicked: Store.web("https://www.youtube.com/channel_switcher") }
            }
            Layar { nama: "fbTambah"
                Judul { text: root.ig ? "Tambah akun Instagram" : "Tambah Halaman Facebook" }
                Ket { text: root.ig ? "Akun Instagram barunya terhubung ke Halaman yang dikelola akun Facebook mana?" : "Halaman barunya dikelola akun Facebook mana?" }
                Pilihan { judul: "Akun Facebook yang sama"; ikon: "gambar"; utama: true; ket: "Tinggal masuk lagi dan centang yang baru"; onClicked: root.pilihPunya("sama") }
                Pilihan { judul: "Akun Facebook lain"; ikon: "tambah"; ket: "Akun itu perlu diundang dulu ke aplikasi Meta-mu. Kupandu"; onClicked: root.pilihPunya("lain") }
            }
            Layar { nama: "fbPeran"
                property bool dibuka: false
                Judul { text: "Undang akun Facebook itu" }
                Ket { text: "Aplikasi Meta-mu hanya menerima akun yang punya peran di dalamnya." }
                Denyut { text: "Buka daftar aplikasi"; ikon: "tautan"; tunjuk: !parent.dibuka; primary: !parent.dibuka; onClicked: { parent.dibuka = true; Store.web("https://developers.facebook.com/apps/") } }
                Kotak { Perintah { isi: [{t: "Masuk dengan akun Facebook yang lama, lalu klik aplikasimu"}, {t: "Di menu kiri pilih App roles, lalu", k: "Roles"}, {t: "Tambahkan akun Facebook yang baru sebagai", k: "Tester"}, {t: "Ganti ke akun yang baru, lalu terima undangannya"}] } }
                Btn { text: "Buka halaman undangan"; ikon: "tautan"; onClicked: Store.web("https://developers.facebook.com/requests/") }
                Denyut { text: "Undangannya sudah diterima"; tunjuk: parent.dibuka; primary: parent.dibuka; onClicked: root.maju() }
            }

            // ---------- YouTube ----------
            Layar { nama: "yt1"
                Judul { text: root.tambah ? "Buat kunci untuk akun yang baru" : "Ambil kunci dari Google" }
                Ket { text: root.tambah ? "Kunci yang lama hanya berlaku untuk akun Google yang lama. Akun yang sudah tersambung tidak akan terganggu." : "Google minta tiap orang punya kunci sendiri untuk mengunggah. Gratis dan cukup sekali. Pencet tombol ini, lalu ikuti urutannya di browser." }
                RowLayout { spacing: 12
                    Denyut { visible: !root.caraLama; text: "Buka halaman Google"; ikon: "tautan"; tunjuk: !root.berkas; primary: !root.berkas; onClicked: Store.web("https://console.cloud.google.com/auth/overview/personal") }
                    Btn { visible: !root.caraLama; text: "Salin alamatnya"; ikon: "salin"; tip: "Kalau browser tidak terbuka, tempel alamat ini di sana"; onClicked: Store.salinAlamat("https://console.cloud.google.com/auth/overview/personal") } }
                Kotak { visible: !root.caraLama
                    Perintah { isi: [
                        {t: root.tambah ? "Cek foto profil di kanan atas. Kalau masih akun lama, klik fotonya dan ganti ke akun Google yang baru" : "Masuk dengan akun Google yang punya channel YouTube-mu"},
                        {t: "Di Personal mode project, pilih", k: "Create a new project"},
                        {t: "Di Application type, pilih", k: "Desktop app"},
                        {t: "Centang kotak persetujuan Terms of Service"},
                        {t: "Pencet", k: "Continue"},
                        {t: "Setelah muncul OAuth client created, pencet", k: "Download JSON"}] } }
                Kotak { visible: root.caraLama
                    Repeater { model: [
                        {j: "1. Buat proyek", url: "https://console.cloud.google.com/projectcreate", l: [{t: "Nama bebas, lalu pencet", k: "Create"}]},
                        {j: "2. Isi data aplikasi", url: "https://console.cloud.google.com/auth/overview", l: [{t: "Pencet", k: "Get started"}, {t: "Isi App name dan pilih emailmu, lalu", k: "Next"}, {t: "Pilih", k: "External"}, {t: "Pencet Next, isi email, centang persetujuan, lalu", k: "Create"}]},
                        {j: "3. Terbitkan, supaya sambungannya tidak putus tiap 7 hari", url: "https://console.cloud.google.com/auth/audience", l: [{t: "Pencet, lalu setujui", k: "Publish app"}]},
                        {j: "4. Unduh kuncinya", url: "https://console.cloud.google.com/auth/clients", l: [{t: "Pencet", k: "Create client"}, {t: "Di Application type, pilih", k: "Desktop app"}, {t: "Pencet", k: "Create"}, {t: "Lalu unduh", k: "Download JSON"}]}]
                        delegate: ColumnLayout { required property var modelData; Layout.fillWidth: true; spacing: 4
                            RowLayout { Txt { text: modelData.j; bold: true; font.pixelSize: 15; Layout.fillWidth: true } Btn { text: "Buka"; ikon: "tautan"; onClicked: Store.web(modelData.url) } }
                            Perintah { isi: modelData.l } } } }
                Tunggu { visible: !root.berkas; text: "Menunggu berkasnya masuk ke folder Downloads…" }
                Kotak { visible: !!root.berkas
                    Beres { text: "Berkasnya ketemu!" }
                    Txt { text: root.berkas ? root.berkas.name : ""; dim: true; font.pixelSize: 13; Layout.fillWidth: true; elide: Text.ElideMiddle; wrapMode: Text.NoWrap }
                    Denyut { text: "Pakai berkas ini"; onClicked: root.pakai(root.berkas.path) } }
                Row { spacing: 8
                    Btn { text: "Pilih berkasnya sendiri"; ikon: "unggah"; onClicked: klien.open() }
                    Btn { flat2: true; text: root.caraLama ? "Kembali ke cara cepat" : "Halamannya tidak muncul? Pakai cara lain"; onClicked: root.caraLama = !root.caraLama } }
            }
            Layar { nama: "yt2"
                property bool dibuka: false
                Judul { text: "Nyalakan YouTube-nya" }
                Ket { text: root.tambah ? "Tinggal satu tombol di halaman Google. Pastikan yang terbuka masih akun Google yang baru." : "Tinggal satu tombol di halaman Google." }
                Txt { visible: !!Store.apps.in_file; Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Komputer ini tidak punya penyimpan sandi, jadi kuncinya disimpan di berkas biasa yang hanya bisa dibaca akunmu. Mau lebih aman? Pasang GNOME Keyring, nanti dipindahkan sendiri." }
                Denyut { text: "Buka halamannya"; ikon: "tautan"; tunjuk: !parent.dibuka; primary: !parent.dibuka; onClicked: { parent.dibuka = true; const p = Store.apps.google_project; Store.web("https://console.cloud.google.com/apis/library/youtube.googleapis.com" + (p ? "?project=" + encodeURIComponent(p) : "")) } }
                Kotak { Perintah { isi: [{t: "Pencet tombol biru", k: "Enable"}, {t: "Tunggu sampai halamannya berganti, lalu kembali ke sini"}] } }
                Txt { dim: true; font.pixelSize: 14; Layout.fillWidth: true; text: "Kalau tulisannya Manage, berarti sudah menyala. Langsung lanjut saja." }
                Denyut { text: "Sudah kupencet"; tunjuk: parent.dibuka; primary: parent.dibuka; onClicked: root.maju() }
            }
            Layar { nama: "yt3"
                readonly property bool menunggu: !!Store.linking && Store.linking.app === "youtube"
                Judul { text: root.ytJadi.length ? root.tambah ? "Channel barunya tersambung" : "YouTube sudah tersambung" : "Terakhir, masuk ke YouTube" }
                Ket { visible: !root.ytJadi.length; text: "Halaman Google terbuka di browser. Setelah selesai, layar ini berubah sendiri." }
                Denyut { visible: !root.ytJadi.length && !parent.menunggu; text: "Masuk dengan Google"; onClicked: root.sambung("youtube") }
                Kotak { visible: !root.ytJadi.length; Perintah { isi: [{t: root.punya === "sama" ? "Pilih akun Google yang lama, lalu pilih channel yang baru" : root.tambah ? "Pilih akun Google yang baru, yang tadi membuat kuncinya" : "Pilih akun Google yang sama dengan tadi"}, {t: "Centang semua izin yang diminta"}, {t: "Pencet", k: "Continue"}] } }
                Txt { visible: !root.ytJadi.length && root.caraLama; dim: true; font.pixelSize: 14; Layout.fillWidth: true; text: "Kalau muncul peringatan aplikasinya belum diverifikasi, itu aplikasi buatanmu sendiri. Pencet Advanced, lalu lanjutkan." }
                Txt { visible: root.kembar; Layout.fillWidth: true; font.pixelSize: 15; color: Theme.warn; text: "Yang kamu pilih channel yang sudah tersambung. Masuk sekali lagi, dan pilih channel yang baru." }
                Kotak { visible: root.tambah && !root.ytJadi.length
                    Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 14; text: "Muncul Access blocked atau client_user_mismatch? Artinya akun Google itu bukan pembuat kuncinya, jadi butuh kunci sendiri." }
                    Btn { text: "Buat kunci untuk akun itu"; ikon: "kunci"; onClicked: { if (Store.linking) Store.call("accounts.cancel"); root.punya = "lain"; root.seperti = ""; root.n = 1 } } }
                Tunggu { visible: parent.menunggu; text: "Menunggu kamu selesai di browser…" }
                Row { visible: parent.menunggu; spacing: 8; Btn { text: "Buka lagi halamannya"; ikon: "tautan"; onClicked: Store.web(Store.linking.url) } Btn { text: "Batal"; onClicked: Store.call("accounts.cancel") } }
                Kotak { visible: root.ytJadi.length > 0
                    Repeater { model: root.ytJadi; delegate: Beres { required property var modelData; text: modelData.name } }
                    PakaiAkun { visible: root.tambah; akun: root.ytJadi; onKeAutomation: { root.tutup(); Store.page = "Alur" } }
                    Txt { visible: !root.tambah; text: "Siapa yang boleh menonton klipnya?"; font.pixelSize: 15; Layout.topMargin: 6 }
                    Grup { visible: !root.tambah
                        Btn { text: "Hanya yang punya link"; on: Store.settings.youtube_privacy === "unlisted"; onClicked: Store.simpan({youtube_privacy: "unlisted"}) }
                        Btn { text: "Semua orang"; on: Store.settings.youtube_privacy === "public"; onClicked: Store.simpan({youtube_privacy: "public"}) }
                        Btn { text: "Cuma aku"; on: Store.settings.youtube_privacy === "private"; onClicked: Store.simpan({youtube_privacy: "private"}) } }
                    Txt { visible: !root.tambah; dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Untuk percobaan pertama, pilih Hanya yang punya link." } }
                Denyut { visible: root.ytJadi.length > 0; text: root.sendirian ? "Selesai" : "Lanjut"; onClicked: root.maju() }
            }

            // ---------- Facebook dan Instagram ----------
            Layar { nama: "fb1"
                property bool dibuka: false
                Judul { text: "Daftar jadi developer Meta" }
                Ket { text: "Gratis. Meta mewajibkan ini untuk aplikasi yang memposting ke Facebook atau Instagram, dan cukup sekali untuk keduanya. " + (root.ig ? "Kamu butuh akun Instagram profesional (kreator atau bisnis) yang terhubung ke Halaman Facebook." : "Kamu butuh Halaman Facebook; akun pribadi tidak bisa.") }
                Denyut { text: "Buka halaman pendaftaran"; ikon: "tautan"; tunjuk: !parent.dibuka; primary: !parent.dibuka; onClicked: { parent.dibuka = true; Store.web("https://developers.facebook.com/async/registration") } }
                Kotak { Perintah { isi: [{t: "Masuk dengan akun Facebook pengelola Halamanmu"}, {t: "Setujui ketentuannya, pencet", k: "Next"}, {t: "Isi nomor HP dan email, lalu masukkan kode yang dikirim"}, {t: "Pilih pekerjaan apa saja yang cocok"}] } }
                Denyut { text: "Sudah daftar"; tunjuk: parent.dibuka; primary: parent.dibuka; onClicked: root.maju() }
            }
            Layar { nama: "fb2"
                property bool dibuka: false
                Judul { text: "Buat aplikasinya" }
                Ket { text: "Ini cuma wadah supaya OpenKlip boleh memposting atas namamu." }
                Denyut { text: "Buka halaman pembuatan"; ikon: "tautan"; tunjuk: !parent.dibuka; primary: !parent.dibuka; onClicked: { parent.dibuka = true; Store.web("https://developers.facebook.com/apps/creation/") } }
                Kotak { Perintah { isi: [{t: "Isi nama bebas dan emailmu, lalu", k: "Next"}, {t: "Centang", k: "Manage everything on your Page"}, {t: root.ig ? "Centang juga pilihan yang menyebut Instagram, lalu" : "Kalau nanti mau Instagram juga, centang sekalian pilihan yang menyebut Instagram, lalu", k: "Next"}, {t: "Pilih", k: "I don't want to connect a business portfolio yet"}, {t: "Pencet Next sampai muncul", k: "Go to dashboard"}] } }
                Denyut { text: "Sudah jadi"; tunjuk: parent.dibuka; primary: parent.dibuka; onClicked: root.maju() }
            }
            Layar { nama: "fb3"
                property bool dibuka: false
                Judul { text: "Tambahkan izin posting" }
                Ket { text: "Izin inilah yang membolehkan OpenKlip mengirim video." }
                Denyut { text: "Buka daftar aplikasi"; ikon: "tautan"; tunjuk: !parent.dibuka; primary: !parent.dibuka; onClicked: { parent.dibuka = true; Store.web("https://developers.facebook.com/apps/") } }
                Kotak { Perintah { isi: [{t: "Klik aplikasimu, lalu di menu kiri pilih", k: "Use cases"}, {t: "Buka tiap use case. Di sebelah izin-izin di bawah ini, pencet", k: "Add"}] }
                    Txt { Layout.fillWidth: true; Layout.leftMargin: 12; font.pixelSize: 14; font.family: "monospace"; text: ["pages_show_list", "pages_read_engagement", "business_management"].concat(root.ig ? ["instagram_basic", "instagram_content_publish"] : ["pages_manage_posts"]).join("\n") } }
                Denyut { text: "Sudah kutambahkan"; tunjuk: parent.dibuka; primary: parent.dibuka; onClicked: root.maju() }
            }
            Layar { nama: "fb4"
                Judul { text: "Salin dua kode ini" }
                Ket { text: "Di dashboard aplikasimu, buka App settings lalu Basic. Di sana ada App ID dan App secret." }
                Btn { text: "Buka daftar aplikasi"; ikon: "tautan"; onClicked: Store.web("https://developers.facebook.com/apps/") }
                Kotak {
                    Isian { id: mid; label: "1. Tempel App ID"; placeholder: "Angka saja" }
                    Isian { id: mse; label: "2. Tempel App secret"; rahasia: true; bantu: "Disimpan di komputermu saja" } }
                Denyut { text: "Simpan"; enabled: !!mid.text.trim() && !!mse.text.trim(); onClicked: if (Store.call("accounts.meta_app", {app_id: mid.text, secret: mse.text}) !== undefined) { mid.text = ""; mse.text = ""; root.galat = ""; root.maju() } }
                Btn { visible: Store.apps.meta; text: "Pakai kode yang sudah tersimpan"; onClicked: root.maju() }
            }
            Layar { nama: "fb5"
                readonly property bool menunggu: !!Store.linking && Store.linking.app === root.tujuan
                Judul { text: root.fbJadi.length ? (root.ig ? "Instagram sudah tersambung" : "Facebook sudah tersambung") : root.ig ? "Terakhir, sambungkan Instagram" : "Terakhir, masuk ke Facebook" }
                Ket { visible: root.ig && !root.fbJadi.length; text: "Yang terbuka memang halaman Facebook. Meta hanya membolehkan aplikasi mengunggah video dari komputer ke Instagram lewat situ." }
                Denyut { visible: !root.fbJadi.length && !parent.menunggu; text: "Masuk dengan Facebook"; onClicked: root.sambung(root.tujuan) }
                Kotak { visible: !root.fbJadi.length; Perintah { isi: [{t: root.punya === "lain" ? "Masuk dengan akun Facebook yang baru" : "Masuk dengan akun Facebook yang sama"}, {t: "Kalau ditanya mau lanjut dengan pengaturan lama, pilih", k: "Edit settings", s: root.punya === "sama"}, {t: root.ig ? "Centang akun Instagram yang mau dipakai, dan Halaman yang terhubung dengannya" : "Centang Halaman yang mau dipakai"}, {t: "Setujui semua izinnya sampai selesai"}].filter(x => x.s !== false) } }
                Txt { visible: root.kembar; Layout.fillWidth: true; font.pixelSize: 15; color: Theme.warn; text: "Belum ada akun baru yang dicentang. Masuk sekali lagi, dan centang yang baru juga." }
                Tunggu { visible: parent.menunggu; text: "Menunggu kamu selesai di browser…" }
                Row { visible: parent.menunggu; spacing: 8; Btn { text: "Buka lagi halamannya"; ikon: "tautan"; onClicked: Store.web(Store.linking.url) } Btn { text: "Batal"; onClicked: Store.call("accounts.cancel") } }
                Kotak { visible: root.fbJadi.length > 0
                    Repeater { model: root.fbJadi; delegate: Beres { required property var modelData; text: modelData.name + " (" + Theme.nama(modelData.platform) + ")" } }
                    PakaiAkun { visible: root.tambah; akun: root.fbJadi; onKeAutomation: { root.tutup(); Store.page = "Alur" } }
                    Txt { visible: !root.tambah; Layout.fillWidth: true; font.pixelSize: 14; color: Theme.warn; text: "Satu lagi supaya orang lain bisa melihat postingannya: di dashboard Meta, ubah aplikasimu dari Development ke Live. Selama masih Development, cuma kamu yang bisa melihatnya." } }
                Denyut { visible: root.fbJadi.length > 0; text: root.sendirian ? "Selesai" : "Lanjut"; onClicked: root.maju() }
            }

            // ---------- selesai ----------
            Layar { nama: "selesai"
                readonly property bool bisa: root.alatSiap && root.aktif.some(c => c.media_policy === "yt_dlp_allowed")
                Judul { text: parent.bisa ? "Siap! Buat klip pertamamu" : root.alatSiap ? "Siap dipakai" : "Tinggal satu lagi" }
                Kotak {
                    Beres { visible: root.alatSiap; text: "Alat lengkap" }
                    Txt { visible: !root.alatSiap; color: Theme.warn; font.pixelSize: 15; Layout.fillWidth: true; text: "Alat wajib belum lengkap" }
                    Beres { text: root.aktif.length + " channel dipakai" }
                    Beres { visible: !!Store.settings.ai_planner && Store.ai.found.length > 0; text: Store.ai.found.length ? "Diedit oleh " + Store.ai.found[0].name : "" }
                    Beres { visible: root.kanalYt.length + root.halamanFb.length > 0; text: "Tersambung ke " + root.kanalYt.concat(root.halamanFb).map(a => a.name).join(", ") } }
                Ket { text: parent.bisa ? "OpenKlip mencari momen seru, mengeditnya, lalu menyimpan klipnya. Biasanya beberapa menit. " + (parent.langsung ? "Begitu selesai, klipnya langsung diposting ke akun di atas." : "Tidak ada yang diposting sebelum kamu menyuruhnya.") : !root.alatSiap ? "Tanpa alat itu, OpenKlip belum bisa membuat atau mengekspor video." : "Buka Editor untuk mengedit videomu sendiri, atau nyalakan izin channel supaya klip dibuat otomatis." }
                readonly property bool tersambung: root.kanalYt.length + root.halamanFb.length > 0
                readonly property bool langsung: tersambung && !!Store.settings.publishing_enabled
                Saklar { visible: parent.bisa && parent.tersambung; text: "Lewati revisi, langsung posting"; checked: !!Store.settings.publishing_enabled; Layout.fillWidth: true; onDiubah: on => { if (!Store.simpan({publishing_enabled: on})) checked = !on } }
                Saklar { id: auto; visible: parent.bisa; text: "Setelah itu, cari klip baru tiap 15 menit selama OpenKlip terbuka"; checked: !!Store.settings.schedule_enabled; Layout.fillWidth: true; onDiubah: on => { if (!Store.simpan({schedule_enabled: on})) checked = !on } }
                Denyut { text: parent.bisa ? "Buat klip pertama" : root.alatSiap ? "Buka Editor" : "Pasang alatnya"; onClicked: { if (!root.alatSiap) { root.n = 1; return } const b = parent.bisa; root.tutup(); if (b) { Store.page = "Alur"; Store.call("run.now") } else Store.page = "Editor" } }
                Btn { visible: parent.bisa || !root.alatSiap; flat2: true; text: "Nanti saja, buka aplikasinya"; onClicked: { root.tutup(); Store.page = "Ringkasan" } }
            }
            Rectangle {
                visible: !!root.galat; Layout.fillWidth: true; implicitHeight: gl.implicitHeight + 24; radius: Theme.r; color: Theme.badSoft; border.color: Theme.bad
                Txt { id: gl; x: 14; y: 12; width: parent.width - 28; text: root.galat; font.pixelSize: 14; Accessible.role: Accessible.AlertMessage }
            }
        }
    }
    Rectangle {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 68; color: Theme.panel
        Rectangle { width: parent.width; height: 1; color: Theme.line }
        RowLayout {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(parent.width - 60, 680); x: (parent.width - width) / 2
            Btn { text: "Kembali"; ikon: "kiri"; visible: root.n > 0; onClicked: root.mundur() }
            Item { Layout.fillWidth: true }
            Btn { flat2: true; visible: root.kini !== "selesai"; text: root.sendirian ? "Tutup panduan" : root.tujuan && root.n > 4 ? "Lewati, sambungkan nanti" : "Lewati panduan"; onClicked: { if (!root.sendirian && root.tujuan && root.n > 4) { root.tujuan = ""; root.n = 6 } else root.tutup() } }
        }
    }
}
