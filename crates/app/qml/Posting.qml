import QtQuick
import QtQuick.Layouts
import openklip

ColumnLayout {
    id: root
    spacing: 16
    AkunLangsung {
        visible: Store.sendiri
        aplikasi: "google"; platform: ["youtube"]
        judul: "YouTube"
        info: "Gratis. Video dikirim langsung dari komputer ini ke channelmu, tanpa server perantara."
        siapkan: "Sekali saja, sekitar lima menit. Kupandu sampai tersambung."
    }
    AkunLangsung {
        visible: Store.sendiri
        aplikasi: "meta"; platform: ["facebook"]
        judul: "Facebook"
        info: "Untuk Halaman Facebook, bukan akun pribadi. Klip dikirim sebagai Reels, paling lama 90 detik."
        siapkan: "Lebih panjang dari YouTube, tapi cukup sekali. Kupandu satu per satu."
    }
    AkunLangsung {
        visible: Store.sendiri
        aplikasi: "meta"; platform: ["instagram"]
        judul: "Instagram"
        info: "Untuk akun profesional yang terhubung ke Halaman Facebook. Halamannya tidak ikut dipakai memposting."
        siapkan: "Kalau Facebook sudah pernah diatur, tinggal masuk. Kupandu satu per satu."
    }
    Kartu {
        judul: "Posting otomatis"
        readonly property int tujuan: Object.keys((Store.sendiri ? Store.settings.accounts : Store.settings.openpost_accounts) || {}).length
        id: oto
        Saklar { text: "Lewati revisi, langsung posting"; Layout.fillWidth: true; checked: !!Store.settings.publishing_enabled; onDiubah: on => { if (!Store.simpan({publishing_enabled: on})) checked = !on } }
        Txt { text: !Store.settings.publishing_enabled ? "Klip menunggu di halaman Klip. Tonton, revisi kalau perlu, lalu pencet Posting." : oto.tujuan ? "Klip baru langsung diposting begitu selesai. Matikan kalau mau menonton atau merevisinya dulu." : "Klip baru akan langsung diposting setelah ada akun yang tersambung. Matikan kalau mau menontonnya dulu."; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
        RowLayout {
            Txt { text: "Privasi YouTube"; dim: true; Layout.preferredWidth: 150 }
            Pilih { value: Store.settings.youtube_privacy; opsi: [{id: "public", name: "Publik"}, {id: "unlisted", name: "Tidak publik"}, {id: "private", name: "Pribadi"}]; onDipilih: i => Store.simpan({youtube_privacy: i}) }
        }
        Txt { visible: Store.settings.youtube_privacy === "public"; text: "Untuk uji pertama, pilih Tidak publik supaya hanya orang yang punya link-nya yang bisa menonton."; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
    }
    Kartu {
        judul: "Lewat server OpenPost"
        info: "Tidak wajib. Hanya untuk yang sudah memakai OpenPost, misalnya demi inbox dan link pendek."
        Saklar { text: "Pakai OpenPost untuk memposting"; checked: !Store.sendiri; Layout.fillWidth: true; onDiubah: on => { if (!Store.simpan({posting_engine: on ? "openpost" : "openklip"})) checked = !on } }
    }
    Loader { Layout.fillWidth: true; active: !Store.sendiri; visible: active; source: "LewatOpenPost.qml" }
}
