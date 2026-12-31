import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: bulan.toLocaleDateString(Qt.locale("id_ID"), "MMMM yyyy")
    lebar: 1300
    property date bulan: { const d = new Date(); return new Date(d.getFullYear(), d.getMonth(), 1) }
    property var posts: []
    property var slots: []
    property var hari: null
    property bool jadwal: false
    readonly property var hariNama: ["Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu"]
    readonly property date awal: { const d = new Date(bulan); d.setDate(1 - (d.getDay() + 6) % 7); return d }
    readonly property bool siap: Store.medsosSiap
    function kapan(p) { return p.actual_run_at || p.scheduled_at || p.published_at || p.created_at }
    function muat() {
        if (!siap || isNaN(awal.getTime())) return
        const z = new Date(awal); z.setDate(z.getDate() + 42)
        Store.ask("posts.list", {calendar_from: awal.toISOString(), calendar_before: z.toISOString(), calendar_order: true, limit: 200}, r => posts = Array.isArray(r) ? r : r.items || [])
        Store.ask("slots.list", {}, r => slots = r || [])
    }
    onBulanChanged: muat()
    onVisibleChanged: if (visible) muat()
    onSiapChanged: muat()
    Component.onCompleted: muat()
    aksi: [
        Grup {
        Btn { ikon: "kiri"; tip: "Bulan lalu"; onClicked: root.bulan = new Date(root.bulan.getFullYear(), root.bulan.getMonth() - 1, 1) }
        Btn { text: "Hari ini"; onClicked: { const d = new Date(); root.bulan = new Date(d.getFullYear(), d.getMonth(), 1) } }
        Btn { ikon: "kanan"; tip: "Bulan depan"; onClicked: root.bulan = new Date(root.bulan.getFullYear(), root.bulan.getMonth() + 1, 1) } },
        Btn { text: "Jadwal rutin"; on: root.jadwal; onClicked: root.jadwal = !root.jadwal },
        Btn { text: "Tulis post"; primary: true; ikon: "pena"; onClicked: Store.tulis({}) }
    ]
    Terkunci {}
    Kartu {
        visible: root.siap && root.jadwal
        judul: "Jadwal rutin"
        info: "Jam terbit yang dipakai tombol slot kosong saat menulis post"
        Flow {
            Layout.fillWidth: true; spacing: 8
            Repeater {
                model: root.slots.slice().sort((a, b) => (a.local_day_of_week * 1440 + a.local_hour * 60 + a.local_minute) - (b.local_day_of_week * 1440 + b.local_hour * 60 + b.local_minute))
                delegate: Btn {
                    required property var modelData
                    text: root.hariNama[modelData.local_day_of_week] + " " + Theme.pad(modelData.local_hour) + ":" + Theme.pad(modelData.local_minute)
                    ikon: "tutup"; tip: "Hapus jam ini"
                    onClicked: Store.ask("slots.delete", {id: modelData.id}, root.muat)
                }
            }
            Txt { visible: !root.slots.length; dim: true; text: "Belum ada jam rutin" }
        }
        RowLayout {
            spacing: 8
            Pilih { id: sh; value: 1; opsi: root.hariNama.map((n, i) => ({id: i, name: n})); onDipilih: i => value = i }
            Pilih { id: sj; implicitWidth: 70; value: 19; opsi: Array.from({length: 24}, (x, i) => ({id: i, name: Theme.pad(i)})); onDipilih: i => value = i }
            Pilih { id: sm; implicitWidth: 70; value: 0; opsi: [0, 15, 30, 45].map(i => ({id: i, name: Theme.pad(i)})); onDipilih: i => value = i }
            Btn { text: "Tambah jam"; onClicked: Store.ask("slots.add", {day: sh.value, hour: sj.value, minute: sm.value}, root.muat) }
            Btn { text: "Sarankan jadwal"; tip: "Dua jam terbit per hari, memakai jam yang paling ramai di channelmu bila datanya sudah cukup"; onClicked: Store.ask("slots.suggest", {per_day: 2}, root.muat) }
        }
    }
    GridLayout {
        visible: root.siap
        columns: 7; columnSpacing: 6; rowSpacing: 6
        Layout.fillWidth: true
        Repeater { model: ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"]; delegate: Txt { required property string modelData; text: modelData; dim: true; font.pixelSize: 12; Layout.fillWidth: true; Layout.preferredWidth: 1 } }
        Repeater {
            model: 42
            delegate: Rectangle {
                id: sel
                required property int index
                readonly property date tgl: { const d = new Date(root.awal); d.setDate(d.getDate() + index); return d }
                readonly property var isi: root.posts.filter(p => new Date(root.kapan(p)).toDateString() === tgl.toDateString())
                readonly property bool kini: tgl.toDateString() === new Date().toDateString()
                Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.preferredHeight: 104
                radius: Theme.r
                color: root.hari && root.hari.toDateString() === tgl.toDateString() ? Theme.accentSoft : hv.hovered ? Theme.raised : Theme.panel
                border.color: kini ? Theme.accent : Theme.line
                opacity: tgl.getMonth() === root.bulan.getMonth() ? 1 : 0.45
                HoverHandler { id: hv }
                TapHandler { onTapped: root.hari = sel.tgl }
                Column {
                    x: 8; y: 6; width: parent.width - 16; spacing: 3
                    Txt { text: sel.tgl.getDate(); font.pixelSize: 12; bold: sel.kini; dim: !sel.kini }
                    Repeater {
                        model: sel.isi.slice(0, 3)
                        delegate: Txt { required property var modelData; width: parent.width; elide: Text.ElideRight; wrapMode: Text.NoWrap; font.pixelSize: 12
                            color: modelData.status === "failed" ? Theme.bad : modelData.status === "published" ? Theme.ok : modelData.status === "draft" ? Theme.dim : Theme.accent
                            text: { const d = new Date(root.kapan(modelData)); return Theme.pad(d.getHours()) + ":" + Theme.pad(d.getMinutes()) + " " + modelData.title } }
                    }
                    Txt { visible: sel.isi.length > 3; text: "+" + (sel.isi.length - 3) + " lagi"; dim: true; font.pixelSize: 11 }
                }
            }
        }
    }
    Kartu {
        visible: root.siap && !!root.hari
        judul: root.hari ? root.hari.toLocaleDateString(Qt.locale("id_ID"), "dddd, d MMMM") : ""
        readonly property var isi2: root.hari ? root.posts.filter(p => new Date(root.kapan(p)).toDateString() === root.hari.toDateString()) : []
        aksi: [ Btn { text: "Post baru di hari ini"; visible: !!root.hari && root.hari.getTime() + 86400e3 > Date.now(); onClicked: { const d = new Date(root.hari); d.setHours(19, 0, 0, 0); Store.tulis({at: d.toISOString()}) } } ]
        Txt { visible: !parent.parent.isi2.length; text: "Tidak ada post"; dim: true }
        Repeater {
            model: parent.parent.isi2 || []
            delegate: BarisPost { required property var modelData; post: modelData; waktu: root.kapan(modelData); onBerubah: root.muat() }
        }
    }
}
