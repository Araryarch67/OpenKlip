import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import openklip

// Unggah video sendiri: pilih videonya, beri judul, pilih akun, pencet Unggah.
Laman {
    id: root
    judul: "Unggah video"
    lebar: 860
    // {path, size, duration, title, regular, tidy, problems, thumb}; `galat` bila tidak bisa dibaca.
    property var daftar: []
    property var akun: ({})
    property int cek: 0
    property bool sibuk: false
    property string waktu: "now"
    property bool rinci: false
    readonly property var pilih: Store.akunMedsos.filter(a => akun[a.id] && a.is_active && !a.messaging_only)
    readonly property bool youtube: pilih.some(a => a.platform === "youtube")
    readonly property bool lengkap: daftar.length > 0 && daftar.every(v => v.title.trim() !== "")
    // Alasan pertama kenapa salah satu video tidak cocok dengan akun yang dipilih.
    readonly property string bentrok: { for (const v of daftar) for (const a of pilih) if (!(v.shorts && a.platform === "instagram")) if (v.problems[a.platform]) return v.problems[a.platform] + ". Lepas akun itu atau pendekkan videonya."; return "" }
    readonly property var terakhir: Store.posts.filter(p => p.publications.length).slice(0, 4)
    // Akun yang tersambung langsung menyala, supaya tinggal pencet.
    function akunAwal() { const x = {}; for (const a of Store.akunMedsos) if (a.is_active && !a.messaging_only) x[a.id] = akun[a.id] !== false; akun = x }
    Connections { target: Store; function onAkunMedsosChanged() { if (JSON.stringify(Object.keys(root.akun).sort()) !== JSON.stringify(Store.akunMedsos.filter(a => a.is_active && !a.messaging_only).map(a => a.id).sort())) root.akunAwal() }
        function onDraftChanged() { root.muat() } }
    Component.onCompleted: { akunAwal(); muat() }
    function muat() { const d = Store.draft; if (!d || !d.unggah) return; Store.draft = null; d.unggah.forEach(p => tambah(p)) }
    function tambah(p) {
        if (!p || daftar.some(v => v.path === p)) return
        cek++
        Store.ask("upload.check", {path: p}, r => { cek--; daftar = daftar.concat([Object.assign({thumb: "", shorts: r.parts > 0}, r)]) }, e => { cek--; Store.gagal(e) })
    }
    function ubah(i, p) { const l = daftar.slice(); l[i] = Object.assign({}, l[i], p); daftar = l }
    function kirim() {
        sibuk = true
        const jadi = daftar.find(v => v.shorts && v.parts > 0)
        if (jadi) {
            // Diganti dulu dengan bagian Shorts-nya, lalu diunggah seperti video lain.
            Store.toast = {kind: "ok", text: "Membuat Shorts dari \"" + jadi.title + "\". Ini bisa beberapa menit."}
            Store.ask("upload.shorts", {path: jadi.path}, l => {
                const baru = l.map((p, i) => Object.assign({}, jadi, {path: p, parts: 0, shorts: false, regular: false, thumb: "", title: l.length > 1 ? jadi.title.slice(0, 90) + " (" + (i + 1) + "/" + l.length + ")" : jadi.title}))
                const i = daftar.indexOf(jadi); daftar = i < 0 ? daftar : daftar.slice(0, i).concat(baru, daftar.slice(i + 1)); kirim()
            }, e => { sibuk = false; Store.gagal(e) })
            return
        }
        const antre = daftar.slice(), awal = waktu === "schedule" ? pw.nilai.getTime() : Date.now(), jeda = antre.length > 1 ? sela.value * 60000 : 0
        let n = 0
        const lanjut = () => {
            const v = antre[n]
            if (!v) { sibuk = false; Store.toast = {kind: "ok", text: waktu === "schedule" || jeda ? n + " video dijadwalkan" : n > 1 ? n + " video mulai diunggah" : "Mulai mengunggah"}; return }
            const nanti = waktu === "schedule" || (jeda && n > 0)
            Store.ask("posts.create", {text: isi.text, title: v.title, files: [v.path], accounts: pilih.map(a => ({id: a.id, platform: a.platform})), mode: nanti ? "schedule" : "now",
                at: nanti ? new Date(awal + n * jeda).toISOString() : "", privacy: priv.value, kids: anak.checked, thumbnail: v.thumb, key: Store.kunci()},
                // Yang sudah masuk antrean dilepas satu per satu, jadi yang gagal bisa dicoba lagi tanpa dobel.
                () => { n++; daftar = daftar.filter(x => x.path !== v.path); lanjut() }, e => { sibuk = false; Store.gagal(e) })
        }
        lanjut()
    }
    PilihBerkas { id: fd; jenis: "video"; fileMode: FileDialog.OpenFiles; onDipilih: p => root.tambah(p) }
    property bool sibukThumb: false
    function buatThumb(i) {
        const p = daftar[i].path; sibukThumb = true
        Store.ask("thumbnail.make", {path: p, text: daftar[i].title || "", count: 1, wide: !!daftar[i].regular}, r => { sibukThumb = false; if (r.note) Store.gagal(r.note); const j = daftar.findIndex(v => v.path === p); if (j >= 0) ubah(j, {thumb: r.images[0].path}) }, e => { sibukThumb = false; Store.gagal(e) })
    }
    PilihBerkas { id: ft; property int ke: -1; jenis: "foto"; onDipilih: p => root.ubah(ke, {thumb: p}) }

    Langkah {
        no: 1; judul: "Pilih videonya"; sudah: root.daftar.length > 0; giliran: !sudah
        Rectangle {
            id: kotak
            Layout.fillWidth: true; implicitHeight: root.daftar.length ? 84 : 170; radius: 16
            color: jatuh.containsDrag ? Theme.accentSoft : Theme.bg; border { width: 2; color: jatuh.containsDrag || ha.hovered ? Theme.accent : Theme.faint }
            activeFocusOnTab: true; Accessible.role: Accessible.Button; Accessible.name: "Pilih video"
            Keys.onReturnPressed: fd.open(); Keys.onSpacePressed: fd.open()
            HoverHandler { id: ha; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: fd.open() }
            DropArea { id: jatuh; anchors.fill: parent; keys: ["text/uri-list"]; onDropped: d => { for (const u of d.urls) root.tambah(Store.call("file.path", {path: u.toString()})) } }
            ColumnLayout {
                anchors.centerIn: parent; spacing: 8
                Ikon { visible: !root.daftar.length; name: "unggah"; size: 42; color: Theme.accent; Layout.alignment: Qt.AlignHCenter }
                Txt { text: root.cek ? "Memeriksa video…" : root.daftar.length ? "Tambah video lain" : "Pencet di sini untuk memilih video"; bold: true; font.pixelSize: 17; Layout.alignment: Qt.AlignHCenter }
                Txt { text: "Atau tarik videonya ke kotak ini"; dim: true; font.pixelSize: 14; Layout.alignment: Qt.AlignHCenter }
            }
        }
    }
    Langkah {
        no: 2; judul: root.daftar.length > 1 ? "Beri judul tiap video" : "Beri judul"; sudah: root.lengkap; giliran: root.daftar.length > 0 && !sudah
        Txt { visible: !root.daftar.length; dim: true; font.pixelSize: 14; text: "Judulnya diisi otomatis dari nama video. Tinggal kamu rapikan." }
        Repeater {
            model: root.daftar.length
            delegate: ColumnLayout {
                id: vd
                required property int index
                readonly property var v: root.daftar[index] || ({title: "", path: "", duration: 0, size: 0, problems: {}, thumb: ""})
                Layout.fillWidth: true; spacing: 6
                Connections { target: root; function onDaftarChanged() { if (jd.text !== vd.v.title) jd.text = vd.v.title } }
                RowLayout { Layout.fillWidth: true; spacing: 8
                    Isian { id: jd; text: vd.v.title; placeholder: "Judul video"; onUbah: t => { if (t !== vd.v.title) root.ubah(vd.index, {title: t}) } }
                    Btn { ikon: "hapus"; tip: "Lepas video ini"; flat2: true; onClicked: root.daftar = root.daftar.filter((x, i) => i !== vd.index) } }
                Flow { Layout.fillWidth: true; spacing: 10
                    Txt { dim: true; font.pixelSize: 13; text: Theme.jam(vd.v.duration) + ", " + Math.max(1, Math.round(vd.v.size / 1e6)) + " MB" }
                    Pill { text: vd.v.regular && !vd.v.shorts ? "Masuk ke Video YouTube" : vd.v.shorts && vd.v.parts > 1 ? "Jadi " + vd.v.parts + " Shorts" : "Masuk ke Shorts dan Reels"; kind: "accent" }
                    Txt { visible: !!vd.v.tidy && root.pilih.some(a => a.platform !== "youtube"); dim: true; font.pixelSize: 13; text: "Formatnya dirapikan otomatis untuk Facebook dan Instagram" }
                    Btn { visible: root.youtube && !vd.v.shorts; text: vd.v.thumb ? "Ganti thumbnail" : "Pasang thumbnail"; ikon: "gambar"; onClicked: { ft.ke = vd.index; ft.open() } }
                    Btn { visible: root.youtube && !vd.v.shorts; enabled: !root.sibukThumb; text: root.sibukThumb ? "Membuat thumbnail…" : "Buatkan thumbnail"; ikon: "kilau"; onClicked: root.buatThumb(vd.index) } }
                Saklar { visible: !!vd.v.parts; Layout.fillWidth: true; checked: !!vd.v.shorts; onDiubah: on => root.ubah(vd.index, {shorts: on})
                    text: vd.v.parts > 1 ? "Jadikan " + vd.v.parts + " Shorts bersambung. YouTube membatasi Shorts 3 menit, jadi videonya dipecah di jeda bicara" : "Jadikan Shorts. Videonya dibuat tegak dengan latar buram" }
                Image { visible: !!vd.v.thumb && !vd.v.shorts; source: vd.v.thumb ? Theme.url(vd.v.thumb) : ""; asynchronous: true; sourceSize.width: 320; fillMode: Image.PreserveAspectFit; Layout.preferredWidth: vd.v.regular ? 160 : 90; Layout.preferredHeight: vd.v.regular ? 90 : 160 }
            }
        }
        Isian { id: isi; visible: root.daftar.length > 0; label: "Keterangan dan hashtag (boleh kosong)"; multi: true; tinggi: 80; placeholder: "Contoh: Momen paling lucu minggu ini #gaming" }
    }
    Langkah {
        no: 3; judul: "Pilih akunnya"; sudah: root.pilih.length > 0 && !root.bentrok; giliran: root.lengkap && !sudah
        Txt { visible: !Store.akunMedsos.length; text: "Belum ada akun yang tersambung."; dim: true; font.pixelSize: 14 }
        Btn { visible: !Store.akunMedsos.length; primary: true; text: "Sambungkan akun"; ikon: "tautan"; onClicked: { if (Store.sendiri) Store.panduan = "youtube"; else Store.buka("Pengaturan", "Posting") } }
        Flow { Layout.fillWidth: true; spacing: 10
            Repeater {
                model: Store.akunMedsos.filter(a => !a.messaging_only)
                delegate: Btn { required property var modelData; enabled: modelData.is_active; on: !!root.akun[modelData.id]; ikon: on ? "cek" : "tambah"
                    text: Theme.nama(modelData.platform) + "  " + modelData.account_username + (modelData.is_active ? "" : " (sambungkan ulang)")
                    onClicked: { const x = Object.assign({}, root.akun); x[modelData.id] = !on; root.akun = x } }
            } }
        Txt { visible: !!root.bentrok; text: root.bentrok; color: Theme.warn; font.pixelSize: 14; Layout.fillWidth: true }
        RowLayout { visible: root.youtube; spacing: 10; Layout.fillWidth: true
            Txt { text: "Siapa yang bisa menonton di YouTube?"; font.pixelSize: 14 }
            Pilih { id: priv; Layout.preferredWidth: 220; value: Store.settings.youtube_privacy; opsi: [{id: "public", name: "Semua orang"}, {id: "unlisted", name: "Hanya yang punya link"}, {id: "private", name: "Hanya aku"}]; onDipilih: i => value = i } }
        Saklar { id: anak; visible: root.youtube; text: "Video ini dibuat khusus untuk anak-anak"; onDiubah: on => checked = on }
    }
    Langkah {
        no: 4; judul: "Unggah"; giliran: root.lengkap && root.pilih.length > 0 && !root.bentrok
        Grup {
            Btn { text: "Sekarang"; on: root.waktu === "now"; onClicked: root.waktu = "now" }
            Btn { text: "Nanti, pilih waktunya"; on: root.waktu === "schedule"; onClicked: root.waktu = "schedule" } }
        PilihWaktu { id: pw; visible: root.waktu === "schedule" }
        RowLayout { visible: root.daftar.length > 1; spacing: 10; Layout.fillWidth: true
            Txt { text: "Jarak antar video"; font.pixelSize: 14 }
            Pilih { id: sela; value: 0; opsi: [{id: 0, name: "Langsung semua"}, {id: 60, name: "1 jam"}, {id: 180, name: "3 jam"}, {id: 1440, name: "1 hari"}]; onDipilih: i => value = i } }
        Utama { Layout.fillWidth: true; ikon: "unggah"; text: root.sibuk ? "Menyiapkan…" : root.waktu === "schedule" ? "Jadwalkan" : root.daftar.length > 1 ? "Unggah " + root.daftar.length + " video" : "Unggah"
            kurang: root.sibuk ? "Tunggu sebentar" : root.cek ? "Videonya masih diperiksa" : !root.daftar.length ? "Pilih videonya dulu di nomor 1" : !root.lengkap ? "Isi judulnya dulu di nomor 2" : !root.pilih.length ? "Pilih akunnya dulu di nomor 3" : root.bentrok ? "Ada akun yang tidak cocok di nomor 3" : ""
            onClicked: root.kirim() }
        Txt { text: "Biarkan OpenKlip menyala sampai selesai. Kalau internet putus, unggahannya dilanjutkan sendiri."; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
    }
    Kartu {
        visible: root.terakhir.length > 0
        judul: "Unggahan terakhir"
        aksi: Btn { text: "Lihat semua"; flat2: true; onClicked: Store.page = "Publikasi" }
        Repeater { model: root.terakhir
            delegate: ColumnLayout { required property var modelData; Layout.fillWidth: true; spacing: 6
                Txt { text: modelData.title || "Tanpa judul"; bold: true; font.pixelSize: 15; Layout.fillWidth: true; elide: Text.ElideRight; wrapMode: Text.NoWrap }
                Repeater { model: modelData.publications; delegate: BarisTerbit {} } } }
    }
}
