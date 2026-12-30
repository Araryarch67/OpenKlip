import QtQuick
import QtQuick.Layouts
import openklip

Kartu {
    id: root
    judul: "Kanal"
    info: "Live yang sudah selesai dari kanal aktif diperiksa bergiliran"
    function ubah(i, p) { const l = JSON.parse(JSON.stringify(Store.settings.channels)); Object.assign(l[i], p); return Store.simpan({channels: l}) }
    Repeater {
        model: Store.settings.channels
        delegate: ColumnLayout {
            id: kn
            required property var modelData
            required property int index
            readonly property var info2: Store.channels.find(c => c.id === modelData.id)
            Layout.fillWidth: true
            spacing: 6
            Rectangle { visible: kn.index > 0; Layout.fillWidth: true; height: 1; color: Theme.line; Layout.bottomMargin: 6 }
            RowLayout {
                Layout.fillWidth: true
                Saklar { text: kn.modelData.name; checked: kn.modelData.enabled; Layout.fillWidth: true; onDiubah: on => root.ubah(kn.index, {enabled: on}) }
                Txt { visible: !!kn.info2 && !!kn.info2.last_scan_at; text: kn.info2 ? kn.info2.sources + " live tercatat" : ""; dim: true; font.pixelSize: 13 }
                Btn { ikon: "hapus"; tip: "Hapus kanal"; onClicked: Store.simpan({channels: Store.settings.channels.filter((x, i) => i !== kn.index)}) }
            }
            Txt { visible: kn.modelData.rule !== "general" && String(kn.modelData.rule).includes("coc"); text: "Hanya tutorial serangan CoC yang lengkap dan berakhir bintang tiga"; dim: true; font.pixelSize: 13; Layout.leftMargin: 48 }
            Saklar { Layout.leftMargin: 48; Layout.fillWidth: true; font.pixelSize: 13; text: "Kanal ini mengizinkan saya mengambil videonya"; checked: kn.modelData.media_policy === "yt_dlp_allowed"; onDiubah: on => root.ubah(kn.index, {media_policy: on ? "yt_dlp_allowed" : "local_only"}) }
            RowLayout { Layout.leftMargin: 48; Txt { text: "Kamera wajah"; dim: true; font.pixelSize: 13 }
                Pilih { value: kn.modelData.facecam || ""; opsi: [{id: "", name: "Cari otomatis"}, {id: "kiri_atas", name: "Kiri atas"}, {id: "kanan_atas", name: "Kanan atas"}, {id: "kiri_bawah", name: "Kiri bawah"}, {id: "kanan_bawah", name: "Kanan bawah"}]; onDipilih: i => root.ubah(kn.index, {facecam: i}) } }
            Txt { visible: !!kn.info2 && !!kn.info2.last_scan_error; text: kn.info2 && kn.info2.last_scan_error || ""; color: Theme.warn; font.pixelSize: 13; Layout.leftMargin: 48; Layout.fillWidth: true }
        }
    }
    Rectangle { Layout.fillWidth: true; height: 1; color: Theme.line }
    Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Nyalakan izin hanya kalau kanalnya memang membolehkan klip. Tanpa izin, OpenKlip hanya memakai video yang kamu taruh sendiri di folder media." }
    RowLayout {
        spacing: 10
        Isian { id: nm; label: "Tambah kanal"; placeholder: "Nama"; Layout.preferredWidth: 180; Layout.fillWidth: false }
        Isian { id: al; label: "Alamat YouTube"; placeholder: "https://www.youtube.com/@nama"; pilihan: Btn { text: "Tambah"; enabled: nm.text.trim() && /youtube\.com\/(@|channel\/|c\/)/.test(al.text)
            onClicked: { const u = al.text.trim().replace(/\/+$/, "").replace(/\/(streams|videos|featured|live)$/, "") + "/streams"
                const id = nm.text.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "kanal-" + Date.now()
                if (Store.settings.channels.some(c => c.id === id)) return Store.gagal("Kanal dengan nama itu sudah ada")
                if (Store.simpan({channels: Store.settings.channels.concat([{id: id, name: nm.text.trim(), url: u, rule: "general", media_policy: "local_only", enabled: true, hashtags: []}])})) { nm.text = ""; al.text = "" } } } }
    }
}
