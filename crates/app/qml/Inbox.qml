import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import openklip

Item {
    id: root
    property string tab: "komentar"
    property var items: []
    property string lanjut
    property var pilih: null
    property var thread: []
    property bool baruSaja: false
    property bool belum: false
    property string arsip: ""
    readonly property bool siap: Store.medsosSiap
    readonly property bool dm: tab === "pesan"
    function muat(tambah) {
        if (!siap) return
        const t = tab
        Store.ask(dm ? "inbox.messages" : "inbox.comments", {search: cari.text, unread_only: belum, archived: arsip === "arsip", limit: 50, cursor: tambah ? lanjut : ""}, r => {
            if (t !== tab) return
            items = tambah ? items.concat(r.items || []) : r.items || []; lanjut = r.next_cursor || ""
        })
    }
    function bukaItem(i) {
        pilih = i; thread = []
        if (dm) Store.ask("inbox.thread", {id: i.id}, r => { if (pilih && pilih.id === i.id) thread = (r.items || []).slice().sort((a, b) => a.created_at < b.created_at ? -1 : 1) })
        if (dm ? i.unread_count > 0 : !i.read_at) Store.ask("inbox.state", {id: i.id, message: dm, read: true}, () => muat())
    }
    onTabChanged: { pilih = null; items = []; muat() }
    onVisibleChanged: if (visible) muat()
    Component.onCompleted: muat()
    Timer { interval: 60000; repeat: true; running: root.visible && root.siap; onTriggered: root.muat() }

    Terkunci { anchors.centerIn: parent; width: parent.width }
    RowLayout {
        anchors.fill: parent
        visible: root.siap
        spacing: 0
        ColumnLayout {
            Layout.preferredWidth: 380; Layout.maximumWidth: 380; Layout.margins: 20
            spacing: 12
            RowLayout {
                Txt { text: "Inbox"; bold: true; font.pixelSize: 23; Layout.fillWidth: true }
                Btn { ikon: "segar"; tip: "Ambil yang terbaru"; onClicked: if (Store.sendiri) root.muat(); else Store.ask("inbox.refresh", {}, () => { Store.toast = {kind: "ok", text: "Sedang mengambil komentar dan pesan terbaru"}; tm.start() }) }
                Timer { id: tm; interval: 6000; onTriggered: root.muat() }
            }
            Txt { visible: Store.sendiri; Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Komentar terbaru di channel YouTube-mu. Membalasnya di YouTube." }
            Row {
                visible: !Store.sendiri
                spacing: 8
                Grup {
                Btn { text: "Komentar"; on: !root.dm; onClicked: root.tab = "komentar" }
                Btn { text: "Pesan"; on: root.dm; onClicked: root.tab = "pesan" } }
                Grup {
                Btn { text: "Belum dibaca"; on: root.belum; onClicked: { root.belum = !root.belum; root.muat() } }
                Btn { text: "Arsip"; on: root.arsip === "arsip"; onClicked: { root.arsip = root.arsip ? "" : "arsip"; root.muat() } } }
            }
            Isian { id: cari; placeholder: "Cari"; onSelesai: root.muat() }
            ListView {
                Layout.fillWidth: true; Layout.fillHeight: true
                clip: true; spacing: 4
                model: root.items
                ScrollBar.vertical: ScrollBar {}
                footer: Btn { visible: !!root.lanjut; text: "Muat lebih banyak"; onClicked: root.muat(true) }
                Kosong { anchors.centerIn: parent; width: parent.width; visible: !root.items.length; judul: root.dm ? "Tidak ada pesan" : "Tidak ada komentar"; isi: Store.sendiri ? Store.accounts.some(a => a.platform === "youtube") ? "Yang baru muncul di sini." : "Sambungkan YouTube dulu di Pengaturan." : "Yang baru muncul di sini setelah OpenPost mengambilnya dari tiap platform." }
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool baru: root.dm ? modelData.unread_count > 0 : !modelData.read_at && !modelData.is_ours
                    width: ListView.view.width; height: ic.implicitHeight + 18; radius: 8
                    color: root.pilih && root.pilih.id === modelData.id ? Theme.accentSoft : hv.hovered ? Theme.hover : Theme.panel
                    HoverHandler { id: hv; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.bukaItem(modelData) }
                    ColumnLayout {
                        id: ic; x: 12; y: 9; width: parent.width - 24; spacing: 3
                        RowLayout {
                            Rectangle { visible: parent.parent.parent.baru; width: 8; height: 8; radius: 4; color: Theme.accent }
                            Txt { text: (root.dm ? modelData.counterpart_name || modelData.counterpart_handle : modelData.author_name || modelData.author_handle) || "Tanpa nama"; bold: true; font.pixelSize: 13; Layout.fillWidth: true; elide: Text.ElideRight; wrapMode: Text.NoWrap }
                            Txt { text: Theme.nama(modelData.platform); dim: true; font.pixelSize: 12 }
                        }
                        Txt { text: root.dm ? modelData.last_message_preview : modelData.body; dim: true; font.pixelSize: 13; Layout.fillWidth: true; maximumLineCount: 2; elide: Text.ElideRight }
                    }
                }
            }
        }
        Rectangle { Layout.fillHeight: true; width: 1; color: Theme.line }
        ColumnLayout {
            Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 24
            spacing: 14
            Kosong { visible: !root.pilih; Layout.fillHeight: true; judul: Store.sendiri ? "Pilih komentar" : "Pilih percakapan"; isi: Store.sendiri ? "Pilih komentar untuk membacanya di sini." : "Baca dan balas komentar serta pesan dari semua akun di satu tempat." }
            RowLayout {
                visible: !!root.pilih
                Txt { Layout.fillWidth: true; bold: true; font.pixelSize: 17; text: root.pilih ? (root.dm ? root.pilih.counterpart_name || root.pilih.counterpart_handle : root.pilih.author_name || root.pilih.author_handle) || "" : "" }
                Btn { text: Store.sendiri ? "Balas di YouTube" : "Lihat post"; ikon: "tautan"; visible: !!root.pilih && /^https:\/\//.test(root.pilih.provider_post_url || ""); onClicked: Store.web(root.pilih.provider_post_url) }
                Btn { ikon: "hati"; tip: root.pilih && root.pilih.liked ? "Batal suka" : "Suka"; on: !!root.pilih && !!root.pilih.liked; visible: !!root.pilih && !root.dm && !!(root.pilih.can_like || root.pilih.can_unlike)
                    onClicked: Store.ask("inbox.action", {id: root.pilih.id, action: root.pilih.liked ? "unlike" : "like", key: Store.kunci()}, () => root.muat()) }
                Btn { text: "Sembunyikan"; visible: !!root.pilih && !root.dm && root.pilih.can_hide && !root.pilih.hidden; onClicked: Store.ask("inbox.action", {id: root.pilih.id, action: "hide", key: Store.kunci()}, () => root.muat()) }
                Btn { text: root.arsip ? "Keluarkan dari arsip" : "Arsipkan"; visible: !!root.pilih && !Store.sendiri; onClicked: Store.ask("inbox.state", {id: root.pilih.id, message: root.dm, archived: !root.arsip}, () => { root.pilih = null; root.muat() }) }
            }
            Txt { visible: !!root.pilih && !root.dm && !!text; dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: root.pilih && root.pilih.publication_title ? "Di post: " + root.pilih.publication_title : "" }
            Kartu { visible: !!root.pilih && !root.dm; Txt { text: root.pilih && root.pilih.body || ""; Layout.fillWidth: true } }
            ListView {
                visible: !!root.pilih && root.dm
                Layout.fillWidth: true; Layout.fillHeight: true
                clip: true; spacing: 8; model: root.thread
                onCountChanged: positionViewAtEnd()
                delegate: Item {
                    required property var modelData
                    readonly property bool kita: modelData.direction !== "inbound"
                    width: ListView.view.width; height: gel.height
                    Rectangle {
                        id: gel
                        anchors.right: parent.kita ? parent.right : undefined
                        width: Math.min(bt.implicitWidth + 24, parent.width * 0.7); height: bt.height + 18; radius: 12
                        color: parent.kita ? Theme.accentSoft : Theme.panel
                        Txt { id: bt; x: 12; y: 9; width: parent.width - 24; text: modelData.body + (modelData.error_message ? "\nGagal terkirim: " + modelData.error_message : "") }
                    }
                }
            }
            Item { Layout.fillHeight: true; visible: !!root.pilih && !root.dm }
            RowLayout {
                visible: !!root.pilih && (root.dm || !!root.pilih.can_reply)
                spacing: 8
                Isian { id: balas; placeholder: "Tulis balasan"; multi: true; tinggi: 74 }
                Btn { text: "Kirim"; primary: true; enabled: balas.text.trim(); property bool sibuk: false
                    onClicked: { const i = root.pilih, a = {id: i.id, text: balas.text, key: Store.kunci(), action: "reply"}; balas.text = ""
                        Store.ask(root.dm ? "inbox.send" : "inbox.action", a, () => { Store.toast = {kind: "ok", text: "Balasan dikirim"}; if (root.dm) root.bukaItem(i); else root.muat() }, e => { balas.text = a.text; Store.gagal(e) }) } }
            }
        }
    }
}
