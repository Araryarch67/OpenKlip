import QtQuick
import QtQuick.Layouts
import openklip

ColumnLayout {
    id: root
    spacing: 16
    PilihBerkas { id: klien; jenis: "data"; onDipilih: p => { if (Store.call("accounts.google_app", {path: p}) !== undefined) { yt.ulangi = false; yt.sambung() } } }
    AkunLangsung {
        id: yt
        visible: Store.sendiri
        aplikasi: "google"; platform: ["youtube"]
        judul: "YouTube"
        info: "Gratis. Video dikirim langsung dari komputer ini ke kanalmu, tanpa server perantara."
        siapkan: "Google meminta tiap pengunggah memakai aplikasi terdaftar. Buat sekali saja, gratis, sekitar sepuluh menit."
        langkah: [
            {t: "Buat proyek baru di Google Cloud. Namanya bebas.", url: "https://console.cloud.google.com/projectcreate"},
            {t: "Nyalakan YouTube Data API v3 di proyek itu.", url: "https://console.cloud.google.com/apis/library/youtube.googleapis.com"},
            {t: "Isi nama aplikasi dan email, pilih External, lalu tekan Publish app. Tanpa Publish app, sambungannya putus tiap 7 hari.", url: "https://console.cloud.google.com/auth/audience"},
            {t: "Buat klien dengan jenis Desktop app, lalu unduh berkas JSON-nya.", url: "https://console.cloud.google.com/auth/clients"},
            {t: "Pilih berkas JSON tadi di bawah. Saat masuk, Google memberi tahu aplikasinya belum diverifikasi. Itu aplikasi buatanmu sendiri, jadi tekan Advanced lalu lanjutkan."}
        ]
        Btn { text: "Pilih berkas JSON"; ikon: "unggah"; primary: true; onClicked: klien.open() }
    }
    AkunLangsung {
        id: fb
        visible: Store.sendiri
        aplikasi: "meta"; platform: ["facebook", "instagram"]
        judul: "Facebook dan Instagram"
        info: "Untuk Halaman Facebook, dan akun Instagram profesional yang terhubung ke Halaman itu."
        siapkan: "Meta juga meminta aplikasi terdaftar. Gratis, dan cukup dibuat sekali."
        langkah: [
            {t: "Buat aplikasi di Meta for Developers, lalu tambahkan Facebook Login dan izin untuk Halaman serta Instagram.", url: "https://developers.facebook.com/apps/"},
            {t: "Ubah aplikasinya ke mode Live. Selama masih mode Development, postingannya hanya terlihat olehmu."},
            {t: "Salin App ID dan App secret dari App settings, bagian Basic, ke sini."}
        ]
        Isian { id: mid; label: "App ID" }
        Isian { id: mse; label: "App secret"; rahasia: true; bantu: "Disimpan di penyimpanan kredensial sistem, tidak di berkas aplikasi" }
        Btn { text: "Simpan dan sambungkan"; primary: true; enabled: mid.text.trim() && mse.text.trim()
            onClicked: if (Store.call("accounts.meta_app", {app_id: mid.text, secret: mse.text}) !== undefined) { mid.text = ""; mse.text = ""; fb.ulangi = false; fb.sambung() } }
    }
    Kartu {
        judul: "Posting otomatis"
        readonly property int tujuan: Object.keys((Store.sendiri ? Store.settings.accounts : Store.settings.openpost_accounts) || {}).length
        Saklar { text: "Klip yang jadi langsung diposting"; checked: !!Store.settings.publishing_enabled; enabled: checked || parent.parent.tujuan > 0; Layout.fillWidth: true; onDiubah: on => { if (!Store.simpan({publishing_enabled: on})) checked = !on } }
        Txt { text: parent.parent.tujuan ? "Biarkan mati dulu sampai kamu puas dengan hasil klipnya. Selama mati, kamu tetap bisa memposting satu per satu dari halaman Klip." : "Sambungkan minimal satu akun dulu."; dim: true; font.pixelSize: 13; Layout.fillWidth: true }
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
