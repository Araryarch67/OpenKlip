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
    onVisibleChanged: terima()
    Component.onCompleted: terima()
    property var dipilih: []
    readonly property var bahan: Store.clips.filter(c => c.output_path && c.kind !== "long" && c.status !== "failed")
    readonly property bool landscape: !!k && k.kind === "long"
    function pilih(id) { dipilih = dipilih.includes(id) ? dipilih.filter(x => x !== id) : dipilih.concat([id]) }
    readonly property var k: Store.clips.find(c => c.id === pilihan) || Store.clips[0] || null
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
        Btn { text: "Buat klip"; primary: true; enabled: !Store.job && mVideo.text && mAt.text
            onClicked: if (Store.call("clip.manual", {path: mVideo.text, at: mAt.text, hook: mHook.text, title: mJudul.text, transcript: mTrans.text}) !== undefined) root.manual = false }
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
        Kartu {
            Layout.preferredWidth: 270; Layout.fillWidth: false; Layout.alignment: Qt.AlignTop
            jarak: 4
            Repeater {
                model: Store.clips
                delegate: Rectangle {
                    required property var modelData
                    Layout.fillWidth: true
                    implicitHeight: cc.implicitHeight + 16
                    radius: 8
                    color: root.k && root.k.id === modelData.id ? Theme.accentSoft : hh.hovered ? Theme.hover : "transparent"
                    HoverHandler { id: hh; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.pilihan = modelData.id }
                    ColumnLayout {
                        id: cc
                        x: 10; y: 8; width: parent.width - 20
                        spacing: 5
                        Txt { text: modelData.title || "Tanpa judul"; font.pixelSize: 13; Layout.fillWidth: true; maximumLineCount: 2; elide: Text.ElideRight }
                        Flow {
                            Layout.fillWidth: true; spacing: 5
                            Pill { text: modelData.label; kind: dari(modelData.status) }
                            Pill { text: modelData.regular ? "Video YouTube" : "Shorts dan Reels" }
                            Txt { text: Theme.waktu(modelData.created_at); dim: true; font.pixelSize: 12 }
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
                id: lanjut
                property bool yakin: false
                property bool lain: false
                Connections { target: root; function onKChanged() { lanjut.yakin = false } }
                readonly property bool bisa: !!root.k && root.k.kind !== "manual" && root.k.status === "ready"
                judul: !root.k ? "" : root.terkunci ? "Sudah dikirim" : bisa ? "Sudah ditonton? Sekarang pilih" : root.k.label
                RowLayout {
                    Layout.fillWidth: true; spacing: 12
                    Denyut { visible: lanjut.bisa && !lanjut.yakin; tunjuk: false; ikon: "kirim"; text: Store.adaAkun ? "Posting" : "Sambungkan akun dulu"; onClicked: { if (Store.adaAkun) lanjut.yakin = true; else if (Store.sendiri) Store.panduan = "youtube"; else Store.buka("Pengaturan", "Posting") } }
                    Denyut { visible: lanjut.yakin; ikon: "cek"; text: "Ya, posting sekarang"; onClicked: { lanjut.yakin = false; Store.call("clip.post", {id: root.k.id}) } }
                    Btn { visible: lanjut.yakin; text: "Batal"; font.pixelSize: 15; padding: 12; onClicked: lanjut.yakin = false }
                    Btn { visible: !lanjut.yakin && !!root.k && !!root.k.editable; text: "Ubah videonya"; ikon: "gunting"; font.pixelSize: 15; padding: 12; onClicked: if (Store.call("editor.open", {id: root.k.id}) !== undefined) Store.page = "Editor" }
                    Btn { visible: root.terkunci; text: "Lihat statusnya"; ikon: "kirim"; font.pixelSize: 15; padding: 12; onClicked: Store.page = "Publikasi" }
                }
                Txt { visible: lanjut.yakin; font.pixelSize: 14; Layout.fillWidth: true; text: { const peta = (Store.sendiri ? Store.settings.accounts : Store.settings.openpost_accounts) || {}
                    const l = Store.settings.platforms.filter(p => peta[p] && (!root.landscape || p === "youtube")).map(p => { const a = Store.akunMedsos.find(a => a.id === peta[p]); return Theme.nama(p) + (a ? " (" + a.account_username + ")" : "") })
                    return l.length ? "Klip ini dikirim ke " + l.join(", ") + "." : "Belum ada akun tujuan. Pilih dulu di Pengaturan." } }
                Btn { flat2: true; leftPadding: 0; text: lanjut.lain ? "Tutup lainnya" : "Lainnya…"; onClicked: lanjut.lain = !lanjut.lain }
                Row { visible: lanjut.lain; spacing: 8
                    Btn { text: "Atur akun dan waktunya"; ikon: "pena"; visible: !!root.k && !!root.k.output_path && root.k.kind !== "manual"; onClicked: Store.tulis({text: [root.k.title, root.k.description, root.k.hashtags].filter(x => x).join("\n\n"), title: root.k.title, files: [root.k.output_path]}) }
                    Btn { text: "Buka folder"; visible: !!root.k && !!root.k.output_path; onClicked: Qt.openUrlExternally(Theme.url(root.k.output_path.replace(/[\/\\][^\/\\]*$/, ""))) }
                }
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
