import QtQuick
import QtQuick.Controls.Basic
import openklip

// Tombol M3. Tingginya selalu sama; `kecil` hanya untuk bilah alat editor. Aksi utama dibedakan dengan warna, bukan ukuran.
Button {
    id: root
    property bool primary: false
    property bool danger: false
    property bool flat2: false
    property bool on: false
    property bool kecil: false
    // Diisi oleh Grup: 1 = menempel di kiri, 2 = menempel di kanan. -1 berarti tombol biasa.
    property int sisi: -1
    property string ikon
    property string tip
    hoverEnabled: true
    // Klik tidak mengambil fokus, jadi Spasi di editor tetap memutar video.
    focusPolicy: Qt.TabFocus
    font { family: Theme.font; pixelSize: kecil ? 13 : 14; weight: Font.DemiBold }
    implicitHeight: kecil ? Theme.tinggiKecil : Theme.tinggi
    implicitWidth: Math.max(implicitHeight, contentItem.implicitWidth + leftPadding + rightPadding)
    topPadding: 0; bottomPadding: 0
    leftPadding: text ? (kecil ? 12 : sisi >= 0 ? 14 : 18) : 0
    rightPadding: leftPadding
    opacity: enabled ? 1 : 0.4
    readonly property color fg: primary ? (danger ? Theme.badSoft : Theme.diAccent) : danger ? Theme.bad : on && sisi >= 0 ? Theme.diAccent : on ? Theme.diSoft : Theme.text
    background: Rectangle {
        // Di dalam grup, ujung yang menempel bersudut kecil dan yang terpilih membulat penuh.
        // Yang dianimasikan perbandingannya, supaya tombol yang baru muncul langsung bulat.
        readonly property real kecil: root.down ? Theme.r : 8
        property real kiri: root.down || (root.sisi > 0 && root.sisi & 1 && !root.on) ? 0 : 1
        property real kanan: root.down || (root.sisi > 0 && root.sisi & 2 && !root.on) ? 0 : 1
        readonly property real rKiri: kecil + (height / 2 - kecil) * kiri
        readonly property real rKanan: kecil + (height / 2 - kecil) * kanan
        Behavior on kiri { NumberAnimation { duration: Theme.cepat; easing.type: Easing.OutCubic } }
        Behavior on kanan { NumberAnimation { duration: Theme.cepat; easing.type: Easing.OutCubic } }
        topLeftRadius: rKiri; bottomLeftRadius: rKiri; topRightRadius: rKanan; bottomRightRadius: rKanan
        color: root.primary && root.danger ? (root.hovered ? Qt.lighter(Theme.bad, 1.08) : Theme.bad) : root.primary ? (root.hovered ? Theme.accentHover : Theme.accent) : root.on ? (root.sisi < 0 ? Theme.accentSoft : root.hovered ? Theme.accentHover : Theme.accent) : root.hovered ? Theme.hover : root.flat2 ? "transparent" : Theme.raised
        Behavior on color { ColorAnimation { duration: Theme.cepat } }
        border { width: root.visualFocus ? 2 : 0; color: root.primary ? Theme.text : Theme.accent }
    }
    contentItem: Item {
      // Dihitung dari tulisan utuh, bukan yang sudah dipotong.
      implicitWidth: tls.implicitWidth * (root.text ? 1 : 0) + (root.ikon ? (root.kecil ? 16 : 18) + (root.text ? baris.spacing : 0) : 0); implicitHeight: baris.implicitHeight
      Row {
        id: baris
        // Tombol yang dilebarkan menaruh tulisannya di tengah; yang datar dipakai sebagai daftar, jadi tetap rata kiri.
        x: root.flat2 && root.text ? 0 : Math.max(0, (parent.width - width) / 2); y: (parent.height - height) / 2
        spacing: 8
        Ikon { visible: root.ikon; name: root.ikon; penuh: root.on; color: root.fg; size: root.kecil ? 16 : 18; anchors.verticalCenter: parent.verticalCenter }
        Text { id: tls; visible: root.text; text: root.text; color: root.fg; font: root.font; elide: Text.ElideRight; width: Math.min(implicitWidth, Math.max(0, root.availableWidth - (root.ikon ? root.kecil ? 24 : 26 : 0))); anchors.verticalCenter: parent.verticalCenter }
      }
    }
    HoverHandler { cursorShape: Qt.PointingHandCursor }
    Accessible.name: text || tip
    ToolTip.text: tip
    ToolTip.visible: tip && hovered
    ToolTip.delay: 500
}
