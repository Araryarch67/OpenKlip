import QtQuick
import QtQuick.Dialogs
import openklip

FileDialog {
    property string jenis // video | foto | suara | media | semua
    readonly property string v: "*.mp4 *.mov *.mkv *.webm *.avi *.m4v"
    readonly property string f: "*.png *.jpg *.jpeg *.webp *.bmp *.gif"
    readonly property string a: "*.mp3 *.wav *.m4a *.aac *.ogg *.flac *.opus"
    signal dipilih(string path)
    nameFilters: ({video: ["Video (" + v + ")"], foto: ["Foto (" + f + ")"], suara: ["Suara (" + a + ")"], media: ["Media (" + v + " " + f + " " + a + ")"],
        teks: ["Transkrip (*.srt *.vtt *.json *.txt)"], data: ["Data (*.json *.csv)"], lut: ["LUT (*.cube)"]})[jenis] || ["Semua berkas (*)"]
    onAccepted: { for (const u of selectedFiles) dipilih(Store.call("file.path", {path: u.toString()})) }
}
