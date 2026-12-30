import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Publikasi"
    info: "Tiap tujuan berjalan sendiri. Yang gagal tidak menahan yang lain."
    readonly property var daftar: Store.clips.concat(Store.posts).filter(c => c.publications.length).sort((a, b) => a.created_at < b.created_at ? 1 : -1)
    Kosong { visible: !root.daftar.length; ikon: "kirim"; judul: "Belum ada yang diposting"; isi: "Tekan Posting pada klip yang siap, atau nyalakan posting otomatis di Pengaturan."; tombol: "Lihat klip"; onKlik: Store.page = "Klip" }
    Repeater {
        model: root.daftar
        delegate: Kartu {
            required property var modelData
            judul: modelData.title || "Tanpa judul"
            info: Theme.waktu(modelData.created_at)
            Repeater {
                model: modelData.publications
                delegate: ColumnLayout {
                    id: pd
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: 4
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12
                        Txt { text: pd.modelData.platform_label; Layout.preferredWidth: 150 }
                        Pill { text: pd.modelData.label; kind: dari(pd.modelData.status) }
                        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13
                            text: pd.modelData.retry_at && pd.modelData.status !== "published" ? "Dicoba lagi " + Theme.waktu(pd.modelData.retry_at) : pd.modelData.confirmed_at ? "Terbit " + Theme.waktu(pd.modelData.confirmed_at) + (pd.modelData.views !== null ? ", " + Theme.angka(pd.modelData.views) + " tayangan" : "") : "" }
                        Btn { text: "Buka"; visible: !!pd.modelData.post_url; ikon: "tautan"; onClicked: if (/^https:\/\//.test(pd.modelData.post_url)) Qt.openUrlExternally(pd.modelData.post_url) }
                        Btn { text: "Coba lagi"; visible: ["failed", "needs_check", "waiting_quota", "retry_scheduled"].includes(pd.modelData.status); onClicked: Store.call("publication.retry", {id: String(pd.modelData.id)}) }
                    }
                    Txt { visible: !!pd.modelData.last_error && pd.modelData.status !== "published"; text: pd.modelData.last_error || ""; color: Theme.warn; font.pixelSize: 13; Layout.fillWidth: true; Layout.leftMargin: 162 }
                }
            }
        }
    }
}
