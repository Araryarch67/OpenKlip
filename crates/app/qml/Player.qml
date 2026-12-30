import QtQuick
import QtMultimedia
import openklip

Rectangle {
    id: root
    property string path
    property alias muted: au.muted
    color: "black"
    radius: Theme.r
    clip: true
    onPathChanged: { mp.stop(); mp.source = Theme.url(path); if (path) mp.pause() }
    onVisibleChanged: if (!visible) mp.pause()
    function main() { mp.play() }
    MediaPlayer { id: mp; videoOutput: vo; audioOutput: AudioOutput { id: au } }
    VideoOutput { id: vo; anchors.fill: parent }
    Txt { anchors.centerIn: parent; width: parent.width - 30; horizontalAlignment: Text.AlignHCenter; dim: true; visible: !root.path || mp.error !== MediaPlayer.NoError; text: root.path ? "Video tidak bisa diputar" : "Belum ada video" }
    TapHandler { onTapped: mp.playbackState === MediaPlayer.PlayingState ? mp.pause() : mp.play() }
    Rectangle {
        anchors.centerIn: parent; width: 54; height: 54; radius: 27; color: "#b0000000"
        visible: !!root.path && mp.playbackState !== MediaPlayer.PlayingState && mp.error === MediaPlayer.NoError
        Ikon { anchors.centerIn: parent; name: "main"; color: "white"; size: 24 }
    }
    Rectangle {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 10 }
        height: 4; radius: 2; color: "#55ffffff"; visible: mp.duration > 0
        Rectangle { width: parent.width * mp.position / Math.max(1, mp.duration); height: 4; radius: 2; color: Theme.accent }
        MouseArea { anchors { fill: parent; margins: -8 } onPressed: m => mp.position = mp.duration * Math.min(1, Math.max(0, (m.x - 8) / (width - 16))); onPositionChanged: m => mp.position = mp.duration * Math.min(1, Math.max(0, (m.x - 8) / (width - 16))) }
    }
}
