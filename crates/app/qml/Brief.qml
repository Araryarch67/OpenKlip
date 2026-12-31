import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import openklip

// Brief kampanye clipper: tempel atau pilih berkasnya, periksa aturannya, lalu pakai saat membuat klip.
Laman {
    id: root
    judul: "Klip sesuai brief"
    info: "Aturan dari brief diikuti saat klip dibuat, lalu tiap klip diperiksa"
    lebar: 860
    property var d: null
    property var files: []
    property bool sibuk: false
    property int hapus: 0
    readonly property bool baru: !!d && !d.id
    function nama(p) { return p.replace(/^.*[\/\\]/, "") }
    function baca() {
        sibuk = true
        Store.ask("brief.read", {text: isi.text, files: files}, r => { root.sibuk = false; root.ubah(r.brief) }, e => { root.sibuk = false; Store.gagal(e) })
    }
    function ubah(b) {
        const l = x => (x || []).join("\n")
        eNama.text = b.name || ""; eMin.text = b.min ? String(b.min) : ""; eMax.text = b.max ? String(b.max) : ""
        eTeks.text = l(b.texts); eCaption.text = l(b.caption); eTag.text = (b.hashtags || []).join(" "); eMention.text = (b.mentions || []).join(" ")
        eLarang.text = (b.banned || []).join(", "); eAturan.text = l(b.rules)
        d = {id: b.id || 0, ratio: b.ratio || "", brand: !!b.brand}
        contentY = 0
    }
    function simpan() {
        const baris = t => t.split("\n").map(x => x.trim()).filter(x => x), kata = t => t.split(/[\s,]+/).filter(x => x)
        const r = Store.call("brief.save", {brief: {id: d.id, name: eNama.text, min: Number(eMin.text.replace(",", ".")) || 0, max: Number(eMax.text.replace(",", ".")) || 0, ratio: d.ratio, brand: d.brand,
            texts: baris(eTeks.text), caption: baris(eCaption.text), hashtags: kata(eTag.text), mentions: kata(eMention.text), banned: eLarang.text.split(/[,\n]/).map(x => x.trim()).filter(x => x), rules: baris(eAturan.text)}})
        if (r === undefined) return
        d = null; isi.text = ""; files = []
        pakai(r.id)
    }
    function pakai(id) { Store.draft = {brief: id}; Store.page = "Ringkasan" }
    function ringkas(b) {
        const l = []
        if (b.min || b.max) l.push(b.min && b.max ? b.min + "–" + b.max + " detik" : b.max ? "maksimal " + b.max + " detik" : "minimal " + b.min + " detik")
        if (b.ratio) l.push(b.ratio)
        if (b.texts.length) l.push(b.texts.length + " teks wajib")
        if (b.hashtags.length) l.push(b.hashtags.join(" "))
        if (b.mentions.length) l.push(b.mentions.join(" "))
        return l.join(", ") || "Tanpa syarat khusus"
    }
    aksi: Btn { visible: !!root.d; text: "Batal"; ikon: "tutup"; onClicked: root.d = null }

    // ---------- masukkan brief ----------
    Kartu {
        visible: !root.d
        judul: "Masukkan brief"
        info: "Tempel teksnya, atau pilih foto dan PDF-nya. AI menyalin aturannya, kamu yang memeriksa."
        Isian { id: isi; multi: true; tinggi: 130; enabled: !root.sibuk; placeholder: "Contoh: Durasi 30-60 detik, format 9:16, pakai #KopiSenja, mention @kopi.senja, dilarang menyebut merek lain" }
        Flow { Layout.fillWidth: true; spacing: 8; visible: root.files.length > 0
            Repeater { model: root.files; delegate: Btn { required property string modelData; required property int index; enabled: !root.sibuk; text: root.nama(modelData); ikon: "tutup"; tip: "Lepas"; onClicked: root.files = root.files.filter((x, i) => i !== index) } } }
        Flow { Layout.fillWidth: true; spacing: 8
            Btn { primary: true; ikon: "kilau"; text: root.sibuk ? "Membaca brief…" : "Baca brief"; enabled: !root.sibuk && (!!isi.text.trim() || root.files.length > 0); onClicked: root.baca() }
            Btn { ikon: "gambar"; text: "Pilih foto atau PDF"; enabled: !root.sibuk; onClicked: fb.open() }
            Btn { ikon: "pena"; text: "Isi sendiri"; enabled: !root.sibuk; onClicked: root.ubah({}) } }
        PilihBerkas { id: fb; jenis: "brief"; title: "Pilih brief"; fileMode: FileDialog.OpenFiles; onDipilih: p => { if (!root.files.includes(p)) root.files = root.files.concat([p]) } }
    }

    // ---------- periksa aturannya ----------
    Kartu {
        visible: !!root.d
        judul: root.baru ? "Periksa aturannya" : "Ubah brief"
        info: "Cocokkan dengan brief aslinya. Kosongkan yang tidak disebut."
        Isian { id: eNama; label: "Nama brief"; placeholder: "Kampanye Kopi Senja" }
        GridLayout {
            Layout.fillWidth: true; columns: 3; columnSpacing: 16
            Isian { id: eMin; label: "Paling pendek (detik)"; placeholder: "Bebas" }
            Isian { id: eMax; label: "Paling lama (detik)"; placeholder: "Bebas" }
            ColumnLayout { spacing: 5; Layout.alignment: Qt.AlignTop
                Txt { text: "Rasio"; dim: true; font.pixelSize: 13 }
                Pilih { value: root.d ? root.d.ratio : ""; opsi: [{id: "", name: "Tidak disebut (9:16)"}, {id: "9:16", name: "9:16 Tegak"}, {id: "4:5", name: "4:5"}, {id: "1:1", name: "1:1 Kotak"}, {id: "16:9", name: "16:9 Landscape"}]; onDipilih: i => root.d = Object.assign({}, root.d, {ratio: i}) } }
        }
        Isian { id: eTeks; label: "Teks wajib di dalam video, satu per baris"; multi: true; tinggi: 64 }
        Isian { id: eCaption; label: "Kalimat wajib di caption, satu per baris"; multi: true; tinggi: 64 }
        Isian { id: eTag; label: "Hashtag wajib"; placeholder: "#kopisenja #ngopi" }
        Isian { id: eMention; label: "Mention wajib"; placeholder: "@kopi.senja" }
        Isian { id: eLarang; label: "Kata yang dilarang, pisahkan dengan koma" }
        Isian { id: eAturan; label: "Aturan lain, satu per baris"; multi: true; tinggi: 90; bantu: "AI mengikutinya saat mengedit, tapi kamu yang memastikan dengan menonton klipnya." }
        Saklar { Layout.fillWidth: true; text: "Pakai penutup dan watermark-ku"; checked: !!root.d && root.d.brand; onDiubah: on => root.d = Object.assign({}, root.d, {brand: on}) }
        Btn { primary: true; ikon: "cek"; text: "Simpan dan buat klip"; enabled: !!eNama.text.trim(); onClicked: root.simpan() }
    }

    Kartu {
        visible: !root.d && Store.briefs.length > 0
        judul: "Brief tersimpan"
        Repeater {
            model: Store.briefs.length
            delegate: ColumnLayout {
                id: br
                required property int index
                readonly property var b: Store.briefs[index] || ({id: 0, name: "", texts: [], hashtags: [], mentions: []})
                Layout.fillWidth: true; spacing: 8
                Rectangle { visible: br.index > 0; Layout.fillWidth: true; implicitHeight: 1; color: Theme.line }
                Txt { text: br.b.name; bold: true; Layout.fillWidth: true }
                Txt { text: root.ringkas(br.b); dim: true; font.pixelSize: 13; Layout.fillWidth: true }
                Flow { Layout.fillWidth: true; spacing: 8
                    Btn { visible: root.hapus !== br.b.id; primary: true; ikon: "kilau"; text: "Buat klip"; onClicked: root.pakai(br.b.id) }
                    Btn { visible: root.hapus !== br.b.id; ikon: "pena"; text: "Ubah"; onClicked: root.ubah(br.b) }
                    Btn { visible: root.hapus !== br.b.id; danger: true; ikon: "hapus"; text: "Hapus"; onClicked: root.hapus = br.b.id }
                    Btn { visible: root.hapus === br.b.id; primary: true; danger: true; ikon: "hapus"; text: "Ya, hapus brief"; onClicked: { root.hapus = 0; Store.call("brief.delete", {id: br.b.id}) } }
                    Btn { visible: root.hapus === br.b.id; text: "Batal"; onClicked: root.hapus = 0 } }
            }
        }
    }
}
