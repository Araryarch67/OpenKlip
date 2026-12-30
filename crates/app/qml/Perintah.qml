import QtQuick
import QtQuick.Layouts
import openklip

// Daftar yang harus dipencet di halaman lain, berurutan. Baris diklik kalau sudah, lalu baris berikutnya menyala.
ColumnLayout {
    id: root
    property var isi: [] // [{t: penjelasan, k: tulisan di tombolnya}]
    property int sampai: 0
    onIsiChanged: sampai = 0
    spacing: 4
    Layout.fillWidth: true
    Repeater {
        model: root.isi.length
        delegate: Rectangle {
            id: br
            required property int index
            readonly property var d: root.isi[index] || ({})
            readonly property bool beres: index < root.sampai
            readonly property bool kini: index === root.sampai
            Layout.fillWidth: true
            implicitHeight: rl.implicitHeight + 20
            radius: Theme.r
            color: kini ? Theme.accentSoft : hv.hovered ? Theme.hover : "transparent"
            opacity: beres ? 0.55 : 1
            Accessible.role: Accessible.CheckBox
            Accessible.name: (d.t || "") + " " + (d.k || "")
            Accessible.checked: beres
            HoverHandler { id: hv; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.sampai = br.beres ? br.index : br.index + 1 }
            RowLayout {
                id: rl
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 12; rightMargin: 12 }
                spacing: 12
                Rectangle {
                    Layout.preferredWidth: 26; Layout.preferredHeight: 26; radius: 13
                    color: br.beres ? Theme.ok : br.kini ? Theme.accent : Theme.raised
                    Ikon { visible: br.beres; anchors.centerIn: parent; name: "cek"; size: 15; color: Theme.diOk }
                    Text { visible: !br.beres; anchors.centerIn: parent; text: br.index + 1; font.pixelSize: 13; font.weight: Font.Bold; color: br.kini ? Theme.diAccent : Theme.dim }
                }
                Flow {
                    Layout.fillWidth: true; spacing: 8
                    Txt { text: br.d.t || ""; font.pixelSize: 15; height: Math.max(28, implicitHeight); width: Math.min(implicitWidth, parent.width); verticalAlignment: Text.AlignVCenter }
                    // Ditulis persis seperti di halamannya, supaya gampang dicocokkan.
                    Rectangle {
                        visible: !!br.d.k; width: tk.implicitWidth + 22; height: 28; radius: 6; color: "#f4efea"
                        Text { id: tk; anchors.centerIn: parent; text: br.d.k || ""; font.pixelSize: 14; font.weight: Font.DemiBold; color: "#17130f" }
                    }
                }
            }
        }
    }
    Txt { visible: root.isi.length > 1; text: "Klik barisnya kalau sudah, supaya tidak lupa sampai mana."; dim: true; font.pixelSize: 12; Layout.leftMargin: 12 }
}
