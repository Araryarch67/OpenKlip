import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Dialogs
import openklip

Laman {
    id: root
    judul: "Tulis post"
    info: "Satu tulisan untuk banyak akun, terbit sekarang atau dijadwalkan"
    lebar: 1000
    property var akun: ({})
    property var files: []
    property var media: [] // dari pustaka: {id, video, name}
    property string waktu: "now"
    property bool sibuk: false
    property string kunci: Store.kunci()
    readonly property bool video: files.some(f => /\.(mp4|mov|mkv|webm|avi|m4v)$/i.test(f)) || media.some(m => m.video)
    readonly property var pilih: Store.akunMedsos.filter(a => akun[a.id] && a.is_active && !a.messaging_only)
    readonly property bool youtube: pilih.some(a => a.platform === "youtube")
    readonly property var batas: ({x: 280, bluesky: 300, threads: 500, mastodon: 500, instagram: 2200, tiktok: 2200, youtube: 5000, linkedin: 3000, facebook: 63206, pinterest: 500})
    function muat() {
        const d = Store.draft; if (!d) return
        if (d.text !== undefined) isi.text = d.text
        judul.text = d.title || ""
        if (d.files) files = d.files
        if (d.media) media = media.concat(d.media)
        if (d.at) { waktu = "schedule"; pw.atur(new Date(d.at)) }
        Store.draft = null
    }
    Connections { target: Store; function onDraftChanged() { root.muat() } }
    Component.onCompleted: muat()
    function kirim(mode) {
        sibuk = true
        Store.ask("posts.create", {text: isi.text, title: judul.text, files: files, media: media, accounts: pilih.map(a => ({id: a.id, platform: a.platform})), mode: mode, kind: jenis.value,
            at: mode === "schedule" ? pw.nilai.toISOString() : "", privacy: priv.value, key: kunci}, () => {
            sibuk = false; kunci = Store.kunci(); isi.text = ""; judul.text = ""; files = []; media = []
            Store.toast = {kind: "ok", text: mode === "draft" ? "Draf disimpan" : mode === "now" ? "Post sedang diterbitkan" : "Post dijadwalkan " + Theme.waktu(pw.nilai.toISOString())}
        }, e => { sibuk = false; Store.gagal(e) })
    }
    Terkunci {}
    RowLayout {
        visible: Store.medsosSiap
        spacing: 16
        Layout.fillWidth: true
        ColumnLayout {
            Layout.fillWidth: true; Layout.alignment: Qt.AlignTop
            spacing: 16
            Kartu {
                judul: "1. Tulis isinya"
                Isian { id: judul; label: "Judul (dipakai YouTube)"; visible: root.video || root.youtube }
                Isian { id: isi;  multi: true; tinggi: 210; placeholder: "Tulis di sini" }
                Flow {
                    Layout.fillWidth: true
                    spacing: 8
                    Repeater {
                        model: root.pilih.filter((a, i, l) => l.findIndex(b => b.platform === a.platform) === i && root.batas[a.platform])
                        delegate: Txt {
                            required property var modelData
                            readonly property int sisa: root.batas[modelData.platform] - isi.text.length
                            text: Theme.nama(modelData.platform) + " " + (sisa >= 0 ? "sisa " + sisa : "lebih " + -sisa)
                            color: sisa < 0 ? Theme.bad : Theme.dim; font.pixelSize: 12
                        }
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 10
                    Repeater {
                        model: root.media
                        delegate: Btn { required property var modelData; text: modelData.name; ikon: "tutup"; tip: "Lepas dari post"; onClicked: root.media = root.media.filter(m => m.id !== modelData.id) }
                    }
                    Repeater {
                        model: root.files
                        delegate: Rectangle {
                            required property string modelData
                            required property int index
                            width: 110; height: 110; radius: 8; color: Theme.bg; clip: true; border.color: Theme.line
                            readonly property bool v: /\.(mp4|mov|mkv|webm|avi|m4v)$/i.test(modelData)
                            Image { anchors.fill: parent; source: parent.v ? "" : Theme.url(modelData); fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize.width: 220 }
                            Ikon { visible: parent.v; anchors.centerIn: parent; name: "klip"; size: 30; color: Theme.dim }
                            Btn { ikon: "tutup"; tip: "Lepas"; anchors { right: parent.right; top: parent.top; margins: 4 } onClicked: root.files = root.files.filter((x, i) => i !== index) }
                        }
                    }
                    Btn { text: "Tambah foto atau video"; ikon: "unggah"; onClicked: fd.open() }
                }
                Txt { visible: Store.sendiri && !root.video && root.pilih.some(a => a.platform !== "facebook"); text: "YouTube dan Instagram butuh video. Foto dan teks saja bisa ke Facebook."; color: Theme.warn; font.pixelSize: 13; Layout.fillWidth: true }
                PilihBerkas { id: fd; jenis: "media"; fileMode: FileDialog.OpenFiles; onDipilih: p => root.files = root.files.concat([p]) }
            }
        }
        ColumnLayout {
            Layout.preferredWidth: 330; Layout.maximumWidth: 330; Layout.alignment: Qt.AlignTop
            spacing: 16
            Kartu {
                judul: "2. Pilih akunnya"
                jarak: 8
                Txt { visible: !Store.akunMedsos.length; dim: true; text: "Belum ada akun yang tersambung."; Layout.fillWidth: true }
                Btn { visible: !Store.akunMedsos.length; text: "Sambungkan akun"; primary: true; onClicked: { if (Store.sendiri) Store.panduan = "youtube"; else Store.buka("Pengaturan", "Posting") } }
                Repeater {
                    model: Store.akunMedsos.filter(a => !a.messaging_only)
                    delegate: Saklar {
                        required property var modelData
                        Layout.fillWidth: true
                        enabled: modelData.is_active
                        checked: !!root.akun[modelData.id]
                        text: Theme.nama(modelData.platform) + "  " + modelData.account_username + (modelData.is_active ? "" : " (perlu disambung ulang)")
                        onDiubah: on => { const x = Object.assign({}, root.akun); x[modelData.id] = on; root.akun = x }
                    }
                }
            }
            Kartu {
                judul: "Bentuk dan privasi"
                visible: (root.files.length + root.media.length) > 0
                Txt { text: "Bentuk"; dim: true; font.pixelSize: 13 }
                Pilih { id: jenis; Layout.fillWidth: true; value: ""; opsi: root.video ? [{id: "", name: "Video pendek (Shorts, Reels)"}, {id: "video", name: "Video panjang"}].concat(Store.sendiri ? [] : [{id: "story", name: "Story"}]) : [{id: "", name: "Post biasa"}].concat(Store.sendiri ? [] : [{id: "story", name: "Story"}]); onDipilih: i => value = i }
                Txt { visible: root.youtube; text: "Privasi YouTube"; dim: true; font.pixelSize: 13 }
                Pilih { id: priv; visible: root.youtube; Layout.fillWidth: true; value: Store.settings.youtube_privacy; opsi: [{id: "public", name: "Publik"}, {id: "unlisted", name: "Tidak publik"}, {id: "private", name: "Pribadi"}]; onDipilih: i => value = i }
            }
            Kartu {
                judul: "3. Kapan?"
                Row {
                    spacing: 6
                    Btn { text: "Sekarang"; on: root.waktu === "now"; onClicked: root.waktu = "now" }
                    Btn { text: "Jadwalkan"; on: root.waktu === "schedule"; onClicked: root.waktu = "schedule" }
                }
                PilihWaktu { id: pw; visible: root.waktu === "schedule" }
                Btn { visible: root.waktu === "schedule"; text: "Pakai slot kosong berikutnya"; onClicked: Store.ask("slots.next", {}, r => { if (r.slot_time) pw.atur(new Date(r.slot_time)); else Store.gagal("Belum ada jadwal rutin. Buat dulu di Kalender.") }) }
                Utama { Layout.fillWidth: true; ikon: "kirim"; text: root.sibuk ? "Mengirim…" : root.waktu === "now" ? "Terbitkan" : "Jadwalkan post"
                    kurang: root.sibuk ? "Tunggu sebentar" : !(isi.text.trim() || root.files.length + root.media.length) ? "Isi nomor 1 dulu" : !root.pilih.length ? "Pilih akun di nomor 2 dulu" : ""
                    onClicked: root.kirim(root.waktu) }
                Btn { text: "Simpan sebagai draf"; Layout.fillWidth: true; enabled: !root.sibuk && (Store.sendiri || !root.youtube) && (isi.text.trim() || (root.files.length + root.media.length)); onClicked: root.kirim("draft") }
            }
        }
    }
}
