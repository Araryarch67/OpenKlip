import QtQuick
import QtQuick.Shapes
import openklip

// Ikon garis pada kanvas 24×24.
Item {
    id: root
    property string name
    property color color: Theme.text
    property real size: 18
    readonly property var d: ({
        rumah: "M4 11 L12 4 L20 11 V20 H14 V14 H10 V20 H4 Z", daftar: "M8 6 H20 M8 12 H20 M8 18 H20 M4 6 H4.5 M4 12 H4.5 M4 18 H4.5",
        klip: "M4 5 H20 V19 H4 Z M10 9 L15 12 L10 15 Z", kirim: "M4 12 L20 4 L14 20 L11 13 Z", kalender: "M4 6 H20 V20 H4 Z M4 10 H20 M8 3 V7 M16 3 V7",
        pena: "M5 19 L6 15 L16 5 L19 8 L9 18 Z", kotak: "M4 13 L7 5 H17 L20 13 V19 H4 Z M4 13 H9 L10 15 H14 L15 13 H20", grafik: "M5 19 V12 M10 19 V6 M15 19 V10 M20 19 V4",
        lampu: "M9 18 H15 M10 21 H14 M8 14 A6 6 0 1 1 16 14 L15 16 H9 Z", kilau: "M12 3 L14 10 L21 12 L14 14 L12 21 L10 14 L3 12 L10 10 Z",
        gunting: "M6 6 m-2.5 0 a2.5 2.5 0 1 0 5 0 a2.5 2.5 0 1 0 -5 0 M6 18 m-2.5 0 a2.5 2.5 0 1 0 5 0 a2.5 2.5 0 1 0 -5 0 M8 8 L20 18 M8 16 L20 6",
        gambar: "M4 5 H20 V19 H4 Z M4 16 L9 11 L13 15 L16 12 L20 16 M15 9 H15.5", gir: "M4 7 H13 M17 7 H20 M15 5 V9 M4 17 H7 M11 17 H20 M9 15 V19",
        tambah: "M12 5 V19 M5 12 H19", tutup: "M6 6 L18 18 M18 6 L6 18", main: "M7 4 L19 12 L7 20 Z", jeda: "M8 5 V19 M16 5 V19", awal: "M6 5 V19 M19 5 L9 12 L19 19 Z",
        akhir: "M18 5 V19 M5 5 L15 12 L5 19 Z", urung: "M9 6 L4 11 L9 16 M4 11 H15 A5 5 0 0 1 15 20 H12", ulang: "M15 6 L20 11 L15 16 M20 11 H9 A5 5 0 0 0 9 20 H12",
        teks: "M5 6 V4 H19 V6 M12 4 V20 M9 20 H15", suara: "M4 10 V14 M8 7 V17 M12 4 V20 M16 8 V16 M20 10 V14", efek: "M5 19 L15 9 M17 3 V7 M15 5 H19 M20 11 V13 M19 12 H21 M10 4 V6 M9 5 H11",
        bentuk: "M12 3 L17 11 H7 Z M4 14 H10 V20 H4 Z M17 17 m-3 0 a3 3 0 1 0 6 0 a3 3 0 1 0 -6 0", hapus: "M5 7 H19 M9 7 V4 H15 V7 M7 7 L8 20 H16 L17 7", salin: "M8 8 H20 V20 H8 Z M16 8 V4 H4 V16 H8",
        belah: "M12 3 V21 M9 8 L5 12 L9 16 M15 8 L19 12 L15 16", mata: "M3 12 Q12 3 21 12 Q12 21 3 12 Z M12 12 m-2.5 0 a2.5 2.5 0 1 0 5 0 a2.5 2.5 0 1 0 -5 0", matatutup: "M3 12 Q12 21 21 12 M5 15 L3 18 M12 17 V20 M19 15 L21 18",
        kunci: "M6 11 H18 V20 H6 Z M8 11 V8 A4 4 0 0 1 16 8 V11", buka: "M6 11 H18 V20 H6 Z M8 11 V8 A4 4 0 0 1 15 6", bendera: "M6 21 V4 H18 L15 8 L18 12 H6", unduh: "M12 4 V15 M7 10 L12 15 L17 10 M5 20 H19",
        unggah: "M12 16 V5 M7 10 L12 5 L17 10 M5 20 H19", kiri: "M15 5 L8 12 L15 19", kanan: "M9 5 L16 12 L9 19", bawah: "M5 9 L12 16 L19 9", atas: "M5 15 L12 8 L19 15", segar: "M19 8 A8 8 0 1 0 20 13 M20 4 V9 H15",
        cek: "M5 12 L10 17 L19 7", mik: "M9 5 A3 3 0 0 1 15 5 V11 A3 3 0 0 1 9 11 Z M6 11 A6 6 0 0 0 18 11 M12 17 V21", layar: "M3 5 H21 V17 H3 Z M9 21 H15 M12 17 V21", kamera: "M3 7 H15 V17 H3 Z M15 11 L21 8 V16 L15 13",
        potong: "M7 3 V17 H21 M3 7 H17 V21", kuas: "M20 4 L11 13 M11 13 A3.5 3.5 0 0 0 6 16 Q6 19 4 20 Q11 21 12.5 17 A3 3 0 0 0 11 13", tangan: "M5 4 L19 11 L13 13 L11 19 Z", lapis: "M12 4 L21 9 L12 14 L3 9 Z M3 14 L12 19 L21 14",
        buangkiri: "M19 5 V19 M15 12 H4 M8 8 L4 12 L8 16", buangkanan: "M5 5 V19 M9 12 H20 M16 8 L20 12 L16 16", subtitle: "M3 6 H21 V18 H3 Z M6 14 H12 M15 14 H18 M6 11 H9 M12 11 H18", tautan: "M10 14 A4 4 0 0 0 16 14 L19 11 A4 4 0 0 0 13 5 L12 6 M14 10 A4 4 0 0 0 8 10 L5 13 A4 4 0 0 0 11 19 L12 18",
        ketupat: "M12 4 L20 12 L12 20 L4 12 Z", kurang: "M5 12 H19", senyap: "M4 10 V14 H8 L13 18 V6 L8 10 Z M17 9 L22 15 M22 9 L17 15", speaker: "M4 10 V14 H8 L13 18 V6 L8 10 Z M17 9 Q19 12 17 15", hati: "M12 20 L4 12 A4.5 4.5 0 0 1 12 6.5 A4.5 4.5 0 0 1 20 12 Z", tamplat: "M4 4 H20 V9 H4 Z M4 13 H11 V20 H4 Z M15 13 H20 V20 H15 Z",
        balas: "M10 6 L4 12 L10 18 M4 12 H14 A6 6 0 0 1 20 18"
    })
    implicitWidth: size
    implicitHeight: size
    Shape {
        width: 24; height: 24
        anchors.centerIn: parent
        scale: root.size / 24
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: root.color; strokeWidth: 1.8; fillColor: "transparent"
            capStyle: ShapePath.RoundCap; joinStyle: ShapePath.RoundJoin
            PathSvg { path: root.d[root.name] || "" }
        }
    }
}
