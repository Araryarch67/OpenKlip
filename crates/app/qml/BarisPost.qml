import QtQuick
import QtQuick.Layouts
import openklip

RowLayout {
    id: root
    property var post
    property string waktu
    property bool yakin: false
    signal berubah()
    Layout.fillWidth: true
    spacing: 10
    function aksi(n) { Store.ask(n, {id: post.id, revision: post.revision, key: Store.kunci()}, () => berubah()) }
    Txt { text: Theme.waktu(root.waktu); dim: true; font.pixelSize: 13; Layout.preferredWidth: 110 }
    ColumnLayout {
        spacing: 2
        Layout.fillWidth: true
        Txt { text: root.post.title || root.post.source_text || ""; Layout.fillWidth: true; elide: Text.ElideRight; wrapMode: Text.NoWrap }
        Txt { text: (root.post.renditions || []).map(r => Theme.nama(r.platform)).join(", ") || "Belum ada tujuan"; dim: true; font.pixelSize: 12 }
        Txt { visible: !!text; color: Theme.warn; font.pixelSize: 12; Layout.fillWidth: true; text: { const r = (root.post.renditions || []).find(r => r.error_message); return r ? Theme.nama(r.platform) + ": " + r.error_message : "" } }
    }
    Pill { text: ({draft: "Draf", scheduled: "Terjadwal", publishing: "Diterbitkan", published: "Terbit", failed: "Gagal", cancelled: "Dibatalkan"})[root.post.status] || root.post.status; kind: dari(root.post.status) }
    Btn { text: "Terbitkan"; visible: root.post.status === "draft" && (root.post.renditions || []).length > 0; onClicked: root.aksi("posts.publish") }
    Btn { text: "Batalkan jadwal"; visible: root.post.status === "scheduled" && !root.post.auto; onClicked: root.aksi("posts.cancel") }
    Btn { text: "Coba lagi"; visible: root.post.status === "failed" && !root.post.auto; onClicked: root.aksi("posts.retry") }
    Btn { text: root.yakin ? "Hapus permanen?" : ""; ikon: "hapus"; tip: "Hapus"; danger: root.yakin; visible: ["draft", "cancelled"].includes(root.post.status); onClicked: if (root.yakin) root.aksi("posts.delete"); else root.yakin = true }
}
