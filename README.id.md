# iPodConvert

[English](README.md) | **Bahasa Indonesia**

Mengubah koleksi musik FLAC menjadi ALAC, AAC, atau MP3 yang siap diputar di iPod, untuk Windows.

> Versi beta. Tidak berafiliasi dengan, tidak didukung, dan tidak disponsori oleh Apple. iPod adalah merek dagang Apple Inc.

![Memilih album dan lagu](docs/library.png)

| Detail file | Info Lagu |
|---|---|
| ![Detail file](docs/details.png) | ![Info Lagu](docs/get-info.png) |

## Fitur

- ALAC (16-bit, maksimal 48 kHz), AAC-LC, atau MP3, dengan profil untuk setiap generasi iPod
- Sampul album diperkecil menjadi JPEG baseline (bawaan 400 px)
- Nama file dan tag dipertahankan, dengan pilihan susunan folder `Artis / Tahun - Album`
- **Rapikan tag untuk iPod**: artis tamu dipindahkan ke judul, dan album bernama umum seperti *Greatest Hits*
  diberi nama artis
- Konversi satu album penuh atau lagu tertentu saja
- Melihat detail file; mengubah tag, sampul, dan lirik file FLAC; mengganti nama file dan folder album
- Bahasa Inggris dan Indonesia, empat tema
- Pembaruan FFmpeg dari dalam aplikasi (opsional)

iPodConvert hanya mengonversi file di komputer Anda. Salin hasilnya ke iPod dengan iTunes, Apple Devices, atau
[ZenPod](https://github.com/ishiichan-dayo/ZenPod).

Konversi tidak pernah mengubah file sumber. **Info Lagu** dan **Ganti Nama** mengubah file asli, dan hanya saat Anda
menyimpannya.

## Pemasangan

Unduh installer dari [Releases](../../releases), lalu jalankan. FFmpeg sudah disertakan.
Untuk menghapus aplikasi, buka Pengaturan Windows, menu *Aplikasi*.

Installer belum ditandatangani, sehingga Windows SmartScreen dapat menampilkan peringatan. Klik *More info*, lalu
*Run anyway*.

## Membangun dari kode sumber

Kebutuhan: Windows 10 atau 11, [Rust](https://rustup.rs) dengan toolchain MSVC, Python 3, dan
[Inno Setup 6](https://jrsoftware.org/isinfo.php).

1. Unduh `ffmpeg-release-essentials.7z` dari [gyan.dev](https://www.gyan.dev/ffmpeg/builds/).
2. Salin `ffmpeg.exe`, `ffprobe.exe`, `LICENSE`, dan `README.txt` ke `vendor\ffmpeg`.
3. Jalankan `.\build_rust.ps1`. Installer dibuat di folder `release\`.

## Penandatanganan kode

Lihat [Code signing policy](README.md#code-signing-policy) (bahasa Inggris).

## Privasi

Aplikasi ini tidak mengirim informasi apa pun ke sistem lain di jaringan, kecuali diminta secara khusus oleh pengguna
atau orang yang memasang atau mengoperasikannya.

Satu-satunya akses jaringan adalah saat Anda memeriksa atau memasang pembaruan FFmpeg dari Pengaturan, yang
menghubungi [gyan.dev](https://www.gyan.dev/ffmpeg/builds/) (beserta server unduhan tujuannya). Tautan di tab
*Tentang* dibuka di peramban web Anda.

## Kredit

- [ZenPod](https://github.com/ishiichan-dayo/ZenPod) karya ishiichan-dayo (GPL-3.0): inspirasi alur kerja, setelan
  AAC yang aman untuk iPod, dan tata letak jendela info. Kodenya tidak disalin.
- [FFmpeg](https://ffmpeg.org) (GPL-3.0), build dari [gyan.dev](https://www.gyan.dev/ffmpeg/builds/), termasuk
  LAME (LGPL)
- [Tauri](https://tauri.app) dan pustaka Rust yang tercantum di folder `licenses` hasil pemasangan
- [Inno Setup](https://jrsoftware.org/isinfo.php)
- Loader Microsoft Edge WebView2 (lisensi gaya BSD)

Teks lisensi lengkap ikut terpasang di folder `licenses`. Kode sumber FFmpeg yang disertakan dilampirkan pada
setiap rilis.

## Lisensi

Kode sumber iPodConvert dirilis dengan [Lisensi MIT](LICENSE). Installer juga menyertakan FFmpeg, program terpisah
berlisensi GPL-3.0; teks lisensinya ada di folder `licenses` hasil pemasangan.
