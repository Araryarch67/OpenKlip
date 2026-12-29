import QtQuick
import QtQuick.Layouts
import openklip

ColumnLayout {
    id: root
    spacing: 16
    function s(k, v) { const o = {}; o[k] = v; Store.simpan(o) }
    component Jalur: Isian {
        property string kunci2
        property bool folder: false
        text: String(Store.settings[kunci2] || "")
        onSelesai: t => { if (t !== String(Store.settings[kunci2] || "")) root.s(kunci2, t) }
    }
    Kartu {
        judul: "Jadwal"
        Saklar { text: "Cari dan buat klip otomatis"; checked: !!Store.settings.schedule_enabled; onDiubah: on => root.s("schedule_enabled", on) }
        RowLayout { Txt { text: "Setiap"; dim: true } Pilih { value: Store.settings.schedule_minutes; opsi: [15, 30, 60, 120, 240, 720].map(i => ({id: i, name: i < 60 ? i + " menit" : i / 60 + " jam"})); onDipilih: i => root.s("schedule_minutes", i) } }
    }
    Kartu {
        judul: "Gaya klip"
        Jalur { label: "Watermark"; kunci2: "watermark_text" }
        Jalur { label: "Kalimat penutup"; kunci2: "outro_text" }
        Jalur { id: wm; label: "Gambar watermark (boleh kosong)"; kunci2: "watermark_path"; pilihan: Btn { text: "Pilih"; onClicked: { fd.kunci = "watermark_path"; fd.open() } } }
        Jalur { label: "Gambar penutup (boleh kosong)"; kunci2: "outro_path"; pilihan: Btn { text: "Pilih"; onClicked: { fd.kunci = "outro_path"; fd.open() } } }
        RowLayout { Txt { text: "Panjang klip"; dim: true } Pilih { value: Store.settings.target_content_seconds; opsi: [40, 60, 80].map(i => ({id: i, name: "sekitar " + i + " detik"})); onDipilih: i => root.s("target_content_seconds", i) } }
        Saklar { text: "Pilih momen dengan AI (memakai kuota Claude atau Codex milikmu)"; Layout.fillWidth: true; checked: !!Store.settings.ai_planner; onDiubah: on => root.s("ai_planner", on) }
        Saklar { text: "Riset kata kunci dari video YouTube serupa untuk judul dan hashtag"; Layout.fillWidth: true; checked: !!Store.settings.seo_research_enabled; onDiubah: on => root.s("seo_research_enabled", on) }
        PilihBerkas { id: fd; property string kunci; jenis: "foto"; onDipilih: p => root.s(kunci, p) }
    }
    Kartu {
        judul: "Lokasi"
        Jalur { label: "Folder hasil"; kunci2: "output_dir" }
        Jalur { label: "Folder media sendiri"; kunci2: "media_library_dir"; bantu: "Beri nama berkas dengan ID videonya, misalnya dQw4w9WgXcQ.mp4 dan dQw4w9WgXcQ.srt" }
        Jalur { label: "FFmpeg"; kunci2: "ffmpeg_path" }
        Jalur { label: "FFprobe"; kunci2: "ffprobe_path" }
        Jalur { label: "yt-dlp"; kunci2: "ytdlp_path" }
        Jalur { label: "Perintah VoxCPM2 untuk suara hook"; kunci2: "voxcpm_command"; placeholder: "voxcpm --text-file {text_file} --output {output}"; bantu: "Kosongkan untuk memakai hook berupa teks saja" }
        RowLayout { Txt { text: "Mesin render klip otomatis"; dim: true } Pilih { value: Store.settings.renderer; opsi: [{id: "bawaan", name: "Bawaan"}, {id: "filmcraft", name: "FilmCraft"}]; onDipilih: i => root.s("renderer", i) } }
    }
    Kartu {
        judul: "Riwayat lama"
        info: Store.imported ? Store.imported + " sumber sudah diimpor" : "Impor daftar video yang pernah dipakai supaya tidak terulang"
        Btn { text: "Impor JSON atau CSV"; onClicked: fi.open() }
        PilihBerkas { id: fi; jenis: "data"; onDipilih: p => Store.call("history.import", {path: p}) }
    }
}
