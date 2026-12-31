import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import openklip

// Pemilih berkas. Di Linux desktop diminta membukanya langsung; kalau tidak ada atau diam saja, dipakai milik OpenKlip
// sendiri supaya tombolnya tidak pernah terasa mati. Windows memakai jendela bawaannya.
QtObject {
    id: root
    property string jenis // video | foto | suara | media | teks | data | lut | brief
    property string title: "Pilih berkas"
    property int fileMode: FileDialog.OpenFile
    readonly property bool banyak: fileMode === FileDialog.OpenFiles
    readonly property string v: "*.mp4 *.mov *.mkv *.webm *.avi *.m4v"
    readonly property string f: "*.png *.jpg *.jpeg *.webp *.bmp *.gif"
    readonly property string a: "*.mp3 *.wav *.m4a *.aac *.ogg *.flac *.opus"
    readonly property var saring: ({video: ["Video", v], foto: ["Foto", f], suara: ["Suara", a], media: ["Media", v + " " + f + " " + a],
        teks: ["Transkrip", "*.srt *.vtt *.json *.txt"], data: ["Data", "*.json *.csv"], brief: ["Brief", f.replace(" *.gif", "") + " *.pdf *.txt *.md"], lut: ["LUT", "*.cube"]})[jenis] || ["Semua berkas", ""]
    signal dipilih(string path)
    property int minta: 0
    function open() {
        if (Qt.platform.os !== "linux") return sistem.open()
        if (Store.pilihSendiri) return dalam.open()
        const i = ++minta
        jaga.restart()
        Store.ask("link.pick", {title: title, name: saring[0], globs: saring[1] ? saring[1].split(" ") : [], many: banyak},
            l => { if (i !== root.minta) return; jaga.stop(); if (l.length) { dalam.close(); root.terima(l) } },
            () => { if (i !== root.minta) return; jaga.stop(); root.sendiri() })
    }
    function sendiri() { Store.pilihSendiri = true; if (!dalam.visible) dalam.open() }
    function terima(l) { minta++; for (const u of l) { const p = Store.call("file.path", {path: u.toString()}); if (p) dipilih(p) } }
    // Jendela desktop yang benar-benar muncul mengambil fokus dari OpenKlip.
    property Timer jaga: Timer { interval: 3500; onTriggered: if (Store.jendela && Store.jendela.active) root.sendiri() }
    property FileDialog sistem: FileDialog { parentWindow: Store.jendela; title: root.title; fileMode: root.fileMode; nameFilters: [root.saring[0] + " (" + (root.saring[1] || "*") + ")"]; onAccepted: root.terima(selectedFiles) }
    property Berkas dalam: Berkas { title: root.title; saring: root.saring[1] ? root.saring[1].split(" ") : []; namaSaring: root.saring[0]; banyak: root.banyak; onDipilih: l => root.terima(l) }
}
