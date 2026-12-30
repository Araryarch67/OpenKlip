import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Pustaka"
    info: Store.sendiri ? "Foto dan video yang sering dipakai di post" : "Media, link pendek, dan pemberitahuan dari OpenPost"
    lebar: 1000
    aksi: Btn { visible: root.siap && !Store.sendiri; text: "Buka OpenPost"; tip: "Untuk fitur OpenPost yang belum ada di sini"; onClicked: Qt.openUrlExternally(Store.settings.openpost_url) }
    property string tab: "Media"
    property var daftar: []
    property int total: 0
    readonly property bool siap: Store.medsosSiap
    function muat() {
        if (!siap) return
        const t = tab, n = ({Media: "media.list", Tautan: "links.list", Pemberitahuan: "notifications.list"})[t]
        Store.ask(n, {limit: 50, search: t === "Media" ? cari.text : ""}, r => { if (t !== tab) return; daftar = r.media || r.links || r.items || []; total = r.total || r.unread_count || 0 })
    }
    onTabChanged: { daftar = []; muat() }
    onVisibleChanged: if (visible) muat()
    onSiapChanged: muat()
    Component.onCompleted: muat()
    function besar(b) { return b > 1048576 ? (b / 1048576).toFixed(1).replace(".", ",") + " MB" : Math.ceil(b / 1024) + " KB" }
    PilihBerkas { id: fd; jenis: "media"; onDipilih: p => { unggah.enabled = false; Store.ask("media.upload", {path: p, key: Store.kunci()}, () => { unggah.enabled = true; Store.toast = {kind: "ok", text: "Media terunggah"}; root.muat() }, e => { unggah.enabled = true; Store.gagal(e) }) } }
    Terkunci {}
    RowLayout {
        visible: root.siap; spacing: 6
        Repeater { model: Store.sendiri ? [] : ["Media", "Link", "Pemberitahuan"]; delegate: Btn { required property string modelData; text: modelData; on: root.tab === modelData; onClicked: root.tab = modelData } }
        Item { Layout.fillWidth: true }
        Isian { id: cari; visible: root.tab === "Media"; placeholder: "Cari media"; Layout.preferredWidth: 220; Layout.fillWidth: false; onSelesai: root.muat() }
        Btn { id: unggah; visible: root.tab === "Media"; text: enabled ? "Unggah" : "Mengunggah…"; ikon: "unggah"; primary: true; onClicked: fd.open() }
        Btn { visible: root.tab === "Pemberitahuan" && root.total > 0; text: "Tandai semua dibaca"; onClicked: Store.ask("notifications.read", {}, root.muat) }
    }
    Kartu {
        visible: root.siap && root.tab === "Link"
        judul: "Link baru"; info: "Klik ke link ini dihitung"
        RowLayout {
            spacing: 8
            Isian { id: tuju; placeholder: "https://"; Layout.fillWidth: true }
            Isian { id: nama; placeholder: "Nama (boleh kosong)"; Layout.preferredWidth: 220; Layout.fillWidth: false }
            Btn { text: "Buat"; primary: true; enabled: tuju.text.trim(); onClicked: Store.ask("links.create", {url: tuju.text.trim(), title: nama.text, key: Store.kunci()}, () => { tuju.text = nama.text = ""; root.muat() }) }
        }
    }
    Kosong { visible: root.siap && !root.daftar.length; ikon: root.tab === "Link" ? "tautan" : root.tab === "Media" ? "gambar" : "kotak"; judul: root.tab === "Media" ? "Belum ada media" : root.tab === "Link" ? "Belum ada link" : "Tidak ada pemberitahuan" }
    TextEdit { id: papan; visible: false }
    Repeater {
        model: root.daftar
        delegate: Kartu {
            id: k
            required property var modelData
            property bool yakin: false
            readonly property var m: modelData
            RowLayout {
                spacing: 10
                Ikon { name: root.tab === "Link" ? "tautan" : root.tab === "Media" ? (/^video/.test(k.m.mime_type) ? "klip" : /^audio/.test(k.m.mime_type) ? "suara" : "gambar") : "kotak"; color: Theme.dim }
                ColumnLayout {
                    Layout.fillWidth: true; spacing: 2
                    Txt { Layout.fillWidth: true; elide: Text.ElideRight; wrapMode: Text.NoWrap; bold: root.tab === "Pemberitahuan" && !k.m.read_at; text: k.m.original_filename || k.m.title || k.m.destination || "" }
                    Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 12
                        text: root.tab === "Media" ? [k.m.width ? k.m.width + " × " + k.m.height : "", root.besar(k.m.size || 0), Store.sendiri ? "" : k.m.usage_count ? "dipakai " + k.m.usage_count + " kali" : "belum dipakai"].filter(x => x).join(", ")
                            : root.tab === "Link" ? k.m.short_url + "  ke  " + k.m.destination : (k.m.body || "") + "  " + Theme.waktu(k.m.created_at) }
                }
                Txt { visible: root.tab === "Link"; text: Theme.angka(k.m.clicks || 0) + " klik" }
                Btn { visible: root.tab === "Link"; text: "Salin"; onClicked: { papan.text = k.m.short_url; papan.selectAll(); papan.copy(); Store.toast = {kind: "ok", text: "Link disalin"} } }
                Btn { visible: root.tab === "Media" && /^(image|video)/.test(k.m.mime_type || ""); text: "Pakai di post"; onClicked: Store.tulis({media: [{id: k.m.id, video: /^video/.test(k.m.mime_type), name: k.m.original_filename}]}) }
                Btn { visible: root.tab === "Media" && !!k.m.can_delete; ikon: "hapus"; tip: "Hapus"; danger: k.yakin; text: k.yakin ? Store.sendiri ? "Hapus dari pustaka?" : "Hapus dari OpenPost?" : ""; onClicked: if (k.yakin) Store.ask("media.delete", {id: k.m.id}, root.muat); else k.yakin = true }
            }
        }
    }
}
