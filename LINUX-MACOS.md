# Versi Linux dan macOS (percobaan)

**Belum pernah di-compile atau dijalankan di Linux maupun macOS.** Compile pertama terjadi di GitHub.

## Cara mengunggah (kalau sudah ada yang minta)

```powershell
cd E:\CLAUDE_ONLY\SW_ONLY\iPodConvert-linux-mac
```

```powershell
git add .
```

```powershell
git commit -m "Add Linux and macOS builds"
```

```powershell
git push -u origin linux-mac
```

Ini cabang (branch) terpisah. Versi Windows di `main` dan rilisnya tidak berubah.

Buka tab **Actions**, pilih **linux-macos**, tunggu sampai selesai. File `.deb` dan `.dmg` ada di bagian
**Artifacts**. Kalau merah, salin pesannya ke Claude.

Setelah ada penguji yang bilang lancar, baru lampirkan filenya ke rilis dan gabungkan cabang ini ke `main`.

## Bedanya dengan versi Windows

- FFmpeg tidak disertakan. Linux: `.deb` memasangnya otomatis. macOS: `brew install ffmpeg`.
- Tidak ada pembaruan FFmpeg dari dalam aplikasi.
- Linux: "Buka di pengelola file" membuka foldernya saja, tanpa memilih file.
- macOS: aplikasi belum ditandatangani Apple, jadi saat pertama dibuka akan diblokir. Buka
  **System Settings > Privacy & Security**, lalu pilih **Open Anyway**.
- Linux hanya `.deb` (Ubuntu, Debian, Mint). Distro lain belum disiapkan.
