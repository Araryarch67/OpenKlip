import QtQuick
import QtQuick.Window
import openklip

// Title bar sendiri, menggantikan bawaan Windows, KDE, GNOME, dan sejenisnya. Di Windows geser, snap, dan klik
// dua kali diurus Windows sendiri (lihat jendela.rs); di Linux lewat penangan di sini.
Rectangle {
    id: root
    property var jendela
    property bool asli: false      // Windows sudah mengurus geser dan tombol tengah
    property bool atasMax: false   // kursor di tombol tengah, dilaporkan Windows
    property color kiri: Theme.bg  // menyambung warna panel samping
    property int lebarKiri: 0
    readonly property int lebarTombol: 46
    readonly property int tepi: 6
    readonly property bool besar: !!jendela && jendela.visibility === Window.Maximized
    readonly property bool aktif: !!jendela && jendela.active
    implicitHeight: 40
    color: Theme.bg
    Rectangle { width: root.lebarKiri; height: parent.height; color: root.kiri }
    MouseArea {
        anchors.fill: parent; enabled: !root.asli
        onPressed: root.jendela.startSystemMove()
        onDoubleClicked: root.ubahBesar()
    }
    function ubahBesar() { if (besar) jendela.showNormal(); else jendela.showMaximized() }
    Row {
        x: 14; anchors.verticalCenter: parent.verticalCenter; spacing: 9
        opacity: root.aktif ? 1 : 0.6
        Rectangle { width: 22; height: 22; radius: 7; color: Theme.accent; Ikon { anchors.centerIn: parent; name: "gunting"; color: Theme.diAccent; size: 14 } }
        Txt { text: "OpenKlip"; bold: true; font.pixelSize: 14; anchors.verticalCenter: parent.verticalCenter }
    }
    component Tombol: Item {
        id: tb
        property string jenis
        property string nama
        property bool atas: am.containsMouse
        signal dipencet()
        width: root.lebarTombol; height: root.height
        readonly property color tinta: atas && jenis === "tutup" ? Theme.badSoft : atas ? Theme.text : root.aktif ? Theme.dim : Theme.faint
        Rectangle {
            anchors { fill: parent; leftMargin: 3; rightMargin: 3; topMargin: 5; bottomMargin: 5 }
            radius: am.pressed ? 8 : height / 2
            color: !tb.atas ? "transparent" : tb.jenis === "tutup" ? Theme.bad : Theme.hover
            Behavior on color { ColorAnimation { duration: Theme.cepat } }
            Behavior on radius { NumberAnimation { duration: Theme.cepat } }
        }
        Item {
            anchors.centerIn: parent; width: 12; height: 12
            Rectangle { visible: tb.jenis === "kecil"; width: 12; height: 2; radius: 1; y: 5; color: tb.tinta }
            Rectangle { visible: tb.jenis === "besar" && root.besar; x: 3; width: 9; height: 9; radius: 3; color: "transparent"; border { width: 1.5; color: tb.tinta } }
            Rectangle { visible: tb.jenis === "besar"; y: root.besar ? 3 : 0; width: root.besar ? 9 : 12; height: width; radius: 3; color: root.besar ? tb.atas ? Theme.hover : Theme.bg : "transparent"; border { width: 1.5; color: tb.tinta } }
            Ikon { visible: tb.jenis === "tutup"; anchors.centerIn: parent; name: "tutup"; size: 17; color: tb.tinta }
        }
        MouseArea { id: am; anchors.fill: parent; hoverEnabled: true; onClicked: tb.dipencet() }
        Accessible.role: Accessible.Button
        Accessible.name: nama
        Accessible.onPressAction: dipencet()
    }
    Row {
        anchors { right: parent.right; rightMargin: root.tepi }
        Tombol { jenis: "kecil"; nama: "Kecilkan"; onDipencet: root.jendela.showMinimized() }
        Tombol { id: tg; jenis: "besar"; nama: root.besar ? "Kembalikan ukuran" : "Maksimalkan"; onDipencet: root.ubahBesar(); Binding on atas { when: root.asli; value: root.atasMax } }
        Tombol { jenis: "tutup"; nama: "Tutup"; onDipencet: root.jendela.close() }
    }
}
