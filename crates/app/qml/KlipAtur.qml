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
        judul: "Jarak posting"
        info: "Supaya akunmu tidak terlihat seperti spam. Platform tidak mengumumkan angka amannya, jadi ini jaga-jaga"
        GridLayout { columns: 2; columnSpacing: 16; rowSpacing: 10
            Txt { text: "Paling banyak per jam"; dim: true }
            Pilih { value: Store.settings.posts_per_hour; opsi: [1, 2, 3, 4, 6].map(i => ({id: i, name: i + " video"})).concat([{id: 0, name: "Tanpa batas"}]); onDipilih: i => root.s("posts_per_hour", i) }
            Txt { text: "Paling banyak per hari"; dim: true }
            Pilih { value: Store.settings.posts_per_day; opsi: [3, 5, 10, 20].map(i => ({id: i, name: i + " video"})).concat([{id: 0, name: "Tanpa batas"}]); onDipilih: i => root.s("posts_per_day", i) }
            Txt { text: "Putaran khusus riset"; dim: true }
            Pilih { Layout.preferredWidth: 240; value: Store.settings.rest_every; opsi: [1, 2, 3, 5].map(i => ({id: i, name: "setelah " + i + " putaran klip"})).concat([{id: 0, name: "Tidak ada"}]); onDipilih: i => root.s("rest_every", i) } }
        Saklar { text: "Tunggu jam yang paling ramai"; checked: !!Store.settings.best_hours; onDiubah: on => root.s("best_hours", on) }
        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Jam ramai dihitung dari views klipmu sendiri. Selama datanya sedikit, jam posting disebar dulu. Klip yang kamu posting sendiri langsung dikirim." }
        Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; text: "Dihitung per akun. Yang melewati batas menunggu giliran, tidak dibuang. Di putaran riset tidak ada klip otomatis yang dibuat atau diposting." }
    }
    Kartu {
        judul: "Gaya klip"
        Jalur { label: "Watermark"; kunci2: "watermark_text" }
        Jalur { id: wm; label: "Gambar watermark (boleh kosong)"; kunci2: "watermark_path"; pilihan: Btn { text: "Pilih"; onClicked: { fd.kunci = "watermark_path"; fd.open() } } }
        RowLayout {
            Txt { text: "Efek suara di akhir"; dim: true }
            Pilih { id: sfx; property int rev; value: Store.settings.end_sfx; opsi: { rev; Store.settings.end_sfx; return Store.coba("sfx.list", {}) || [] } onDipilih: i => root.s("end_sfx", i) }
            Btn { text: "Tambah suara"; tip: "Misalnya suara meme yang kamu punya. Pilihan Acak akan memakai suara milikmu bergantian."; onClicked: fs.open() }
        }
        PilihBerkas { id: fs; jenis: "suara"; onDipilih: p => { Store.call("sfx.add", {path: p}); sfx.rev++ } }
        RowLayout { Txt { text: "Panjang klip"; dim: true } Pilih { value: Store.settings.target_content_seconds; opsi: [40, 60, 80].map(i => ({id: i, name: "sekitar " + i + " detik"})); onDipilih: i => root.s("target_content_seconds", i) } }
        Saklar { text: "AI yang mengedit: memilih momen, memoles klip, dan menulis semua teks (memakai kuota akun AI-mu)"; Layout.fillWidth: true; checked: !!Store.settings.ai_planner; onDiubah: on => root.s("ai_planner", on) }
        RowLayout { Txt { text: "AI yang dipakai"; dim: true } Pilih { value: Store.settings.ai_tool; opsi: [{id: "auto", name: "Pilih otomatis"}, {id: "claude", name: "Claude desktop atau Claude Code"}, {id: "codex", name: "ChatGPT atau Codex"}, {id: "antigravity", name: "Antigravity CLI"}]; onDipilih: i => root.s("ai_tool", i) } }
        Saklar { text: "Riset SEO dan video ramai selama menunggu putaran berikutnya, lalu pakai hasilnya untuk judul, tagar, dan pilihan momen"; Layout.fillWidth: true; checked: !!Store.settings.seo_research_enabled; onDiubah: on => root.s("seo_research_enabled", on) }
        PilihBerkas { id: fd; property string kunci; jenis: "foto"; onDipilih: p => root.s(kunci, p) }
    }
    Kartu {
        judul: "Penutup klip"
        info: "Muncul sekitar dua detik di akhir setiap klip otomatis"
        RowLayout {
            spacing: 20
            ColumnLayout {
                Layout.alignment: Qt.AlignTop; spacing: 12
                Jalur { label: "Ajakan"; kunci2: "outro_text"; bantu: "Kosongkan bila tidak perlu" }
                Jalur { label: "Nama di label"; kunci2: "outro_brand"; bantu: "Misalnya nama akunmu. Kosongkan untuk menghilangkan labelnya" }
                Txt { text: "Animasi"; dim: true }
                GrupAlir { Layout.fillWidth: true
                    Repeater { model: Store.coba("outro.list", {}) || []; delegate: Btn { required property var modelData; text: modelData.name; on: Store.settings.outro_style === modelData.id; onClicked: { root.s("outro_style", modelData.id); Store.call("outro.preview", {}) } } } }
                Jalur { label: "Pakai gambar atau video sendiri (boleh kosong)"; kunci2: "outro_path"; bantu: "Kalau diisi, animasi di atas tidak dipakai"; pilihan: Btn { text: "Pilih"; onClicked: fo.open() } }
                PilihBerkas { id: fo; onDipilih: p => root.s("outro_path", p) }
            }
            ColumnLayout {
                Layout.alignment: Qt.AlignTop; Layout.fillWidth: false; spacing: 8
                Player { id: contoh; Layout.preferredWidth: 180; Layout.preferredHeight: 320; path: Store.outro_preview || ""; onPathChanged: if (path) Qt.callLater(main) }
                Btn { Layout.alignment: Qt.AlignHCenter; text: Store.preparing ? "Menyiapkan…" : "Lihat contoh"; enabled: !Store.preparing; onClicked: Store.call("outro.preview", {}) }
            }
        }
    }
    Kartu {
        judul: "Video panjang"
        info: "Kumpulan beberapa klip dalam satu video landscape untuk YouTube"
        RowLayout {
            Txt { text: "Buat otomatis"; dim: true }
            Pilih { value: Store.settings.long_every; opsi: [0, 3, 5, 8, 10].map(i => ({id: i, name: i ? "tiap " + i + " klip baru" : "tidak"})); onDipilih: i => root.s("long_every", i) }
        }
        RowLayout {
            Txt { text: "Panjang minimal"; dim: true }
            Pilih { value: Store.settings.long_minutes; opsi: [10, 15, 20, 30].map(i => ({id: i, name: i + " menit"})); onDipilih: i => root.s("long_minutes", i) }
        }
        Txt { text: "Tiap momen ditayangkan paling lama 3 menit, jadi butuh minimal " + Math.ceil(Store.settings.long_minutes / 3) + " klip. Pembuatan otomatis menunggu sampai klipnya cukup."; dim: true; font.pixelSize: 13; wrapMode: Text.WordWrap; Layout.fillWidth: true }
        RowLayout {
            readonly property string m: String(Store.settings.long_music || "").replace(/^bawaan$/, "")
            Txt { text: "Musik latar"; dim: true }
            Pilih { value: parent.m ? "sendiri" : ""; opsi: [{id: "", name: "Tanpa musik"}].concat(parent.m ? [{id: "sendiri", name: parent.m.replace(/.*[\/\\]/, "")}] : []); onDipilih: i => { if (i !== "sendiri") root.s("long_music", i) } }
            Btn { text: "Pakai musik sendiri"; tip: "Pastikan kamu boleh memakai musiknya di YouTube"; onClicked: fm.open() }
        }
        PilihBerkas { id: fm; jenis: "suara"; onDipilih: p => root.s("long_music", p) }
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
