import QtQuick
import QtQuick.Layouts
import QtMultimedia
import openklip

// Rekam mikrofon, kamera, atau layar langsung ke timeline.
ColumnLayout {
    id: root
    property bool aktif: false
    property string mode: "suara"
    readonly property bool jalan: rec.recorderState === MediaRecorder.RecordingState
    signal jadi(string path, bool lapis)
    signal mulaiRekam()
    signal berhenti()
    spacing: 10
    onAktifChanged: if (!aktif && jalan) rec.stop()
    Row { spacing: 6
        Repeater { model: [["suara", "Suara"], ["kamera", "Kamera"], ["layar", "Layar"]]; delegate: Btn { required property var modelData; text: modelData[1]; on: root.mode === modelData[0]; enabled: !root.jalan; onClicked: root.mode = modelData[0] } } }
    MediaDevices { id: alat }
    Pilih { Layout.fillWidth: true; visible: alat.audioInputs.length > 1; value: 0; id: mikrofon; opsi: alat.audioInputs.map((d, i) => ({id: i, name: d.description})); onDipilih: i => value = i }
    CaptureSession {
        id: cs
        audioInput: root.aktif && alat.audioInputs.length ? mikr : null
        camera: root.aktif && root.mode === "kamera" ? kam : null
        screenCapture: root.aktif && root.mode === "layar" ? lay : null
        videoOutput: vo
        recorder: MediaRecorder {
            id: rec
            quality: MediaRecorder.HighQuality
            onRecorderStateChanged: if (recorderState === MediaRecorder.StoppedState && actualLocation.toString()) { root.berhenti(); root.jadi(Store.call("file.path", {path: actualLocation.toString()}), root.mode === "kamera") }
            onErrorOccurred: (e, s) => Store.gagal("Rekaman gagal: " + s)
        }
    }
    AudioInput { id: mikr; device: alat.audioInputs[mikrofon.value] || alat.defaultAudioInput }
    Camera { id: kam; active: root.aktif && root.mode === "kamera" }
    ScreenCapture { id: lay; active: root.aktif && root.mode === "layar" && (root.siapLayar || root.jalan) }
    property bool siapLayar: false
    VideoOutput { id: vo; visible: root.mode !== "suara"; Layout.fillWidth: true; Layout.preferredHeight: 150 }
    Txt { visible: root.mode === "kamera" && !alat.videoInputs.length; text: "Kamera tidak ditemukan"; color: Theme.warn; font.pixelSize: 13 }
    Txt { visible: !alat.audioInputs.length; text: "Mikrofon tidak ditemukan"; color: Theme.warn; font.pixelSize: 13 }
    Txt { dim: true; font.pixelSize: 13; Layout.fillWidth: true; text: root.mode === "suara" ? "Video ikut diputar dari posisi playhead supaya kamu bisa menyesuaikan suara. Pakai earphone agar suaranya tidak ikut terekam." : root.mode === "kamera" ? "Hasilnya menumpuk di atas video, cocok untuk reaksi." : "Hasilnya masuk sebagai klip di posisi playhead." }
    Btn { text: root.jalan ? "Berhenti " + Theme.jam(rec.duration / 1000) : "Mulai merekam"; primary: !root.jalan; danger: root.jalan; ikon: root.jalan ? "jeda" : "mik"; Layout.fillWidth: true
        enabled: root.mode === "suara" ? alat.audioInputs.length > 0 : root.mode === "kamera" ? alat.videoInputs.length > 0 : true
        onClicked: {
            if (root.jalan) { rec.stop(); root.siapLayar = false; return }
            rec.mediaFormat.fileFormat = root.mode === "suara" ? MediaFormat.Mpeg4Audio : MediaFormat.MPEG4
            root.siapLayar = root.mode === "layar"
            rec.record(); root.mulaiRekam()
        } }
}
