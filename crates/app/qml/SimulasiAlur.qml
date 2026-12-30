import QtQuick
import QtQuick.Layouts
import openklip

// Panggung kecil yang memperagakan apa yang sedang dikerjakan. Satu penggerak `f` (0 sampai 1) dipakai semua adegan supaya ringan.
Item {
    id: root
    property string langkah: "mulai"
    property bool gerak: true
    property string judul
    property string sisa
    property real f: 0
    readonly property var channel: (Store.settings.channels || []).filter(c => c.enabled).slice(0, 6).map(c => c.name)
    implicitHeight: 190
    NumberAnimation on f { from: 0; to: 1; duration: 3200; loops: Animation.Infinite; running: root.gerak && root.visible }
    onLangkahChanged: muncul.restart()
    // Bagian ke-`a` sampai `b` dari putaran, sebagai 0 sampai 1.
    function r(a, b) { const t = Math.max(0, Math.min(1, (f - a) / (b - a))); return t * t * (3 - 2 * t) }
    ParallelAnimation { id: muncul
        NumberAnimation { target: adegan; property: "opacity"; from: 0; to: 1; duration: 260 }
        NumberAnimation { target: adegan; property: "geserX"; from: 28; to: 0; duration: 320; easing.type: Easing.OutCubic } }

    component Balok: Rectangle { radius: height / 2; color: Theme.hover }
    component Centang: Bunga { id: ct; property bool ya; width: 22; height: 22; color: Theme.ok; scale: ya ? 1 : 0
        Behavior on scale { NumberAnimation { duration: 180; easing.type: Easing.OutBack } }
        Ikon { anchors.centerIn: parent; name: "cek"; size: 12; color: Theme.diOk } }

    Item {
        id: adegan
        property real geserX: 0
        width: 340; height: 180
        anchors { centerIn: parent; horizontalCenterOffset: geserX }
        scale: Math.min(1.25, root.width / 360, root.height / 186)
        Loader { anchors.fill: parent; sourceComponent: ({mulai: mulai, pindai: pindai, pilih: pilih, momen: momen, unduh: unduh, teks: teks, sunting: sunting, cek: periksa, posting: posting, riset: riset, selesai: selesai})[root.langkah] || mulai }
    }

    Component { id: mulai; Item {
        Repeater { model: 3; Bunga { required property int index; readonly property real t: (root.f + index / 3) % 1; anchors.centerIn: parent; width: 60 + t * 120; height: width; color: "transparent"; opacity: 1 - t; garis: 2; warnaGaris: Theme.accent } }
        Bunga { anchors.centerIn: parent; width: 76; height: 76; putar: true; scale: 1 + 0.06 * Math.sin(root.f * 6.28); Ikon { anchors.centerIn: parent; anchors.horizontalCenterOffset: 2; name: "main"; size: 28; color: Theme.diAccent } }
    } }

    Component { id: pindai; Item {
        id: sp
        readonly property var l: root.channel.length ? root.channel : ["Channel 1", "Channel 2", "Channel 3"]
        readonly property real pos: root.f * (l.length + 0.6)
        Grid { anchors.centerIn: parent; columns: sp.l.length > 3 ? 3 : sp.l.length; columnSpacing: 26; rowSpacing: 14
            Repeater { model: sp.l.length; delegate: Item { id: ch; required property int index
                readonly property bool kini: Math.floor(sp.pos) === index; width: 84; height: 76
                Bunga { id: av; anchors.horizontalCenter: parent.horizontalCenter; width: 52; height: 52; kelopak: 5 + ch.index % 3; putar: ch.kini; color: ch.kini ? Theme.accent : sp.pos > ch.index ? Theme.accentSoft : Theme.raised
                    Txt { anchors.centerIn: parent; text: sp.l[ch.index].charAt(0).toUpperCase(); bold: true; font.pixelSize: 19; color: ch.kini ? Theme.diAccent : Theme.text } }
                Centang { ya: sp.pos > ch.index + 1; anchors { right: av.right; bottom: av.bottom; margins: -4 } }
                Txt { y: 56; width: parent.width; horizontalAlignment: Text.AlignHCenter; text: sp.l[ch.index]; font.pixelSize: 11; dim: true; elide: Text.ElideRight; wrapMode: Text.NoWrap }
            } } }
    } }

    Component { id: pilih; Item {
        id: sl
        // Yang sudah dipakai dicoret dan minggir, satu yang cocok maju.
        Repeater { model: 4; delegate: Rectangle { id: kr; required property int index
            readonly property bool cocok: index === 2; readonly property real t: root.r(0.15 + index * 0.15, 0.3 + index * 0.15)
            width: 250; height: 36; radius: 12; x: 45 + (cocok ? 0 : t * 46); y: 8 + index * 42; opacity: cocok ? 1 : 1 - t * 0.72
            color: cocok && t > 0.5 ? Theme.accentSoft : Theme.raised; border { width: cocok && t > 0.5 ? 2 : 0; color: Theme.accent }
            Rectangle { x: 7; y: 6; width: 40; height: 24; radius: 6; color: Theme.hover; Ikon { anchors.centerIn: parent; name: "main"; size: 11; color: Theme.dim } }
            Balok { x: 56; y: 9; width: [120, 146, 132, 104][kr.index]; height: 7 }
            Balok { x: 56; y: 21; width: [70, 54, 88, 62][kr.index]; height: 6; opacity: 0.6 }
            Ikon { anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter } name: kr.cocok ? "cek" : "tutup"; size: 16; color: kr.cocok ? Theme.ok : Theme.bad; opacity: kr.t }
        } }
    } }

    Component { id: momen; Item {
        id: mm
        readonly property real pos: 0.5 - 0.5 * Math.cos(root.f * 6.28)
        Row { x: 10; y: 22; spacing: 3; height: 76
            Repeater { model: 46; delegate: Rectangle { required property int index
                readonly property real puncak: Math.exp(-Math.pow((index - 29) / 5, 2)); readonly property bool kena: Math.abs(index / 46 - mm.pos) < 0.1
                width: 4; radius: 2; height: 10 + 18 * Math.abs(Math.sin(index * 1.7)) + 44 * puncak; anchors.verticalCenter: parent.verticalCenter
                color: puncak > 0.35 ? Theme.accent : kena ? Theme.text : Theme.hover } } }
        Rectangle { x: 10 + mm.pos * 280; y: 12; width: 44; height: 96; radius: 10; color: Qt.alpha(Theme.accent, 0.14); border { width: 2; color: Theme.accent } }
        Rectangle { x: 60; y: 122; width: 220; height: 46; radius: 14; color: Theme.raised
            Row { anchors.centerIn: parent; spacing: 6; Repeater { model: ["Awal", "Aksi", "Akhir", "Reaksi"]; delegate: Txt { required property string modelData; required property int index; text: modelData; font.pixelSize: 12; bold: true; color: root.f * 4.4 > index ? Theme.accent : Theme.faint } } } }
    } }

    Component { id: unduh; Item {
        Balok { x: 20; y: 28; width: 300; height: 18 }
        // Hanya potongan momennya yang turun.
        Rectangle { x: 190; y: 28; width: 54; height: 18; radius: 5; color: "transparent"; border { width: 2; color: Theme.accent } }
        Rectangle { x: 190 - root.r(0.1, 0.55) * 47; y: 28 + root.r(0.1, 0.55) * 82; width: 54; height: 18; radius: 5; color: Theme.accent }
        Rectangle { x: 120; y: 104; width: 100; height: 40; radius: 12; color: "transparent"; border { width: 2; color: Theme.line } }
        Balok { x: 70; y: 160; width: 200; height: 8; Rectangle { height: 8; radius: 4; width: 200 * root.r(0.1, 0.9); color: Theme.accent } }
    } }

    Component { id: teks; Item {
        id: tk
        readonly property string contoh: "Akhirnya menang juga lawan bos terakhir!"
        Rectangle { x: 20; y: 30; width: 300; height: 52; radius: 14; color: Theme.raised; border { width: 2; color: Theme.accent }
            Txt { x: 14; anchors.verticalCenter: parent.verticalCenter; font.pixelSize: 13; bold: true; wrapMode: Text.NoWrap; text: tk.contoh.slice(0, Math.floor(root.r(0, 0.55) * tk.contoh.length)) + (Math.floor(root.f * 12) % 2 ? "|" : "") } }
        Row { x: 20; y: 100; spacing: 8; Repeater { model: ["#gaming", "#momenseru", "#shorts"]; delegate: Rectangle { required property string modelData; required property int index
            width: tg.implicitWidth + 22; height: 30; radius: 8; color: Theme.accentSoft; scale: root.r(0.55 + index * 0.1, 0.65 + index * 0.1); Txt { id: tg; anchors.centerIn: parent; text: parent.modelData; font.pixelSize: 12; color: Theme.diSoft } } } }
    } }

    Component { id: sunting; Item {
        id: st
        readonly property int kata: Math.floor(root.f * 6) % 3
        Rectangle { id: hp; x: 14; y: 2; width: 98; height: 174; radius: 16; color: Theme.raised; clip: true; border { width: 2; color: Theme.line }
            Rectangle { x: 5; y: 5; width: 88; height: 62 * root.r(0, 0.15); radius: 11; color: Theme.accentSoft
                Rectangle { anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom } width: 46; height: 20; radius: 10; color: Theme.accent; opacity: 0.6 }
                Rectangle { anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 17 } width: 26; height: 26; radius: 13; color: Theme.accent } }
            Item { x: 5; y: 71; width: 88; height: 98; clip: true
                Rectangle { anchors.centerIn: parent; width: 88; height: 98; radius: 11; color: Theme.hover; scale: 1 + 0.25 * root.r(0.45, 0.6) - 0.25 * root.r(0.85, 0.95)
                    Ikon { anchors.centerIn: parent; name: "bentuk"; size: 34; color: Theme.faint } } }
            Rectangle { anchors.horizontalCenter: parent.horizontalCenter; y: 84; width: kt.implicitWidth + 14; height: 22; radius: 6; color: Theme.accent; scale: 0.8 + 0.2 * Math.min(1, (root.f * 6 % 1) * 5); Txt { id: kt; anchors.centerIn: parent; text: ["MENANG", "JUGA", "AKHIRNYA"][st.kata]; font.pixelSize: 11; bold: true; color: Theme.diAccent } }
        }
        // Timeline: potongan merapat saat jeda kosong dibuang.
        Item { x: 132; y: 26; width: 200; height: 130
            readonly property real rapat: root.r(0.25, 0.45)
            Repeater { model: 3; delegate: Rectangle { required property int index; x: index * (62 + 8 * (1 - parent.rapat)); y: 0; width: 58; height: 34; radius: 8; color: Theme.accentSoft; border { width: 1; color: Theme.accent } } }
            Repeater { model: 5; delegate: Rectangle { required property int index; x: index * 37; y: 44; width: 32; height: 22; radius: 6; color: Theme.raised; opacity: root.r(0.4 + index * 0.06, 0.5 + index * 0.06); Ikon { anchors.centerIn: parent; name: "teks"; size: 12; color: Theme.dim } } }
            Repeater { model: 30; delegate: Rectangle { required property int index; x: index * 6.2; y: 88 - height / 2; width: 3; radius: 1.5; height: 5 + 18 * Math.abs(Math.sin(index * 2.1)); color: Theme.ok; opacity: 0.7 } }
            Rectangle { x: root.f * 186; y: -8; width: 2; height: 116; color: Theme.text; Rectangle { x: -5; y: -6; width: 12; height: 12; radius: 6; color: Theme.text } }
        }
    } }

    Component { id: periksa; Item {
        Column { anchors.centerIn: parent; spacing: 9
            Repeater { model: ["Ukuran 1080×1920", "Suara terdengar", "Gambar tidak kosong", "Panjang video pas"]; delegate: Rectangle { id: pr; required property string modelData; required property int index
                width: 230; height: 34; radius: 12; color: Theme.raised
                Txt { x: 14; anchors.verticalCenter: parent.verticalCenter; text: pr.modelData; font.pixelSize: 13 }
                Centang { ya: root.f > 0.12 + pr.index * 0.18; anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter } } } } }
    } }

    Component { id: posting; Item {
        Rectangle { id: vd; x: 26; y: 40; width: 56; height: 98; radius: 12; color: Theme.accentSoft; border { width: 2; color: Theme.accent } Ikon { anchors.centerIn: parent; name: "main"; size: 22; color: Theme.accent } }
        Repeater { model: ["youtube", "facebook", "instagram"]; delegate: Item { id: pf; required property string modelData; required property int index
            readonly property real t: root.r(0.1 + index * 0.2, 0.35 + index * 0.2); anchors.fill: parent
            Rectangle { x: 92; y: 88; width: Math.hypot(130, (pf.index - 1) * 56); height: 2; color: Theme.line; transformOrigin: Item.Left; rotation: Math.atan2((pf.index - 1) * 56, 130) * 57.3 }
            Rectangle { x: 214; y: 14 + pf.index * 56; width: 112; height: 40; radius: 20; color: pf.t > 0.98 ? Theme.accentSoft : Theme.raised; Behavior on color { ColorAnimation { duration: 200 } } Txt { anchors.centerIn: parent; text: Theme.nama(pf.modelData); font.pixelSize: 12; bold: true } Centang { ya: pf.t > 0.98; anchors { right: parent.right; top: parent.top; margins: -5 } } }
            Bunga { visible: pf.t > 0 && pf.t < 0.98; x: 82 + pf.t * 126; y: 78 + (pf.index - 1) * 56 * pf.t; width: 30; height: 30; color: Theme.accent; Ikon { anchors.centerIn: parent; name: "kirim"; size: 13; color: Theme.diAccent } }
        } }
    } }

    Component { id: riset; Item {
        id: rs
        readonly property var kata: { const l = Store.kataRiset; return l.length >= 4 ? l.slice(0, 4) : ["judul", "tagar", "durasi", "topik"] }
        Row { x: 16; y: 20; spacing: 10; height: 130
            Repeater { model: 6; delegate: Rectangle { required property int index; width: 20; radius: 6; anchors.bottom: parent.bottom; height: 24 + [40, 66, 34, 96, 58, 78][index] * root.r(0.05 + index * 0.07, 0.35 + index * 0.07); color: index === 3 && root.f > 0.6 ? Theme.accent : Theme.accentSoft; Behavior on color { ColorAnimation { duration: 200 } } } } }
        Repeater { model: 4; delegate: Rectangle { id: kw; required property int index; x: 206 + (index % 2) * 14; y: 14 + index * 38; width: Math.min(124, kx.implicitWidth + 24); height: 30; radius: 15; color: Theme.raised; scale: root.r(0.35 + index * 0.1, 0.5 + index * 0.1); clip: true
            Txt { id: kx; anchors.centerIn: parent; text: rs.kata[kw.index]; font.pixelSize: 12; wrapMode: Text.NoWrap } } }
        Rectangle { x: 26 + 130 * (0.5 - 0.5 * Math.cos(root.f * 6.28)); y: 44 + 24 * Math.sin(root.f * 12.56); width: 40; height: 40; radius: 20; color: Qt.alpha(Theme.text, 0.08); border { width: 3; color: Theme.text } Rectangle { x: 33; y: 33; width: 16; height: 5; radius: 2; rotation: 45; color: Theme.text } }
    } }

    Component { id: selesai; Item {
        Repeater { model: 28; delegate: Rectangle { required property int index; readonly property real a: index / 28 * 6.283 - 1.57; x: 170 + 66 * Math.cos(a) - 4; y: 90 + 66 * Math.sin(a) - 4; width: 8; height: 8; radius: 4; color: index / 28 < root.f ? Theme.accent : Theme.hover } }
        Ikon { visible: !root.sisa; anchors.centerIn: parent; name: "putar"; size: 34; color: Theme.accent }
        Txt { visible: !!root.sisa; anchors.centerIn: parent; text: root.sisa; bold: true; font.pixelSize: 24; font.features: ({tnum: 1}) }
    } }
}
