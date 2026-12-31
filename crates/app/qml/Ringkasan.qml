import QtQuick
import QtQuick.Layouts
import openklip

// Beranda: pilih satu cara, lalu ikuti langkah 1-2-3. Selalu ada satu tombol menyala.
Laman {
    id: root
    judul: Store.job ? "Sedang dikerjakan" : cara === "url" ? "Klip dari satu video" : cara === "kanal" ? "Cari klip dari channel" : "Agent AI-mu yang mengerjakan"
    lebar: 860
    property string cara: ""
    property bool lain: false
    readonly property var siap: Store.clips.filter(c => c.status === "ready")
    readonly property bool alat: !Store.tools.some(t => t.required && !t.ok)
    readonly property bool izin: Store.settings.channels.some(c => c.enabled && c.media_policy === "yt_dlp_allowed")
    readonly property bool adaKanal: Store.settings.channels.some(c => c.enabled)
    readonly property bool alamat: /(youtu\.be\/|youtube\.com\/(watch\?|live\/|shorts\/))\S+/.test(url.text)
    readonly property var catatan: Store.flow.rows.length ? Store.flow.rows[Store.flow.rows.length - 1] : null
    readonly property var berikut: {
        if (!Store.tools.length || Store.job) return null
        if (!alat) return {t: "Pasang alatnya dulu", k: "Tanpa alat ini OpenKlip belum bisa membuat klip. Pencet tombol di sebelahnya.", b: "Pasang alatnya", f: () => Store.buka("Pengaturan", "Alat")}
        if (Store.clips.length && !Store.adaAkun && !cara) return {t: "Mau klipnya tayang di YouTube?", k: "Kupandu satu per satu sampai tersambung.", b: "Pandu aku", f: () => { if (Store.sendiri) Store.panduan = "youtube"; else Store.buka("Pengaturan", "Posting") }}
        return null
    }
    function ubahKanal(i, p) { const l = JSON.parse(JSON.stringify(Store.settings.channels)); Object.assign(l[i], p); Store.simpan({channels: l}) }
    // Brief yang dipilih di halaman Brief langsung terpasang di sini.
    property int brief: 0
    function terima() { const d = Store.draft; if (!d || !d.brief) return; Store.draft = null; brief = d.brief; cara = "url" }
    onVisibleChanged: if (visible) terima()
    Component.onCompleted: terima()
    // 0 = satu klip terbaik langsung dibuat; selain itu daftar momennya ditampilkan dulu.
    property int jumlah: 0
    readonly property var sisa: Store.moments ? Store.moments.items.filter(m => !m.clip).length : 0
    function buat() {
        const b = Store.briefs.some(b => b.id === brief) ? brief : 0
        if ((jumlah ? Store.call("moments.find", {url: url.text, count: jumlah, allowed: boleh.checked, brief: b}) : Store.call("clip.url", {url: url.text, at: menit.text, allowed: boleh.checked, brief: b})) === undefined) return
        url.text = ""; menit.text = ""; boleh.checked = false; cara = ""; lain = false; brief = 0; jumlah = 0
    }
    aksi: Btn { visible: !!root.cara && !Store.job; text: "Kembali"; ikon: "kiri"; onClicked: { root.cara = ""; root.lain = false } }

    Rectangle {
        visible: !!root.berikut
        Layout.fillWidth: true
        implicitHeight: 104; radius: 28; color: Theme.accentSoft; border { width: 2; color: Theme.accent }
        RowLayout {
            anchors { fill: parent; leftMargin: 22; rightMargin: 30 }
            spacing: 16
            ColumnLayout { spacing: 4; Layout.fillWidth: true
                Txt { text: root.berikut ? root.berikut.t : ""; bold: true; font.pixelSize: 18; Layout.fillWidth: true }
                Txt { text: root.berikut ? root.berikut.k : ""; dim: true; font.pixelSize: 14; Layout.fillWidth: true } }
            Denyut { text: root.berikut ? root.berikut.b : ""; tunjuk: !root.alat; onClicked: root.berikut.f() }
        }
    }

    Kartu {
        visible: root.sisa > 0 && !Store.job && !root.cara
        judul: root.sisa + " momen menunggu dipilih"
        info: Store.moments ? Store.moments.title : ""
        Flow { Layout.fillWidth: true; spacing: 8
            Btn { primary: true; ikon: "cek"; text: "Pilih momennya"; onClicked: Store.page = "Momen" }
            Btn { ikon: "tutup"; text: "Buang daftarnya"; onClicked: Store.call("moments.clear") } }
    }

    Rectangle {
        visible: !!Store.settings.ai_planner && (!!Store.ai.note || Store.ai.waiting > 0 || Store.ai.ok === false)
        Layout.fillWidth: true
        implicitHeight: tg.implicitHeight + 36; radius: 28; color: Theme.panel; border { width: 2; color: Theme.warn }
        RowLayout {
            id: tg
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 22; rightMargin: 22 }
            spacing: 16
            ColumnLayout { spacing: 4; Layout.fillWidth: true
                Txt { text: Store.ai.waiting ? Store.ai.waiting + " klip menunggu AI" : "AI belum bisa dipakai"; bold: true; font.pixelSize: 18; Layout.fillWidth: true }
                Txt { dim: true; font.pixelSize: 14; Layout.fillWidth: true; text: (Store.ai.login ? "Kamu belum masuk akun AI-nya. " : Store.ai.note ? Store.ai.note + ". " : "") + "Klip dilanjutkan sendiri begitu AI bisa dipakai lagi. Tidak ada yang diganti teks bawaan." } }
            Btn { text: Store.ai.login ? "Masuk" : "Coba sekarang"; ikon: Store.ai.login ? "tautan" : "segar"; enabled: !Store.preparing; onClicked: Store.call(Store.ai.login ? "ai.login" : "ai.test") }
        }
    }

    // ---------- sedang bekerja ----------
    Kartu {
        visible: !!Store.job
        ColumnLayout {
            Layout.fillWidth: true; Layout.margins: 14; spacing: 16
            RowLayout { spacing: 16
                Bunga { implicitWidth: 60; implicitHeight: 60; kelopak: 7; putar: !!Store.job; color: Theme.accentSoft
                    Ikon { anchors.centerIn: parent; name: "putar"; size: 28; color: Theme.accent
                        RotationAnimation on rotation { running: !!Store.job && root.visible; loops: Animation.Infinite; from: 0; to: 360; duration: 2400 } } }
                ColumnLayout { spacing: 4; Layout.fillWidth: true
                    Txt { text: Store.jobs.map(j => j.label).join("\n"); bold: true; font.pixelSize: 20; Layout.fillWidth: true }
                    Txt { text: root.catatan ? root.catatan.message : ""; dim: true; font.pixelSize: 14; Layout.fillWidth: true; maximumLineCount: 2; elide: Text.ElideRight } } }
            Txt { text: "Kamu tidak perlu pencet apa-apa. Tunggu saja, nanti klipnya muncul di sini."; font.pixelSize: 15; Layout.fillWidth: true }
            Row { spacing: 8
                Btn { text: "Lihat langkahnya"; ikon: "putar"; onClicked: Store.page = "Alur" }
                Btn { text: Store.jobs.length > 1 ? "Hentikan semua" : "Hentikan"; ikon: "tutup"; danger: true; onClicked: Store.call("run.stop") } }
        }
    }

    // ---------- agent ----------
    Kartu {
        visible: !root.cara
        judul: Store.agent.length ? "Yang dikerjakan agent" : "Suruh lewat percakapan"
        info: Store.agent.length ? "Kamu cukup mengawasi. Sebelum memposting atau menghapus, agent harus minta izinmu." : "Sambungkan Claude, ChatGPT, atau agent lain. Dia yang memilih momen, mengedit, dan memeriksa hasilnya."
        Repeater {
            model: Store.agent.slice(0, 6)
            delegate: RowLayout {
                id: ag
                required property var modelData
                Layout.fillWidth: true; spacing: 12
                Ikon { name: ag.modelData.error ? "tutup" : "cek"; size: 18; color: ag.modelData.error ? Theme.warn : Theme.accent; Layout.alignment: Qt.AlignTop }
                ColumnLayout { Layout.fillWidth: true; spacing: 2
                    Txt { Layout.fillWidth: true; font.pixelSize: 15; text: (ag.modelData.what || ag.modelData.name) + (ag.modelData.n > 1 ? " · " + ag.modelData.n + " kali" : "") }
                    Txt { Layout.fillWidth: true; dim: true; font.pixelSize: 13; maximumLineCount: 2; elide: Text.ElideRight
                        text: ag.modelData.by + " · " + Theme.waktu(ag.modelData.at) + (ag.modelData.error ? " · Belum berhasil: " + ag.modelData.error : "") } }
            }
        }
        Txt { visible: !Store.agent.length; Layout.fillWidth: true; font.pixelSize: 15; text: "Contoh: \"Buatkan satu klip dari live Windah terbaru, pilih momen yang paling lucu.\"" }
        Flow { Layout.fillWidth: true; spacing: 8
            Btn { text: Store.agent.length ? "Atur agent" : "Sambungkan agent"; ikon: "tautan"; primary: !Store.agent.length; onClicked: Store.buka("Pengaturan", "AI") }
            Btn { text: "Salin contoh permintaan"; ikon: "salin"; onClicked: Store.salin("Buatkan satu klip dengan OpenKlip. Pilih sendiri satu momen utuh yang paling kuat, periksa hasilnya, dan jangan diposting dulu.") } }
    }
    Txt { visible: !root.cara && !Store.job; Layout.topMargin: 8; text: "Atau kerjakan sendiri"; bold: true; font.pixelSize: 18 }

    // ---------- pilih cara ----------
    GridLayout {
        visible: !root.cara && !Store.job
        columns: root.width > 760 ? 3 : 1
        columnSpacing: 16; rowSpacing: 16
        Layout.fillWidth: true
        PilihBesar { besar: true; judul: "Aku punya videonya"; ket: "Tempel alamat YouTube, sisanya dikerjakan OpenKlip"; ikon: "tautan"; Layout.preferredWidth: 10; onDipilih: root.cara = "url" }
        PilihBesar { besar: true; judul: "Carikan untukku"; ket: "OpenKlip memeriksa live terbaru dari channel pilihanmu"; ikon: "kilau"; Layout.preferredWidth: 10; onDipilih: root.cara = "kanal" }
        PilihBesar { besar: true; judul: "Unggah video"; ket: "Kirim videomu sendiri ke YouTube, Facebook, dan Instagram"; ikon: "unggah"; Layout.preferredWidth: 10; onDipilih: Store.page = "Unggah" }
    }

    // ---------- dari satu video ----------
    ColumnLayout {
        visible: root.cara === "url" && !Store.job
        Layout.fillWidth: true; spacing: 14
        Langkah { no: 1; judul: "Tempel alamat videonya"; bantu: "Di YouTube, pencet Bagikan lalu Salin link. Kembali ke sini dan pencet Tempel."; sudah: root.alamat; giliran: root.alat && !root.alamat
            Isian { id: url; placeholder: "https://www.youtube.com/watch?v=…"
                pilihan: Btn { text: url.text ? "Hapus" : "Tempel"; ikon: url.text ? "tutup" : "salin"; primary: !url.text; font.pixelSize: 15; onClicked: url.text = url.text ? "" : Store.papan() } }
            Txt { visible: !!url.text.trim() && !root.alamat; color: Theme.warn; font.pixelSize: 14; Layout.fillWidth: true; text: "Itu belum alamat video YouTube. Contohnya https://youtu.be/abc123" } }
        Langkah { no: 2; judul: "Videonya boleh dipakai?"; bantu: "Nyalakan kalau ini videomu sendiri, atau pemiliknya mengizinkan."; sudah: boleh.checked; giliran: root.alat && root.alamat && !boleh.checked
            Saklar { id: boleh; Layout.fillWidth: true; font.pixelSize: 16; text: "Ya, aku boleh memakainya" } }
        Langkah { no: 3; judul: "Buat klipnya"; bantu: root.jumlah ? "Momennya dicari dulu, lalu kamu memilih mana yang dijadikan klip." : "Momen serunya dicari dan diedit sendiri. Biasanya beberapa menit."; giliran: root.alat && root.alamat && boleh.checked
            RowLayout { Layout.fillWidth: true; spacing: 12
                Txt { text: "Berapa klip"; font.pixelSize: 15 }
                Pilih { value: root.jumlah; opsi: [{id: 0, name: "1 klip terbaik"}, {id: 5, name: "Pilih dari 5 momen"}, {id: 10, name: "Pilih dari 10 momen"}, {id: 15, name: "Pilih dari 15 momen"}]; onDipilih: i => root.jumlah = i }
                Item { Layout.fillWidth: true } }
            RowLayout { Layout.fillWidth: true; spacing: 12
                Txt { text: "Ikuti brief"; font.pixelSize: 15 }
                Pilih { value: Store.briefs.some(b => b.id === root.brief) ? root.brief : 0; opsi: [{id: 0, name: "Tanpa brief"}].concat(Store.briefs.map(b => ({id: b.id, name: b.name})), [{id: -1, name: "Brief baru…"}])
                    onDipilih: i => { if (i < 0) { sync(); Store.page = "Brief" } else root.brief = i } }
                Item { Layout.fillWidth: true } }
            Btn { flat2: true; leftPadding: 0; visible: !root.lain && !root.jumlah; text: "Aku mau pilih menitnya sendiri"; onClicked: root.lain = true }
            Isian { id: menit; visible: root.lain && !root.jumlah; label: "Momennya di menit"; placeholder: "12:30" }
            Utama { Layout.fillWidth: true; text: root.jumlah ? "Cari momen" : "Buat klip"; ikon: "kilau"; kurang: !root.alat ? "Pasang alatnya dulu, tombolnya di atas" : !root.alamat ? "Isi langkah 1 dulu: tempel alamat videonya" : !boleh.checked ? "Isi langkah 2 dulu: nyalakan izinnya" : ""; onClicked: root.buat() } }
    }

    // ---------- dari kanal ----------
    ColumnLayout {
        visible: root.cara === "kanal" && !Store.job
        Layout.fillWidth: true; spacing: 14
        Langkah { no: 1; judul: "Pilih channelnya"; bantu: "Pencet namanya. Yang menyala yang dipakai."; sudah: root.adaKanal; giliran: root.alat && !root.adaKanal
            Flow { Layout.fillWidth: true; spacing: 10
                Repeater { model: Store.settings.channels
                    delegate: Btn { required property var modelData; required property int index; text: modelData.name; ikon: modelData.enabled ? "cek" : "tambah"; on: modelData.enabled; onClicked: root.ubahKanal(index, {enabled: !modelData.enabled}) } }
                Btn { flat2: true; text: "Channel lain…"; onClicked: Store.buka("Pengaturan", "Kanal") } } }
        Langkah { no: 2; judul: "Channel mana yang membolehkan?"; bantu: "Nyalakan hanya channel yang memang mengizinkan videonya dijadikan klip."; sudah: root.izin; giliran: root.alat && root.adaKanal && !root.izin
            Repeater { model: Store.settings.channels.length
                delegate: Saklar { required property int index; readonly property var c: Store.settings.channels[index] || ({}); visible: !!c.enabled; Layout.fillWidth: true; font.pixelSize: 16; text: c.name || ""; checked: c.media_policy === "yt_dlp_allowed"; onDiubah: on => root.ubahKanal(index, {media_policy: on ? "yt_dlp_allowed" : "local_only"}) } } }
        Langkah { no: 3; judul: "Cari klipnya"; bantu: "Satu momen terbaik dari live terbaru dijadikan klip."; giliran: root.alat && root.izin
            Saklar { Layout.fillWidth: true; text: "Ulangi sendiri tiap " + Store.settings.schedule_minutes + " menit"; checked: !!Store.settings.schedule_enabled; onDiubah: on => { if (!Store.simpan({schedule_enabled: on})) checked = !on } }
            Utama { Layout.fillWidth: true; text: "Cari klip sekarang"; ikon: "kilau"; kurang: !root.alat ? "Pasang alatnya dulu, tombolnya di atas" : !root.adaKanal ? "Isi langkah 1 dulu: pilih channel" : !root.izin ? "Isi langkah 2 dulu: nyalakan izin satu channel" : ""; onClicked: { if (Store.call("run.now") !== undefined) root.cara = "" } } }
    }

    Kartu {
        visible: Store.news.length > 0 && !root.cara
        judul: "Kabar klipmu"
        aksi: Btn { text: "Tandai sudah dibaca"; flat2: true; onClicked: Store.call("news.seen") }
        Repeater {
            model: Store.news.slice(0, 4)
            delegate: RowLayout {
                id: kb
                required property var modelData
                Layout.fillWidth: true; spacing: 12
                Ikon { name: kb.modelData.good ? "cek" : "kurang"; color: kb.modelData.good ? Theme.ok : Theme.warn; size: 18; Layout.alignment: Qt.AlignTop; Layout.topMargin: 2 }
                ColumnLayout { spacing: 2; Layout.fillWidth: true
                    Txt { text: kb.modelData.title; bold: true; font.pixelSize: 14; Layout.fillWidth: true }
                    Txt { text: kb.modelData.body; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
                    Txt { visible: !kb.modelData.good; text: "Sudah dicatat di saran.md supaya AI memperbaikinya di klip berikutnya"; font.pixelSize: 13; Layout.fillWidth: true } }
                Btn { text: "Lihat"; visible: !!kb.modelData.clip_id; onClicked: { Store.draft = {klip: kb.modelData.clip_id}; Store.page = "Klip" } }
            }
        }
    }
    Kartu {
        visible: Store.clips.length > 0 && !root.cara
        judul: root.siap.length ? root.siap.length + " klip siap. Pencet untuk menonton" : "Klip terakhir"
        aksi: Btn { text: "Semua klip"; flat2: true; onClicked: Store.page = "Klip" }
        jarak: 2
        Repeater {
            model: Store.clips.slice(0, 5)
            delegate: Rectangle {
                id: kl
                required property var modelData
                Layout.fillWidth: true; implicitHeight: 56; radius: 10
                color: hl.hovered || activeFocus ? Theme.hover : "transparent"
                activeFocusOnTab: true
                Accessible.role: Accessible.Button; Accessible.name: judulnya.text
                function buka() { Store.draft = {klip: modelData.id}; Store.page = "Klip" }
                Keys.onReturnPressed: buka()
                HoverHandler { id: hl; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: kl.buka() }
                RowLayout { anchors { fill: parent; leftMargin: 8; rightMargin: 8 } spacing: 12
                    Bunga { implicitWidth: 38; implicitHeight: 38; color: Theme.accentSoft; Ikon { anchors.centerIn: parent; name: "main"; size: 16; color: Theme.accent } }
                    Txt { id: judulnya; text: kl.modelData.title || "Tanpa judul"; font.pixelSize: 14; Layout.fillWidth: true; elide: Text.ElideRight; wrapMode: Text.NoWrap }
                    Txt { text: Theme.waktu(kl.modelData.created_at); dim: true; font.pixelSize: 12 }
                    Pill { text: kl.modelData.label; kind: dari(kl.modelData.status) } }
            }
        }
    }
}
