import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Ide"
    info: "Catat dulu, kembangkan nanti jadi post atau animasi"
    property var items: []
    property var ubah: null
    readonly property bool siap: Store.openpost.connected && !!Store.settings.openpost_workspace_id
    function muat() { if (siap) Store.ask("ideas.list", {limit: 100}, r => items = r.items || []) }
    onVisibleChanged: if (visible) muat()
    onSiapChanged: muat()
    Component.onCompleted: muat()
    Terkunci {}
    Kartu {
        visible: root.siap
        Isian { id: isi; multi: true; tinggi: 80; placeholder: "Ide baru" }
        Row {
            spacing: 8
            Btn { text: root.ubah ? "Simpan perubahan" : "Simpan ide"; primary: true; enabled: isi.text.trim(); onClicked: Store.ask("ideas.save", Object.assign({}, root.ubah || {}, {text: isi.text, key: Store.kunci()}), () => { isi.text = ""; root.ubah = null; root.muat() }) }
            Btn { text: "Batal"; visible: !!root.ubah; onClicked: { root.ubah = null; isi.text = "" } }
        }
    }
    Kosong { visible: root.siap && !root.items.length; ikon: "lampu"; judul: "Belum ada ide" }
    Repeater {
        model: root.items
        delegate: Kartu {
            id: ik
            required property var modelData
            property bool yakin: false
            Txt { text: modelData.text; Layout.fillWidth: true }
            RowLayout {
                spacing: 8
                Txt { text: Theme.waktu(modelData.updated_at); dim: true; font.pixelSize: 12; Layout.fillWidth: true }
                Btn { text: "Jadikan post"; onClicked: Store.tulis({text: modelData.draft_text || modelData.text}) }
                Btn { text: "Jadikan animasi"; onClicked: { Store.draft = {idea: modelData.text}; Store.page = "Animasi" } }
                Btn { ikon: "pena"; tip: "Ubah"; onClicked: { root.ubah = modelData; isi.text = modelData.text; root.contentY = 0 } }
                Btn { ikon: "hapus"; tip: "Hapus"; text: ik.yakin ? "Hapus permanen?" : ""; danger: ik.yakin; onClicked: if (ik.yakin) Store.ask("ideas.delete", {id: modelData.id, revision: modelData.revision}, root.muat); else ik.yakin = true }
            }
        }
    }
}
