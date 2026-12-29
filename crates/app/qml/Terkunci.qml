import QtQuick
import openklip

Kosong {
    ikon: "tautan"
    judul: "Hubungkan akun medsos dulu"
    isi: "Halaman ini mengambil data dari OpenPost. Cukup sekali masuk, setelah itu tersambung terus."
    tombol: "Hubungkan"
    visible: !Store.openpost.connected || !Store.settings.openpost_workspace_id
    onKlik: Store.buka("Pengaturan", "Posting")
}
