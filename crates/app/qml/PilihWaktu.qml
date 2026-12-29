import QtQuick
import QtQuick.Layouts
import openklip

RowLayout {
    id: root
    property date nilai: { const d = new Date(Date.now() + 3600e3); d.setMinutes(0, 0, 0); return d }
    function atur(d) { nilai = d }
    function geser(f) { const d = new Date(nilai); f(d); nilai = d }
    spacing: 6
    Pilih {
        Layout.fillWidth: true
        value: root.nilai.toDateString()
        opsi: { const l = []; const n = new Date(); const mulai = new Date(n.getFullYear(), n.getMonth(), n.getDate())
            for (let i = 0; i < 120; i++) { const d = new Date(mulai); d.setDate(d.getDate() + i); l.push({id: d.toDateString(), name: i === 0 ? "Hari ini" : i === 1 ? "Besok" : d.toLocaleDateString(Qt.locale("id_ID"), "ddd, d MMM")}) } return l }
        onDipilih: i => { const x = new Date(i); root.geser(d => d.setFullYear(x.getFullYear(), x.getMonth(), x.getDate())) }
    }
    Pilih { implicitWidth: 66; value: root.nilai.getHours(); opsi: Array.from({length: 24}, (x, i) => ({id: i, name: Theme.pad(i)})); onDipilih: i => root.geser(d => d.setHours(i)) }
    Pilih { implicitWidth: 66; value: Math.floor(root.nilai.getMinutes() / 5) * 5; opsi: Array.from({length: 12}, (x, i) => ({id: i * 5, name: Theme.pad(i * 5)})); onDipilih: i => root.geser(d => d.setMinutes(i, 0, 0)) }
}
