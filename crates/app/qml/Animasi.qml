import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Animasi"
    info: "Tulis ide, rapikan naskahnya sampai puas, lalu jadikan video"
    lebar: 1000
    property var pilihan: null
    property var naskah: null
    property bool berubah: false
    readonly property var a: Store.animations.find(x => x.id === pilihan) || null
    readonly property bool ai: Store.tools.some(t => t.id === "ai" && t.ok)
    readonly property bool mesin: Store.tools.some(t => t.id === "skills" && t.ok)
    function muat() { if (!berubah) naskah = a && a.script ? JSON.parse(JSON.stringify(a.script)) : null }
    onAChanged: muat()
    function ganti(f) { const n = JSON.parse(JSON.stringify(naskah)); f(n); naskah = n; berubah = true }
    // Perubahan teks tidak membangun ulang formulir supaya kursor tidak lompat.
    function tik(f) { f(naskah); berubah = true }
    function simpan() { if (!berubah) return true; const ok = Store.call("anim.save", {id: a.id, script: naskah}) !== undefined; if (ok) { berubah = false; muat() } return ok }
    function buka(id) { berubah = false; pilihan = id; muat() }
    Connections { target: Store; function onDraftChanged() { root.ambil() } }
    Component.onCompleted: ambil()
    function ambil() { if (Store.draft && Store.draft.idea !== undefined) { buka(null); ide.text = Store.draft.idea; Store.draft = null } }

    Kartu {
        visible: !root.a
        Isian { id: ide; label: "Idenya apa?"; multi: true; tinggi: 90; placeholder: "Kenapa pesawat jarang terbang di atas Tibet" }
        RowLayout {
            spacing: 12
            Txt { text: "Gaya"; dim: true; font.pixelSize: 13 }
            Pilih { id: gaya; implicitWidth: 230; value: ""; opsi: [{id: "", name: "Pilihkan yang cocok"}].concat(Store.styles.map(s => ({id: s.id, name: s.name}))); onDipilih: i => value = i }
            Txt { text: "Jumlah adegan"; dim: true; font.pixelSize: 13 }
            Pilih { id: jml; implicitWidth: 70; value: 4; opsi: [1, 2, 3, 4, 5, 6, 8, 10].map(i => ({id: i, name: String(i)})); onDipilih: i => value = i }
        }
        Txt { visible: gaya.value; dim: true; font.pixelSize: 13; text: { const s = Store.styles.find(x => x.id === gaya.value); return s ? s.desc : "" } }
        Row {
            spacing: 8
            Btn { text: "Buat naskah"; primary: true; ikon: "kilau"; enabled: root.ai && ide.text.trim().length > 4; onClicked: { const r = Store.call("anim.create", {idea: ide.text, style: gaya.value, scenes: jml.value}); if (r) { root.buka(r.id); ide.text = "" } } }
            Btn { text: "Tulis naskah sendiri"; onClicked: { const r = Store.call("anim.blank", {idea: ide.text, style: gaya.value}); if (r) root.buka(r.id) } }
        }
        Txt { visible: !root.ai; dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Naskah otomatis memakai Claude Code, ChatGPT, atau Antigravity CLI di komputermu. Tanpa itu kamu tetap bisa menulis sendiri." }
    }
    Kartu {
        visible: !root.a && Store.animations.length > 0
        judul: "Naskah sebelumnya"
        Repeater {
            model: Store.animations
            delegate: RowLayout {
                required property var modelData
                Layout.fillWidth: true; spacing: 12
                Txt { text: modelData.script ? modelData.script.title : modelData.idea; Layout.fillWidth: true; elide: Text.ElideRight; wrapMode: Text.NoWrap }
                Pill { text: ({writing: "Menulis naskah", review: "Naskah siap", rendering: "Membuat animasi", done: "Selesai", failed: "Gagal"})[modelData.status] || modelData.status; kind: dari(modelData.status) }
                Btn { text: "Buka"; onClicked: root.buka(modelData.id) }
            }
        }
    }

    RowLayout {
        visible: !!root.a
        spacing: 8
        Btn { text: "Semua naskah"; ikon: "kiri"; onClicked: { if (root.simpan()) root.buka(null) } }
        Item { Layout.fillWidth: true }
        Btn { text: "Simpan"; visible: root.berubah; onClicked: root.simpan() }
        Btn { text: "Lihat klip"; visible: !!root.a && !!root.a.clip_id && root.a.status === "done"; onClicked: Store.page = "Klip" }
        Btn { text: "Buat animasi"; primary: true; ikon: "main"; visible: !!root.naskah && root.a.status !== "writing" && root.a.status !== "rendering"; enabled: root.mesin && !Store.job; tip: root.mesin ? "" : "Pasang Gaya animasi di Pengaturan, Alat"; onClicked: if (root.simpan()) Store.call("anim.render", {id: root.a.id}) }
    }
    Kosong { visible: !!root.a && ["writing", "rendering"].includes(root.a.status); ikon: "kilau"; judul: root.a && root.a.status === "writing" ? "Naskah sedang ditulis" : Store.job ? Store.job.label : "Animasi sedang dibuat"; isi: "Kamu bisa pindah halaman, hasilnya tetap tersimpan." }
    Txt { visible: !!root.a && !!root.a.error; text: root.a && root.a.error || ""; color: Theme.bad; Layout.fillWidth: true }
    Kartu {
        visible: !!root.naskah && root.ai && root.a.status === "review"
        Isian { id: masukan; label: "Mau diubah apanya?"; placeholder: "Bikin lebih lucu dan adegan pertama lebih mengejutkan"
            pilihan: Btn { text: "Tulis ulang"; ikon: "kilau"; enabled: masukan.text.trim(); onClicked: if (root.simpan() && Store.call("anim.revise", {id: root.a.id, feedback: masukan.text}) !== undefined) masukan.text = "" } }
    }
    Kartu {
        visible: !!root.naskah
        Isian { label: "Judul"; text: root.naskah ? root.naskah.title : ""; onUbah: t => root.tik(n => n.title = t) }
        Isian { label: "Deskripsi"; text: root.naskah ? root.naskah.description : ""; onUbah: t => root.tik(n => n.description = t) }
    }
    Repeater {
        model: root.naskah ? root.naskah.scenes : []
        delegate: Kartu {
            id: ad
            required property var modelData
            required property int index
            readonly property var gy: Store.styles.find(s => s.id === modelData.style) || ({spec: {}})
            judul: "Adegan " + (index + 1)
            aksi: [
                Pilih { value: ad.modelData.style; opsi: Store.styles; onDipilih: i => root.ganti(n => { n.scenes[ad.index].style = i; n.scenes[ad.index].spec = Store.styles.find(s => s.id === i).spec }) },
                Btn { ikon: "atas"; tip: "Naikkan"; enabled: ad.index > 0; onClicked: root.ganti(n => n.scenes.splice(ad.index - 1, 0, n.scenes.splice(ad.index, 1)[0])) },
                Btn { ikon: "hapus"; tip: "Hapus adegan"; enabled: !!root.naskah && root.naskah.scenes.length > 1; onClicked: root.ganti(n => n.scenes.splice(ad.index, 1)) }
            ]
            Isian { label: "Yang dibacakan"; multi: true; tinggi: 62; text: ad.modelData.narration; onUbah: t => root.tik(n => n.scenes[ad.index].narration = t) }
            Saklar { visible: !!ad.gy.custom && root.ai; text: "AI menggambar adegan baru, bukan hanya mengganti kata"; checked: ad.modelData.custom; onDiubah: on => root.ganti(n => n.scenes[ad.index].custom = on) }
            Isian { visible: ad.modelData.custom; label: "Yang terlihat"; multi: true; tinggi: 62; text: ad.modelData.visual; onUbah: t => root.tik(n => n.scenes[ad.index].visual = t) }
            GridLayout {
                visible: !ad.modelData.custom
                columns: 2; columnSpacing: 16; rowSpacing: 10
                Layout.fillWidth: true
                Repeater {
                    model: Object.keys(ad.modelData.spec)
                    delegate: Isian {
                        required property string modelData
                        readonly property var v: ad.modelData.spec[modelData]
                        readonly property bool daftar: Array.isArray(v)
                        Layout.alignment: Qt.AlignTop; Layout.preferredWidth: 1
                        label: modelData + (daftar ? " (satu per baris)" : typeof v === "boolean" ? " (ya/tidak)" : "")
                        multi: daftar; tinggi: 78
                        text: daftar ? v.map(x => Array.isArray(x) ? x.join(" | ") : String(x)).join("\n") : typeof v === "boolean" ? (v ? "ya" : "tidak") : String(v)
                        onUbah: t => {
                            const num = s => { const x = parseFloat(String(s).replace(",", ".")); return isNaN(x) ? 0 : x }
                            const c = daftar ? t.split("\n").filter(x => x.trim()).map(x => Array.isArray(v[0]) ? x.split("|").map(y => y.trim()) : typeof v[0] === "number" ? num(x) : x) : typeof v === "boolean" ? /^y/i.test(t) : typeof v === "number" ? num(t) : t
                            root.tik(n => n.scenes[ad.index].spec[modelData] = c)
                        }
                    }
                }
            }
            Txt { visible: !!ad.gy.guide && !ad.modelData.custom; text: ad.gy.guide || ""; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
        }
    }
    Btn { visible: !!root.naskah && root.naskah.scenes.length < 12; text: "Tambah adegan"; ikon: "tambah"; onClicked: root.ganti(n => { const l = n.scenes[n.scenes.length - 1]; n.scenes.push({style: l.style, narration: "", visual: "", spec: Store.styles.find(s => s.id === l.style).spec, custom: false}) }) }
}
