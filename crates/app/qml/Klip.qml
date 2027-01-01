import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Klip"
    property var pilihan: null
    property bool manual: false
    property bool panjang: false
    property bool rinci: false
    function terima() { const d = Store.draft; if (!visible || !d) return; if (d.panjang) panjang = true; else if (d.klip) pilihan = d.klip; else return; Store.draft = null }
    onVisibleChanged: { terima(); ukur() }
    Component.onCompleted: { terima(); ukur() }
    property var dipilih: []
    property var ruang: ({total: 0, sizes: {}, excess: 0})
    property bool hapus: false
    // Memilih beberapa klip untuk dihapus sekaligus.
    property bool banyak: false
    property bool yakinBanyak: false
    property var tanda: []
    readonly property var bisaHapus: Store.clips.filter(c => c.publications.every(p => ["published", "failed"].includes(p.status))).map(c => c.id)
    readonly property var ditandai: tanda.filter(i => bisaHapus.includes(i))
    onDitandaiChanged: yakinBanyak = false
    function tandai(id) { if (bisaHapus.includes(id)) tanda = tanda.includes(id) ? tanda.filter(x => x !== id) : tanda.concat([id]) }
    function selesaiPilih() { banyak = false; yakinBanyak = false; tanda = [] }
    function ukur() { if (visible) Store.ask("clip.storage", {}, r => ruang = r) }
    readonly property var isiKlip: [Store.clips.map(c => c.id + c.status).join(), Store.settings.keep_clips].join("|")
    onIsiKlipChanged: ukur()
    function ukuran(n) { return n >= 1e9 ? (n / 1e9).toFixed(1).replace(".", ",") + " GB" : Math.ceil((n || 0) / 1e6) + " MB" }
    readonly property var bahan: Store.clips.filter(c => c.output_path && c.kind !== "long" && c.status !== "failed")
    readonly property bool landscape: !!k && k.kind === "long"
    function pilih(id) { dipilih = dipilih.includes(id) ? dipilih.filter(x => x !== id) : dipilih.concat([id]) }
    readonly property var k: Store.clips.find(c => c.id === pilihan) || Store.clips[0] || null
    // Berubah hanya saat klipnya berganti, bukan tiap kali datanya disegarkan.
    readonly property int idK: k ? k.id : 0
    readonly property bool terkunci: !!k && k.publications.length > 0
    aksi: [ Btn { text: root.panjang ? "Tutup formulir" : "Video panjang"; ikon: root.panjang ? "tutup" : "klip"; onClicked: { root.panjang = !root.panjang; root.manual = false } }, Btn { text: root.manual ? "Tutup formulir" : "Dari video di komputer"; ikon: root.manual ? "tutup" : "tambah"; onClicked: { root.manual = !root.manual; root.panjang = false } } ]

    Kartu {
        visible: root.manual
        judul: "Klip dari video di komputer"
        info: "Hasilnya hanya disimpan di komputer, tidak pernah diposting otomatis."
        Isian { id: mVideo; label: "Berkas live"; placeholder: "Pilih video"; pilihan: Btn { text: "Pilih"; onClicked: { fd.jenis = "video"; fd.target = mVideo; fd.open() } } }
        RowLayout {
            spacing: 16
            Isian { id: mAt; label: "Momennya di menit"; placeholder: "1:23:45"; Layout.preferredWidth: 160; Layout.fillWidth: false }
            Isian { id: mHook; label: "Hook (boleh kosong)"; placeholder: "Dia tidak sadar musuhnya di belakang" }
        }
        Isian { id: mJudul; label: "Judul (boleh kosong)" }
        Isian { id: mTrans; label: "Transkrip (boleh kosong)"; placeholder: "SRT atau VTT"; pilihan: Btn { text: "Pilih"; onClicked: { fd.jenis = "teks"; fd.target = mTrans; fd.open() } } }
        RowLayout { visible: Store.briefs.length > 0; spacing: 12
            Txt { text: "Ikuti brief"; dim: true; font.pixelSize: 13 }
            Pilih { id: mBrief; value: 0; opsi: [{id: 0, name: "Tanpa brief"}].concat(Store.briefs.map(b => ({id: b.id, name: b.name}))); onDipilih: i => value = i } }
        Btn { text: "Buat klip"; primary: true; enabled: !Store.job && mVideo.text && mAt.text
            onClicked: if (Store.call("clip.manual", {path: mVideo.text, at: mAt.text, hook: mHook.text, title: mJudul.text, transcript: mTrans.text, brief: Store.briefs.some(b => b.id === mBrief.value) ? mBrief.value : 0}) !== undefined) root.manual = false }
        PilihBerkas { id: fd; property var target; onDipilih: p => target.text = p }
    }
    Kartu {
        visible: root.panjang
        judul: "Video panjang"
        info: "Beberapa klip jadi satu video landscape untuk YouTube, lengkap dengan cuplikan pembuka, kartu judul, transisi, dan penutup."
        Txt { visible: root.bahan.length < 2; text: "Butuh minimal dua klip yang sudah jadi."; dim: true; Layout.fillWidth: true }
        Repeater {
            model: root.bahan
            delegate: Saklar { required property var modelData; Layout.fillWidth: true; text: modelData.title || "Tanpa judul"; checked: root.dipilih.includes(modelData.id); onDiubah: root.pilih(modelData.id) }
        }
        Txt {
            readonly property int perlu: Math.ceil(Store.settings.long_minutes / 3)
            visible: root.dipilih.length > 0
            text: root.dipilih.length >= perlu ? "Targetnya " + Store.settings.long_minutes + " menit lebih. Tiap momen diambil lebih panjang dari live aslinya."
                : "Untuk " + Store.settings.long_minutes + " menit, pilih sekitar " + perlu + " klip. Dengan " + root.dipilih.length + " klip hasilnya paling lama sekitar " + root.dipilih.length * 3 + " menit."
            dim: true; wrapMode: Text.WordWrap; Layout.fillWidth: true
        }
        Isian { id: pJudul; label: "Judul (boleh kosong)"; placeholder: "Dibuatkan otomatis" }
        RowLayout {
            spacing: 12
            Btn { text: root.dipilih.length > 1 ? "Gabungkan " + root.dipilih.length + " klip" : "Gabungkan klip"; primary: true; enabled: !Store.job && root.dipilih.length > 1
                onClicked: if (Store.call("clip.long", {clips: root.dipilih, title: pJudul.text}) !== undefined) { root.panjang = false; root.dipilih = []; Store.page = "Alur" } }
            Txt { text: "Musik dan pembuatan otomatis diatur di Pengaturan › Klip"; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
        }
    }
    Kosong { visible: !root.k; ikon: "klip"; judul: "Belum ada klip"; isi: "Klip otomatis, klip manual, dan hasil editor terkumpul di sini."; tombol: "Buka editor video"; onKlik: Store.page = "Editor" }

    RowLayout {
        visible: !!root.k
        Layout.fillWidth: true
        spacing: 16
        ColumnLayout {
          Layout.preferredWidth: 270; Layout.fillWidth: false; Layout.alignment: Qt.AlignTop; spacing: 16
          Kartu {
            judul: "Penyimpanan"
            info: root.ukuran(root.ruang.total) + " dipakai " + Object.keys(root.ruang.sizes).length + " klip"
            Txt { text: "Simpan paling banyak"; dim: true; font.pixelSize: 13 }
            Pilih { Layout.fillWidth: true; value: Store.settings.keep_clips; opsi: [{id: 0, name: "Semua klip"}].concat([3, 5, 10, 20, 50].map(i => ({id: i, name: i + " klip"}))); onDipilih: i => Store.simpan({keep_clips: i}) }
            Txt { visible: Store.settings.keep_clips > 0; dim: true; font.pixelSize: 12; Layout.fillWidth: true; text: "Klip terlama dihapus sendiri setiap ada klip baru, termasuk yang belum diposting. Yang menunggu diunggah tidak ikut terhapus." }
            Btn { visible: root.ruang.excess > 0; Layout.fillWidth: true; danger: true; ikon: "hapus"; enabled: !Store.job; text: "Hapus " + root.ruang.excess + " klip lama"; onClicked: { if (Store.call("clip.clean") !== undefined) root.ukur() } }
          }
          Kartu {
            Layout.preferredWidth: 270; Layout.fillWidth: false; Layout.alignment: Qt.AlignTop
            jarak: 4
            Btn { visible: !root.banyak && Store.clips.length > 1; Layout.fillWidth: true; ikon: "daftar"; text: "Pilih beberapa"; tip: "Untuk menghapus banyak klip sekaligus"; onClicked: { root.banyak = true; root.tanda = [] } }
            ColumnLayout {
                visible: root.banyak; Layout.fillWidth: true; Layout.bottomMargin: 6; spacing: 8
                Txt { Layout.fillWidth: true; bold: true; text: root.ditandai.length ? root.ditandai.length + " klip dipilih, " + root.ukuran(root.ditandai.reduce((n, i) => n + (root.ruang.sizes[i] || 0), 0)) : "Pencet klip yang mau dihapus" }
                RowLayout { Layout.fillWidth: true; spacing: 8; visible: !root.yakinBanyak
                    Btn { Layout.fillWidth: true; text: root.ditandai.length === root.bisaHapus.length && root.ditandai.length ? "Kosongkan" : "Pilih semua"; onClicked: root.tanda = root.ditandai.length === root.bisaHapus.length ? [] : root.bisaHapus.slice() }
                    Btn { Layout.fillWidth: true; text: "Batal"; onClicked: root.selesaiPilih() } }
                Btn { Layout.fillWidth: true; visible: !root.yakinBanyak; primary: true; danger: true; ikon: "hapus"; enabled: root.ditandai.length > 0 && !Store.job; tip: Store.job ? "Tunggu pekerjaan yang berjalan selesai" : ""; text: root.ditandai.length ? "Hapus " + root.ditandai.length + " klip" : "Hapus"; onClicked: root.yakinBanyak = true }
                Txt { visible: root.yakinBanyak; Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Video dan bahan editnya dihapus dari komputer ini dan tidak bisa dikembalikan. Yang sudah tayang di medsos tetap ada." }
                Btn { visible: root.yakinBanyak; Layout.fillWidth: true; primary: true; danger: true; ikon: "hapus"; text: "Ya, hapus " + root.ditandai.length + " klip"; onClicked: if (Store.call("clip.delete", {ids: root.ditandai}) !== undefined) { root.selesaiPilih(); root.ukur() } }
                Btn { visible: root.yakinBanyak; Layout.fillWidth: true; text: "Tidak jadi"; onClicked: root.yakinBanyak = false }
            }
            Repeater {
                model: Store.clips
                delegate: Rectangle {
                    id: baris
                    required property var modelData
                    readonly property bool dipilih: root.banyak ? root.ditandai.includes(modelData.id) : !!root.k && root.k.id === modelData.id
                    readonly property bool boleh: !root.banyak || root.bisaHapus.includes(modelData.id)
                    Layout.fillWidth: true
                    implicitHeight: cc.implicitHeight + 16
                    radius: Theme.r
                    opacity: boleh ? 1 : 0.45
                    color: dipilih ? Theme.accentSoft : hh.hovered ? Theme.hover : "transparent"
                    HoverHandler { id: hh; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: if (root.banyak) root.tandai(modelData.id); else root.pilihan = modelData.id }
                    ColumnLayout {
                        id: cc
                        x: 10; y: 8; width: parent.width - 20
                        spacing: 5
                        RowLayout { Layout.fillWidth: true; spacing: 8
                            Centang { visible: root.banyak; on: baris.dipilih; Layout.alignment: Qt.AlignTop }
                            Txt { text: modelData.title || "Tanpa judul"; font.pixelSize: 13; Layout.fillWidth: true; maximumLineCount: 2; elide: Text.ElideRight } }
                        Txt { visible: root.banyak && !baris.boleh; text: "Masih menunggu diunggah"; dim: true; font.pixelSize: 12 }
                        Flow {
                            Layout.fillWidth: true; spacing: 5
                            Pill { text: modelData.label; kind: dari(modelData.status) }
                            Pill { text: modelData.regular ? "Video YouTube" : "Shorts dan Reels" }
                            Txt { text: Theme.waktu(modelData.created_at) + (root.ruang.sizes[modelData.id] ? ", " + root.ukuran(root.ruang.sizes[modelData.id]) : ""); dim: true; font.pixelSize: 12 }
                        }
                    }
                }
            }
          }
        }
        Player { visible: !root.landscape; Layout.preferredWidth: 300; Layout.preferredHeight: 533; Layout.alignment: Qt.AlignTop; path: !root.landscape && root.k && root.k.output_path || "" }
        ColumnLayout {
            Layout.fillWidth: true; Layout.alignment: Qt.AlignTop
            spacing: 16
            Player { visible: root.landscape; Layout.fillWidth: true; Layout.preferredHeight: width * 9 / 16; path: root.landscape ? root.k.output_path || "" : "" }
            Kartu {
                id: kb
                readonly property var cek: root.k && root.k.brief_checks || []
                readonly property int salah: cek.filter(c => c.ok === false).length
                readonly property int mata: cek.filter(c => c.ok === null).length
                visible: cek.length > 0
                judul: salah ? salah + " syarat brief belum terpenuhi" : mata ? "Sesuai brief, tinggal " + mata + " yang perlu kamu lihat" : "Sesuai brief"
                info: root.k && root.k.brief || ""
                Repeater {
                    model: kb.cek
                    delegate: RowLayout {
                        id: ck
                        required property var modelData
                        Layout.fillWidth: true; spacing: 10
                        Ikon { name: ck.modelData.ok ? "cek" : ck.modelData.ok === null ? "main" : "kurang"; size: 16; color: ck.modelData.ok ? Theme.ok : ck.modelData.ok === null ? Theme.dim : Theme.warn; Layout.alignment: Qt.AlignTop; Layout.topMargin: 2 }
                        Txt { text: ck.modelData.label + (ck.modelData.ok ? "" : ". " + ck.modelData.tip); font.pixelSize: 14; Layout.fillWidth: true }
                    }
                }
            }
            Kartu {
                id: rev
                readonly property var riwayat: root.k && root.k.revisions || []
                readonly property bool jalan: riwayat.some(r => r.status === "running")
                readonly property bool bisa: !!root.k && ["ready", "exported"].includes(root.k.status)
                visible: bisa && !!root.k.editable && !root.terkunci
                judul: "Ada yang mau direvisi?"
                info: "Tulis maumu, agent AI yang mengerjakan. Atau edit sendiri. Versi lama tetap disimpan."
                Isian { id: eRev; multi: true; tinggi: 76; enabled: !rev.jalan; placeholder: "Misalnya: buang 5 detik awal, kecilkan suara di akhir, judulnya bikin lebih penasaran" }
                Flow { Layout.fillWidth: true; spacing: 8; visible: !rev.jalan
                    Repeater { model: ["Buang bagian awal yang lambat", "Buat lebih singkat", "Judul lebih menarik", "Zoom ke wajah saat reaksi"]
                        delegate: Btn { required property string modelData; text: modelData; ikon: "tambah"; onClicked: eRev.text = (eRev.text.trim() ? eRev.text.trim().replace(/[.,]?$/, ", ") : "") + (eRev.text.trim() ? modelData.toLowerCase() : modelData) } } }
                Flow { Layout.fillWidth: true; spacing: 8
                    Btn { primary: true; ikon: "kilau"; text: rev.jalan ? "Sedang direvisi…" : "Revisi pakai agent"; enabled: !Store.job && eRev.text.trim().length > 2; onClicked: if (Store.call("clip.revise", {id: root.k.id, note: eRev.text.trim()}) !== undefined) eRev.text = "" }
                    Btn { ikon: "gunting"; text: "Edit sendiri"; enabled: !rev.jalan; onClicked: if (Store.call("editor.open", {id: root.k.id}) !== undefined) Store.page = "Editor" }
                    Btn { visible: rev.riwayat.some(r => r.status === "done"); enabled: !Store.job; ikon: "urung"; text: "Kembalikan versi sebelumnya"; onClicked: Store.call("clip.revise_undo", {id: root.k.id}) } }
                Repeater {
                    model: rev.riwayat.slice(0, 4)
                    delegate: RowLayout { id: rv; required property var modelData; Layout.fillWidth: true; spacing: 10
                        Pill { Layout.alignment: Qt.AlignTop; text: ({running: "Dikerjakan", done: "Selesai", failed: "Belum jadi", undone: "Dikembalikan"})[rv.modelData.status] || rv.modelData.status; kind: ({running: "accent", done: "ok", failed: "bad"})[rv.modelData.status] || "" }
                        ColumnLayout { spacing: 2; Layout.fillWidth: true
                            Txt { visible: !!rv.modelData.note; text: rv.modelData.note; Layout.fillWidth: true; maximumLineCount: 3; elide: Text.ElideRight }
                            Txt { visible: !!rv.modelData.reply; text: rv.modelData.reply; dim: true; font.pixelSize: 13; Layout.fillWidth: true } } } }
            }
            Kartu {
                id: lanjut
                property bool yakin: false
                property bool lain: false
                // Pilihan akun untuk klip ini saja; null = ikut Pengaturan.
                property var sendiri: null
                readonly property var akun: Store.akunMedsos.filter(a => a.is_active && !a.messaging_only && (!root.landscape || a.platform === "youtube"))
                readonly property var bawaan: { if (Store.sendiri && root.k && root.k.automation) { const au = (Store.settings.automations || []).find(a => a.id === root.k.automation); return au ? akun.filter(a => au.accounts.includes(a.id)).map(a => a.id) : [] }
                    const m = (Store.sendiri ? Store.settings.accounts : Store.settings.openpost_accounts) || {}; return akun.filter(a => Store.settings.platforms.includes(a.platform) && [].concat(m[a.platform] || []).includes(a.id)).map(a => a.id) }
                readonly property var tujuan: sendiri || bawaan
                readonly property bool digilir: !(root.k && root.k.automation) && Store.sendiri && !sendiri && Store.settings.account_mode === "giliran" && akun.some((a, i) => bawaan.includes(a.id) && akun.some((b, j) => j > i && b.platform === a.platform && bawaan.includes(b.id)))
                Connections { target: root; function onIdKChanged() { lanjut.yakin = false; lanjut.sendiri = null; root.hapus = false } }
                readonly property bool bisa: !!root.k && root.k.kind !== "manual" && root.k.status === "ready"
                judul: !root.k ? "" : root.terkunci ? "Sudah dikirim" : bisa ? "Sudah cocok? Posting" : root.k.label
                Flow {
                    Layout.fillWidth: true; spacing: 8
                    Denyut { visible: lanjut.bisa && !lanjut.yakin; tunjuk: false; enabled: !rev.jalan; ikon: "kirim"; text: Store.adaAkun ? "Posting" : "Sambungkan akun dulu"; onClicked: { if (Store.adaAkun) lanjut.yakin = true; else if (Store.sendiri) Store.panduan = "youtube"; else Store.buka("Pengaturan", "Posting") } }
                    Denyut { visible: lanjut.yakin; ikon: "cek"; text: "Ya, posting sekarang"; enabled: lanjut.tujuan.length > 0; onClicked: { lanjut.yakin = false; Store.call("clip.post", lanjut.sendiri ? {id: root.k.id, accounts: lanjut.sendiri} : {id: root.k.id}); lanjut.sendiri = null } }
                    Btn { visible: lanjut.yakin; text: "Batal"; onClicked: lanjut.yakin = false }
                    Btn { visible: root.terkunci; text: "Lihat statusnya"; ikon: "kirim"; onClicked: Store.page = "Publikasi" }
                    Btn { visible: !root.hapus && !lanjut.yakin && !!root.k; danger: true; ikon: "hapus"; text: "Hapus video"; enabled: !Store.job; tip: Store.job ? "Tunggu pekerjaan yang berjalan selesai" : ""; onClicked: root.hapus = true }
                    Btn { flat2: true; leftPadding: 18; text: lanjut.lain ? "Tutup lainnya" : "Lainnya…"; onClicked: lanjut.lain = !lanjut.lain }
                }
                Txt { visible: lanjut.yakin; font.pixelSize: 14; Layout.fillWidth: true
                    text: !lanjut.tujuan.length ? lanjut.akun.length ? "Pilih minimal satu akun." : "Belum ada akun tujuan. Sambungkan dulu di Pengaturan." : lanjut.digilir ? "Akunnya digilir otomatis. Mau tentukan sendiri? Pencet akunnya." : "Dikirim ke " + lanjut.akun.filter(a => lanjut.tujuan.includes(a.id)).map(a => Theme.nama(a.platform) + " (" + a.account_username + ")").join(", ") + "." }
                GrupAlir { visible: lanjut.yakin && Store.sendiri && lanjut.akun.length > 1; Layout.fillWidth: true
                    Repeater { model: lanjut.akun
                        delegate: Btn { required property var modelData; on: !lanjut.digilir && lanjut.tujuan.includes(modelData.id); ikon: on ? "cek" : "tambah"; text: modelData.account_username; tip: Theme.nama(modelData.platform)
                            onClicked: { const l = lanjut.digilir ? [] : lanjut.tujuan.filter(i => i !== modelData.id); if (!on) l.push(modelData.id); lanjut.sendiri = l } } } }
                Flow { visible: root.hapus; spacing: 8; Layout.fillWidth: true
                    Btn { primary: true; danger: true; ikon: "hapus"; text: "Ya, hapus selamanya"; onClicked: { root.hapus = false; const i = root.k.id; if (Store.call("clip.delete", {id: i}) !== undefined) root.ukur() } }
                    Btn { text: "Batal"; onClicked: root.hapus = false } }
                Txt { visible: root.hapus; dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Video dan bahan editnya dihapus dari komputer ini dan tidak bisa dikembalikan. Yang sudah tayang di medsos tetap ada." }
                Row { visible: lanjut.lain; spacing: 8
                    Btn { text: "Atur akun dan waktunya"; ikon: "pena"; visible: !!root.k && !!root.k.output_path && root.k.kind !== "manual"; onClicked: Store.tulis({text: [root.k.title, root.k.description, root.k.hashtags].filter(x => x).join("\n\n"), title: root.k.title, files: [root.k.output_path]}) }
                    Btn { text: "Buka folder"; visible: !!root.k && !!root.k.output_path; onClicked: Store.ask("link.open", {target: root.k.output_path.replace(/[\/\\][^\/\\]*$/, "")}) }
                }
            }
            Kartu {
                id: tmb
                readonly property var pilihanT: root.k && root.k.thumbnails || []
                readonly property bool lebar: !!root.k && !!root.k.regular
                property int sibukUntuk: 0
                readonly property bool sibuk: sibukUntuk > 0
                function buat() {
                    const i = root.idK; sibukUntuk = i
                    const a = {id: i}; if (eThumb.text.trim() || pilihanT.length) a.text = eThumb.text.trim()
                    Store.ask("thumbnail.make", a, r => { tmb.sibukUntuk = 0; if (r.note) Store.gagal(r.note); if (root.idK === i) eThumb.text = r.text }, e => { tmb.sibukUntuk = 0; Store.gagal(e) })
                }
                function isiTeks() { eThumb.text = pilihanT.length && pilihanT[0].text || "" }
                Connections { target: root; function onIdKChanged() { tmb.isiTeks() } }
                Component.onCompleted: isiTeks()
                readonly property bool terbit: !!root.k && root.k.publications.some(p => p.platform === "youtube" && p.status === "published" && String(p.account).startsWith("yt:"))
                function kirim() {
                    const i = root.idK; sibukUntuk = i
                    Store.ask("thumbnail.send", {id: i}, () => { tmb.sibukUntuk = 0; Store.toast = {kind: "ok", text: "Thumbnail terpasang di YouTube. Kadang perlu beberapa menit sampai terlihat."} }, e => { tmb.sibukUntuk = 0; Store.gagal(e) })
                }
                visible: !!root.k && !!root.k.output_path
                judul: "Thumbnail"
                info: terbit ? "Videonya sudah terbit. Pilih gambarnya, lalu pasang di YouTube." : "Orangnya dipotong dari latar lalu diberi teks. Yang dipilih ikut terpasang di YouTube" + (lebar ? "." : ", sedangkan Reels memakai gambar dari videonya.")
                GridLayout {
                    visible: tmb.pilihanT.length > 0
                    Layout.fillWidth: true; columns: 3; columnSpacing: 10; rowSpacing: 10
                    Repeater {
                        model: tmb.pilihanT
                        delegate: Rectangle {
                            id: pt
                            required property var modelData
                            readonly property bool dipakai: !!root.k && root.k.thumbnail === modelData.path
                            Layout.fillWidth: true; Layout.preferredWidth: 100; Layout.maximumWidth: tmb.lebar ? 320 : 150
                            Layout.preferredHeight: width * (tmb.lebar ? 9 / 16 : 16 / 9)
                            radius: Theme.r; color: Theme.hover
                            Image { anchors { fill: parent; margins: 4 } source: Theme.url(pt.modelData.path); asynchronous: true; cache: false; sourceSize.width: 640; fillMode: Image.PreserveAspectFit; opacity: hp.hovered && !pt.dipakai ? 0.85 : 1 }
                            Rectangle { anchors.fill: parent; radius: parent.radius; color: "transparent"; border { width: pt.dipakai ? 3 : 0; color: Theme.accent } }
                            HoverHandler { id: hp; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: Store.call("thumbnail.use", {id: root.k.id, path: pt.dipakai ? "" : pt.modelData.path}) }
                        }
                    }
                }
                Txt { visible: tmb.pilihanT.length > 0; dim: true; font.pixelSize: 13; Layout.fillWidth: true
                    text: root.k && root.k.thumbnail ? "Yang bergaris tepi dipakai. Pencet gambar lain untuk mengganti." : "Belum ada yang dipakai. Pencet satu gambar." }
                Isian { id: eThumb; label: "Teks di gambar"; placeholder: tmb.pilihanT.length ? "Kosong = tanpa teks" : "Kosong = diambil dari hook klip ini"; enabled: !tmb.sibuk }
                Flow { Layout.fillWidth: true; spacing: 8
                    Btn { visible: tmb.terbit && !!root.k.thumbnail; primary: true; ikon: "unggah"; enabled: !tmb.sibuk; text: "Pasang di YouTube"; onClicked: tmb.kirim() }
                    Btn { primary: !tmb.pilihanT.length; ikon: "gambar"; enabled: !tmb.sibuk; text: tmb.sibuk ? "Membuat thumbnail…" : tmb.pilihanT.length ? "Buat lagi" : "Buat thumbnail"; onClicked: tmb.buat() }
                    Btn { visible: tmb.pilihanT.length > 0; text: "Buka folder"; onClicked: Store.ask("link.open", {target: tmb.pilihanT[0].path.replace(/[\/\\][^\/\\]*$/, "")}) } }
            }
            Kartu {
                visible: lanjut.lain
                judul: "Judul dan teks"
                info: root.terkunci ? "Sudah masuk antrean, jadi teksnya dikunci." : ""
                enabled: !root.terkunci
                Isian { id: eJudul; label: "Judul"; text: root.k && root.k.title || "" }
                Isian { id: eDesk; label: "Deskripsi"; multi: true; text: root.k && root.k.description || "" }
                Isian { id: eTag; label: "Hashtag"; text: root.k && root.k.hashtags || "" }
                Btn { visible: !root.terkunci; text: "Simpan teks"; onClicked: Store.call("clip.copy", {id: root.k.id, title: eJudul.text, description: eDesk.text, hashtags: eTag.text}) }
            }
            Btn { flat2: true; visible: lanjut.lain && !!root.k && (!!root.k.seo || !!root.k.segments); text: root.rinci ? "Sembunyikan rincian" : "Lihat skor SEO dan urutan momen" + (root.k && root.k.seo ? " (" + root.k.seo.score + "/100)" : ""); onClicked: root.rinci = !root.rinci }
            Kartu {
                judul: "Saran supaya mudah ditemukan" + (root.k && root.k.seo ? " (" + root.k.seo.score + "/100)" : "")
                info: "Perkiraan dari judul, hook, dan durasi. Bukan jaminan ramai."
                visible: lanjut.lain && root.rinci && !!root.k && !!root.k.seo
                Repeater {
                    model: root.k && root.k.seo ? (root.k.seo.checks || []) : []
                    delegate: RowLayout {
                        required property var modelData
                        Layout.fillWidth: true; spacing: 10
                        Ikon { name: modelData.ok ? "cek" : "kurang"; size: 15; color: modelData.ok ? Theme.ok : Theme.warn; Layout.alignment: Qt.AlignTop; Layout.topMargin: 2 }
                        Txt { text: modelData.ok ? modelData.label : modelData.label + ": " + modelData.tip; font.pixelSize: 13; Layout.fillWidth: true }
                    }
                }
            }
            Kartu {
                judul: "Urutan momen"
                visible: lanjut.lain && root.rinci && !!root.k && !!root.k.segments && root.k.segments.length > 0
                Repeater {
                    model: root.k && root.k.segments || []
                    delegate: RowLayout {
                        required property var modelData
                        Layout.fillWidth: true; spacing: 12
                        Txt { text: ({setup: "Awal", action: "Aksi", resolution: "Akhir", reaction: "Reaksi"})[modelData.role] || modelData.role || ""; font.pixelSize: 13; Layout.preferredWidth: 70 }
                        Txt { text: Theme.jam(modelData.start) + " sampai " + Theme.jam(modelData.end); dim: true; font.pixelSize: 13; Layout.fillWidth: true }
                        Txt { text: Math.round(modelData.end - modelData.start) + " dtk"; dim: true; font.pixelSize: 13 }
                    }
                }
            }
            Txt { visible: !!text; text: root.k ? root.k.error || root.k.note || "" : ""; color: root.k && root.k.error ? Theme.bad : Theme.dim; font.pixelSize: 13; Layout.fillWidth: true }
        }
    }
}
