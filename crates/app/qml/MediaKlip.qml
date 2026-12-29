import QtQuick
import QtMultimedia
import openklip

// Satu berkas media yang mengikuti jarum timeline.
Item {
    id: root
    property string path
    property real mulai: 0
    property real dur: 0
    property real inp: 0
    property real t: 0
    property bool jalan: false
    property real volume: 1
    property bool gambar: true
    readonly property bool aktif: t >= mulai - 0.001 && t < mulai + dur
    readonly property real target: Math.max(0, Math.min(dur, t - mulai) + inp)
    property alias keluaran: vo
    property bool siap: false
    readonly property var mp: ld.item ? ld.item.mp : null
    function sinkron(paksa) {
        if (!siap || !mp) return
        const ms = Math.round(target * 1000)
        const main = jalan && aktif
        if (Math.abs(mp.position - ms) > (main ? 220 : 15) || paksa) mp.setPosition(ms)
        if (main && mp.playbackState !== MediaPlayer.PlayingState) mp.play()
        else if (!main && mp.playbackState !== MediaPlayer.PausedState) mp.pause()
    }
    onTargetChanged: sinkron(false)
    onJalanChanged: sinkron(true)
    onAktifChanged: sinkron(true)
    // Pemutar dibuat ulang tiap sumber berganti; mengganti sumber di tengah pemuatan bisa menghasilkan layar hitam.
    onPathChanged: { siap = false; ld.active = false; ld.active = true }
    Loader {
        id: ld
        sourceComponent: Item {
            property alias mp: mp
            MediaPlayer {
                id: mp
                source: Theme.url(root.path)
                videoOutput: root.gambar ? vo : null
                audioOutput: AudioOutput { volume: Math.max(0, Math.min(1, root.volume)) }
                onMediaStatusChanged: if (!root.siap && (mediaStatus === MediaPlayer.LoadedMedia || mediaStatus === MediaPlayer.BufferedMedia)) Qt.callLater(() => { root.siap = true; root.sinkron(true) })
            }
        }
    }
    VideoOutput { id: vo; anchors.fill: parent; fillMode: VideoOutput.PreserveAspectFit; visible: root.gambar }
}
