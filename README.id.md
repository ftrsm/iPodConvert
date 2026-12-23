# iPodConvert

[English](README.md) | **Bahasa Indonesia**

Mengubah koleksi musik FLAC menjadi ALAC, AAC, atau MP3 yang siap diputar di iPod, untuk Windows, macOS, dan Linux.

> Versi beta. Tidak berafiliasi dengan, tidak didukung, dan tidak disponsori oleh Apple. iPod adalah merek dagang Apple Inc.

![Memilih album dan lagu](docs/library.png)

| Detail file | Info Lagu |
|---|---|
| ![Detail file](docs/details.png) | ![Info Lagu](docs/get-info.png) |

| Tema warna iPod: Pink | Tema warna iPod: Space Gray |
|---|---|
| ![Pink](docs/theme-pink.png) | ![Space Gray](docs/theme-space.png) |

**Tampilan awal**

![Tampilan awal](docs/welcome.png)

## Fitur

- ALAC (16-bit, maksimal 48 kHz), AAC-LC, atau MP3, dengan profil untuk setiap generasi iPod
- Sampul album diperkecil menjadi JPEG baseline (bawaan 400 px)
- Nama file dan tag dipertahankan, dengan pilihan susunan folder `Artis / Tahun - Album`
- **Rapikan tag untuk iPod**: artis tamu dipindahkan ke judul, dan album bernama umum seperti *Greatest Hits*
  diberi nama artis
- Konversi satu album penuh atau lagu tertentu saja
- Tambah beberapa folder sekaligus; setiap dibuka daftarnya kosong, dan iPod dipilih dulu sebelum mengonversi
- *Simpan ke* terisi otomatis (`Music/iPodConvert`), dan bisa diganti kapan saja
- Melihat detail file; mengubah tag, sampul, dan lirik file FLAC; mengganti nama file dan folder album
- Meteran kapasitas: melihat apakah pilihan Anda muat di iPod (opsional)
- Kolom Status untuk lagu yang sudah dikonversi, dan tombol *Pilih yang baru*
- Spek file hasil tampil di layar utama, sampul album kecil
- Bahasa Inggris dan Indonesia, tema klasik dan tema warna iPod
- Cek versi baru (bisa dimatikan)
- Pembaruan FFmpeg dari dalam aplikasi (Windows, opsional)

iPodConvert hanya mengonversi file di komputer Anda. Salin hasilnya ke iPod dengan iTunes, Apple Devices, atau
[ZenPod](https://github.com/ishiichan-dayo/ZenPod).

Konversi tidak pernah mengubah file sumber. **Info Lagu** dan **Ganti Nama** mengubah file asli, dan hanya saat Anda
menyimpannya.

## Pemasangan

Unduh file sesuai sistem Anda dari [Releases](../../releases).

| Sistem | File | FFmpeg |
|---|---|---|
| Windows 10 atau 11 (64-bit) | `iPodConvert-Setup-*.exe` | disertakan |
| macOS 11 Big Sur atau lebih baru, Apple Silicon | `iPodConvert_*_aarch64.dmg` | disertakan |
| macOS 11 Big Sur atau lebih baru, Intel | `iPodConvert_*_x64.dmg` | disertakan |
| Ubuntu 22.04, Debian 12, Linux Mint 21 atau lebih baru (64-bit) | `iPodConvert_*_amd64.deb` | dipasang otomatis |

- **Windows** memerlukan Microsoft Edge [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), yang
  sudah ada di Windows 11 dan Windows 10 yang rutin diperbarui. Installer belum ditandatangani, jadi SmartScreen
  dapat memperingatkan: klik *More info*, lalu *Run anyway*. Hapus aplikasi lewat Pengaturan Windows, *Aplikasi*.
- **macOS** belum ditandatangani Apple. Setelah diblokir saat pertama dibuka, buka *System Settings > Privacy &
  Security*, lalu pilih *Open Anyway*.
- **macOS dan Linux** masih percobaan: lolos uji konversi otomatis, tetapi belum dicoba di komputer asli.

Kolom *Status* dan meteran hanya mencatat lagu yang dikonversi sejak versi 0.10.0. Untuk hasil lama, konversi sekali
lagi: file yang sudah ada akan dilewati.

## Membangun dari kode sumber

Paket macOS dan Linux dibuat oleh [alur rilis](.github/workflows/release.yml).
Untuk Windows, kebutuhan: Windows 10 atau 11, [Rust](https://rustup.rs) dengan toolchain MSVC, Python 3, dan
[Inno Setup 6](https://jrsoftware.org/isinfo.php).

1. Unduh `ffmpeg-release-essentials.7z` dari [gyan.dev](https://www.gyan.dev/ffmpeg/builds/).
2. Salin `ffmpeg.exe`, `ffprobe.exe`, `LICENSE`, dan `README.txt` ke `vendor\ffmpeg`.
3. Jalankan `.\build_rust.ps1`. Installer dibuat di folder `release\`.

## Penandatanganan kode

Lihat [Code signing policy](README.md#code-signing-policy) (bahasa Inggris).

## Privasi

Aplikasi ini tidak mengirim informasi apa pun ke sistem lain di jaringan, kecuali diminta secara khusus oleh pengguna
atau orang yang memasang atau mengoperasikannya.

Aplikasi hanya memakai jaringan dalam hal berikut:

- **Cek versi baru**: saat aplikasi dibuka (bisa dimatikan di *Pengaturan > Tentang*) dan saat tombolnya diklik,
  aplikasi menanyakan rilis terbaru repositori ini ke GitHub. Pembaruan diunduh hanya setelah Anda setuju.
- **Pembaruan FFmpeg** (Windows): menghubungi [gyan.dev](https://www.gyan.dev/ffmpeg/builds/) beserta server unduhan
  tujuannya.

Tautan di tab *Tentang* dibuka di peramban web Anda.

## Kredit

- [ZenPod](https://github.com/ishiichan-dayo/ZenPod) karya ishiichan-dayo (GPL-3.0): inspirasi alur kerja, setelan
  AAC yang aman untuk iPod, dan tata letak jendela info. Kodenya tidak disalin.
- [FFmpeg](https://ffmpeg.org) (GPL-3.0), build dari [gyan.dev](https://www.gyan.dev/ffmpeg/builds/), termasuk
  LAME (LGPL), untuk Windows; build statis macOS dari [Martin Riedl](https://ffmpeg.martin-riedl.de)
- [Tauri](https://tauri.app) dan pustaka Rust yang tercantum di folder `licenses` hasil pemasangan
- [Inno Setup](https://jrsoftware.org/isinfo.php)
- Loader Microsoft Edge WebView2 (lisensi gaya BSD)

Teks lisensi lengkap ikut terpasang di folder `licenses`. Kode sumber FFmpeg yang disertakan dilampirkan pada
setiap rilis.

## Lisensi

Kode sumber iPodConvert dirilis dengan [Lisensi MIT](LICENSE). Installer juga menyertakan FFmpeg, program terpisah
berlisensi GPL-3.0; teks lisensinya ada di folder `licenses` hasil pemasangan.
