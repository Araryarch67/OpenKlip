import QtQuick
import QtQuick.Layouts
import openklip

// Remote dari HP: nyalakan, scan kode QR, selesai.
Kartu {
    id: root
    judul: "Remote dari HP"
    info: "Tonton klip, minta revisi, dan posting dari HP selama komputer ini menyala"
    property var d: ({on: false})
    readonly property bool nyala: !!Store.settings.phone
    function muat() { d = Store.coba("phone.info", {}) || {on: false} }
    onNyalaChanged: muat()
    Component.onCompleted: muat()
    Timer { interval: root.d.on ? 4000 : 700; running: root.nyala && root.visible; repeat: true; onTriggered: root.muat() }
    Saklar { text: "Izinkan HP mengendalikan OpenKlip"; checked: root.nyala; Layout.fillWidth: true; onDiubah: on => { if (!Store.simpan({phone: on})) checked = !on } }
    Txt { visible: root.nyala && root.d.on && !root.d.urls.length; Layout.fillWidth: true; color: Theme.warn; text: "Komputer ini belum tersambung ke WiFi atau jaringan rumah." }
    RowLayout {
        visible: root.nyala && !!root.d.qr; spacing: 24; Layout.fillWidth: true
        Rectangle { id: alas; Layout.preferredWidth: 208; Layout.preferredHeight: 208; Layout.alignment: Qt.AlignTop; radius: 20; color: "white"
            Accessible.role: Accessible.Graphic; Accessible.name: "Kode QR untuk membuka OpenKlip di HP"
            Canvas {
                id: qr
                property var isi: root.d.qr || []
                anchors { fill: parent; margins: 16 }
                onIsiChanged: requestPaint()
                onPaint: { const c = getContext("2d"), n = isi.length; c.clearRect(0, 0, width, height); if (!n) return; const s = Math.floor(width / n), g = (width - s * n) / 2; c.fillStyle = "black"
                    for (let i = 0; i < n; i++) for (let j = 0; j < n; j++) if (isi[i][j] === "1") c.fillRect(g + j * s, g + i * s, s, s) }
            } }
        ColumnLayout { spacing: 10; Layout.fillWidth: true; Layout.alignment: Qt.AlignTop
            Repeater { model: ["Sambungkan HP ke WiFi yang sama dengan komputer ini", "Buka kamera HP, arahkan ke kode QR", "Ketuk link yang muncul"]
                delegate: RowLayout { id: lg; required property string modelData; required property int index; spacing: 12; Layout.fillWidth: true
                    Bunga { implicitWidth: 34; implicitHeight: 34; kelopak: 5 + lg.index; Text { anchors.centerIn: parent; text: lg.index + 1; color: Theme.diAccent; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.Bold } }
                    Txt { text: lg.modelData; Layout.fillWidth: true } } }
            Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Kamera tidak bisa scan? Buka " + (root.d.urls || []).join(" atau ") + " di browser HP, lalu masukkan PIN " + (root.d.pin || "") + "." }
        }
    }
    RowLayout { visible: !!(root.d.devices || []).length; spacing: 12; Layout.fillWidth: true
        Txt { Layout.fillWidth: true; text: "Yang bisa masuk: " + (root.d.devices || []).map(x => x.name).join(", ") }
        Btn { danger: true; ikon: "keluar"; text: "Keluarkan semua"; onClicked: { Store.call("phone.forget", {}); root.muat() } } }
    Txt { visible: root.nyala; Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Pakai di WiFi rumah, jangan di WiFi umum. Kalau Windows bertanya soal firewall, pilih Izinkan untuk jaringan pribadi. Mau dari luar rumah? Pasang Tailscale di komputer dan HP, lalu buka alamat yang diawali 100." }
}
