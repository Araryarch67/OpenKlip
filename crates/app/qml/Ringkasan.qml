import QtQuick
import QtQuick.Layouts
import openklip

Laman {
    id: root
    judul: "Ringkasan"
    readonly property var run: Store.runs[0] || null
    readonly property var pilih: Store.candidates.find(c => c.decision === "selected") || null
    readonly property var siap: Store.clips.filter(c => c.status === "ready")
    readonly property var kurang: {
        const k = []
        if (Store.tools.some(t => t.required && !t.ok)) k.push({t: "Alat wajib belum lengkap", tab: "Alat"})
        if (!Store.adaAkun) k.push({t: "Akun medsos belum dihubungkan", tab: "Posting"})
        else if (!Store.settings.publishing_enabled) k.push({t: "Posting otomatis masih dimatikan. Klip hanya disimpan di komputer.", tab: "Posting"})
        if (!Store.settings.channels.some(c => c.enabled)) k.push({t: "Belum ada kanal yang aktif", tab: "Kanal"})
        return k
    }
    aksi: [
        Btn { text: Store.paused ? "Lanjutkan jadwal" : "Jeda"; ikon: Store.paused ? "main" : "jeda"; visible: Store.settings.schedule_enabled || Store.paused; onClicked: Store.call("run.pause", {paused: !Store.paused}) },
        Btn { text: "Hentikan"; danger: true; visible: !!Store.job && Store.job.kind === "run"; onClicked: Store.call("run.stop") },
        Btn { text: "Jalankan sekarang"; primary: true; ikon: "main"; enabled: !Store.job; onClicked: Store.call("run.now") }
    ]
    Repeater {
        model: root.kurang
        delegate: Rectangle {
            required property var modelData
            Layout.fillWidth: true
            implicitHeight: 48; radius: 10; color: Theme.accentSoft
            RowLayout {
                anchors { fill: parent; leftMargin: 16; rightMargin: 10 }
                Txt { text: modelData.t; Layout.fillWidth: true }
                Btn { text: "Atur"; onClicked: Store.buka("Pengaturan", modelData.tab) }
            }
        }
    }
    GridLayout {
        columns: root.width > 900 ? 3 : 1
        columnSpacing: 16; rowSpacing: 16
        Layout.fillWidth: true
        Kartu {
            judul: "Jadwal"
            Layout.alignment: Qt.AlignTop; Layout.fillHeight: true
            Txt { font.pixelSize: 22; bold: true; Layout.fillWidth: true
                text: Store.job ? "Sedang berjalan" : Store.paused ? "Dijeda" : !Store.settings.schedule_enabled ? "Manual" : Store.next_run ? Theme.waktu(Store.next_run) : "Sebentar lagi" }
            Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true
                text: Store.job ? Store.job.label : Store.settings.schedule_enabled ? "Dijalankan tiap " + Store.settings.schedule_minutes + " menit" : "Klip dibuat hanya saat kamu menekan Jalankan sekarang" }
        }
        Kartu {
            judul: "Klip siap"
            Layout.alignment: Qt.AlignTop; Layout.fillHeight: true
            Txt { text: root.siap.length; font.pixelSize: 22; bold: true }
            Txt { text: root.siap.length ? "Terbaru: " + (root.siap[0].title || "tanpa judul") : "Hasil jalan berikutnya muncul di sini"; dim: true; font.pixelSize: 13; Layout.fillWidth: true; maximumLineCount: 2; elide: Text.ElideRight }
        }
        Kartu {
            judul: "Terbit"
            Layout.alignment: Qt.AlignTop; Layout.fillHeight: true
            readonly property var semua: Store.clips.reduce((a, c) => a.concat(c.publications), [])
            Txt { text: parent.parent.semua.filter(p => p.status === "published").length; font.pixelSize: 22; bold: true }
            Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true
                readonly property int q: parent.parent.semua.filter(p => p.status === "waiting_quota").length
                text: q ? q + " menunggu kuota, dicoba lagi otomatis" : "Tidak ada yang tertahan" }
        }
    }
    Kartu {
        judul: "Jalan terakhir"
        aksi: [ Btn { text: "Lihat alur kerja"; ikon: "ulang"; onClicked: Store.page = "Alur" }, Pill { visible: !!root.run; text: root.run ? root.run.label : ""; kind: root.run ? dari(root.run.status) : "" } ]
        Kosong { visible: !root.run; ikon: "main"; judul: "Belum pernah dijalankan"; isi: "OpenKlip mencari satu momen utuh dari live yang sudah selesai, lalu membuat klipnya." }
        Txt { visible: !!root.run; Layout.fillWidth: true; bold: true; text: root.run ? root.run.source_title || "Belum ada sumber terpilih" : "" }
        Txt { visible: !!root.run && !!text; Layout.fillWidth: true; dim: true; text: root.run ? root.run.selected_reason || root.run.reason || "" : "" }
        Repeater {
            model: Store.events
            delegate: RowLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 12
                Txt { text: Theme.waktu(modelData.at); dim: true; font.pixelSize: 12; Layout.preferredWidth: 110; Layout.alignment: Qt.AlignTop }
                Txt { text: modelData.message; font.pixelSize: 13; Layout.fillWidth: true }
            }
        }
    }
    Kartu {
        judul: "Riwayat"
        visible: Store.runs.length > 1
        Repeater {
            model: Store.runs.slice(1, 9)
            delegate: RowLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 12
                Txt { text: Theme.waktu(modelData.started_at); dim: true; font.pixelSize: 13; Layout.preferredWidth: 110 }
                Txt { text: modelData.source_title || modelData.reason || ""; font.pixelSize: 13; Layout.fillWidth: true; elide: Text.ElideRight; wrapMode: Text.NoWrap }
                Pill { text: modelData.label; kind: dari(modelData.status) }
            }
        }
    }
}
