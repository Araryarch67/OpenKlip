import QtQuick
import QtQuick.Layouts
import openklip

Kartu {
    id: root
    judul: "Channel dan topik"
    info: "Klip selalu diambil dari live yang sudah selesai. Yang aktif diperiksa bergiliran."
    function ubah(i, p) { const l = JSON.parse(JSON.stringify(Store.settings.channels)); Object.assign(l[i], p); return Store.simpan({channels: l}) }
    Repeater {
        model: Store.settings.channels
        delegate: ColumnLayout {
            id: kn
            required property var modelData
            required property int index
            readonly property bool topik: Store.topik(modelData)
            readonly property var info2: Store.channels.find(c => c.id === modelData.id)
            Layout.fillWidth: true
            spacing: 6
            Rectangle { visible: kn.index > 0; Layout.fillWidth: true; height: 1; color: Theme.line; Layout.bottomMargin: 6 }
            RowLayout {
                Layout.fillWidth: true
                Saklar { text: kn.topik ? "Topik: " + kn.modelData.name : kn.modelData.name; checked: kn.modelData.enabled; Layout.fillWidth: true; onDiubah: on => root.ubah(kn.index, {enabled: on}) }
                Txt { visible: !!kn.info2 && !!kn.info2.last_scan_at; text: kn.info2 ? kn.info2.sources + " live tercatat" : ""; dim: true; font.pixelSize: 13 }
                Btn { ikon: "hapus"; tip: kn.topik ? "Hapus topik" : "Hapus channel"; onClicked: Store.simpan({channels: Store.settings.channels.filter((x, i) => i !== kn.index)}) }
            }
            Txt { visible: kn.modelData.enabled && kn.modelData.rule !== "general" && String(kn.modelData.rule).includes("coc"); text: "Hanya tutorial serangan CoC yang lengkap dan berakhir bintang tiga"; dim: true; font.pixelSize: 13; Layout.leftMargin: 48 }
            Saklar { visible: kn.modelData.enabled; Layout.leftMargin: 48; Layout.fillWidth: true; font.pixelSize: 13; text: kn.topik ? "Saya boleh memakai live yang ditemukan untuk topik ini" : "Channel ini mengizinkan saya mengambil videonya"; checked: kn.modelData.media_policy === "yt_dlp_allowed"; onDiubah: on => root.ubah(kn.index, {media_policy: on ? "yt_dlp_allowed" : "local_only"}) }
            RowLayout { visible: kn.modelData.enabled; Layout.leftMargin: 48; Txt { text: "Kamera wajah"; dim: true; font.pixelSize: 13 }
                Pilih { value: kn.modelData.facecam || ""; opsi: [{id: "", name: "Cari otomatis"}, {id: "kiri_atas", name: "Kiri atas"}, {id: "kanan_atas", name: "Kanan atas"}, {id: "kiri_bawah", name: "Kiri bawah"}, {id: "kanan_bawah", name: "Kanan bawah"}]; onDipilih: i => root.ubah(kn.index, {facecam: i}) } }
            Txt { visible: !!kn.info2 && !!kn.info2.last_scan_error; text: kn.info2 && kn.info2.last_scan_error || ""; color: Theme.warn; font.pixelSize: 13; Layout.leftMargin: 48; Layout.fillWidth: true }
        }
    }
    Rectangle { Layout.fillWidth: true; height: 1; color: Theme.line }
    Isian { id: tp; label: "Tambah topik: orang, acara, atau hal yang sedang ramai"; placeholder: "Misalnya Prabowo"; bantu: "Livenya dicari dari banyak channel, jadi hak pakainya ikut channel yang menyiarkan"
        pilihan: Btn { text: "Tambah"; enabled: tp.text.trim().length > 2; onClicked: if (Store.tambahTopik(tp.text)) tp.text = "" } }
    Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: "Nyalakan izin hanya kalau channelnya memang membolehkan klip. Tanpa izin, OpenKlip hanya memakai video yang kamu taruh sendiri di folder media." }
    Isian { id: al; label: "Tambah channel: tempel alamat YouTube-nya"; placeholder: "https://www.youtube.com/@nama"
        pilihan: Btn { text: "Tambah"; enabled: Store.kanalSah(al.text); onClicked: if (Store.tambahKanal(al.text)) al.text = "" } }
}
