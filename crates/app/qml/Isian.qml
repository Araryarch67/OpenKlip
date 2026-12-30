import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import openklip

// Kolom isian berlabel; `multi` untuk teks panjang.
ColumnLayout {
    id: root
    property string label
    property string bantu
    property string placeholder
    property bool multi: false
    property bool rahasia: false
    property int tinggi: 90
    property string text
    property alias pilihan: pick.data
    signal selesai(string isi)
    signal ubah(string isi)
    spacing: 5
    Layout.fillWidth: true
    onTextChanged: { const f = multi ? area : field; if (f.text !== text) f.text = text }
    Txt { visible: root.label; text: root.label; font.pixelSize: 13; dim: true }
    RowLayout {
        Layout.fillWidth: true
        spacing: 8
        TextField {
            id: field
            visible: !root.multi
            Layout.fillWidth: true
            color: Theme.text; placeholderText: root.placeholder; placeholderTextColor: Theme.faint
            font.family: Theme.font; font.pixelSize: 14; selectByMouse: true; padding: 0; leftPadding: 14; rightPadding: 14; implicitHeight: Theme.tinggi; verticalAlignment: TextInput.AlignVCenter
            echoMode: root.rahasia ? TextInput.Password : TextInput.Normal
            Accessible.name: root.label
            selectionColor: Theme.accent
            background: Rectangle { color: Theme.bg; radius: Theme.r; border { width: field.activeFocus ? 2 : 1; color: field.activeFocus ? Theme.accent : Theme.line } }
            onTextEdited: { root.text = text; root.ubah(text) }
            onEditingFinished: root.selesai(text)
        }
        ScrollView {
            visible: root.multi
            Layout.fillWidth: true
            Layout.preferredHeight: root.tinggi
            TextArea {
                id: area
                color: Theme.text; placeholderText: root.placeholder; placeholderTextColor: Theme.faint
                font.pixelSize: 14; font.family: Theme.font; wrapMode: TextArea.Wrap; selectByMouse: true; padding: 12
                Accessible.name: root.label
                selectionColor: Theme.accent
                background: Rectangle { color: Theme.bg; radius: Theme.r; border { width: area.activeFocus ? 2 : 1; color: area.activeFocus ? Theme.accent : Theme.line } }
                onTextChanged: if (activeFocus && text !== root.text) { root.text = text; root.ubah(text) }
                onEditingFinished: root.selesai(text)
            }
        }
        Row { id: pick; spacing: 6; visible: children.length > 0 }
    }
    Txt { visible: root.bantu; text: root.bantu; dim: true; font.pixelSize: 12; Layout.fillWidth: true }
}
