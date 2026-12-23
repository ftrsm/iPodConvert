# iPodConvert

**English** | [Bahasa Indonesia](README.id.md)

Convert FLAC music libraries to iPod-ready ALAC, AAC or MP3 on Windows, macOS and Linux.

> Beta. Not affiliated with, endorsed by or sponsored by Apple. iPod is a trademark of Apple Inc.

![Picking albums and single songs](docs/library.png)

| File details | Get Info |
|---|---|
| ![File details](docs/details.png) | ![Get Info](docs/get-info.png) |

| iPod color themes: Pink | iPod color themes: Space Gray |
|---|---|
| ![Pink](docs/theme-pink.png) | ![Space Gray](docs/theme-space.png) |

**First start**

![First start](docs/welcome.png)

## Features

- ALAC (16-bit, up to 48 kHz), AAC-LC or MP3, with presets for every iPod generation
- Album art resized to baseline JPEG (400 px by default)
- Keeps file names and tags, optionally arranged as `Artist / Year - Album`
- "Tidy up for iPod": featured artists move to the title, generic albums such as *Greatest Hits* get the artist name
- Convert whole albums or selected songs
- Add several folders at once; each start begins with an empty list, and you pick your iPod before converting
- *Save to* is filled in automatically (`Music/iPodConvert`); change it any time
- View file details; edit tags, artwork and lyrics of FLAC files; rename files and album folders
- Capacity meter: see whether your selection fits on your iPod (optional)
- Status column showing what is already converted, plus a *Select new* button
- Output specs shown on the main screen, small album covers
- English and Indonesian, classic themes and iPod color themes
- Check for new versions (can be turned off)
- Optional FFmpeg update from inside the app (Windows)

iPodConvert converts files on your computer. Copy the results to your iPod with iTunes, Apple Devices or
[ZenPod](https://github.com/ishiichan-dayo/ZenPod).

Converting never changes your source files. **Get Info** and **Rename** do, and only when you save.

## Install

Download the file for your system from [Releases](../../releases).

| System | File | FFmpeg |
|---|---|---|
| Windows 10 or 11 (64-bit) | `iPodConvert-Setup-*.exe` | included |
| macOS 11 Big Sur or later, Apple Silicon | `iPodConvert_*_aarch64.dmg` | included |
| macOS 11 Big Sur or later, Intel | `iPodConvert_*_x64.dmg` | included |
| Ubuntu 22.04, Debian 12, Linux Mint 21 or later (64-bit) | `iPodConvert_*_amd64.deb` | installed automatically |

- **Windows** needs Microsoft Edge [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), already
  present on Windows 11 and up-to-date Windows 10. Uninstall from Windows Settings, *Apps*.
- **macOS** builds are not signed by Apple. After the first blocked launch, open *System Settings > Privacy &
  Security* and choose *Open Anyway*.
- **macOS and Linux** builds are experimental: they pass an automated conversion test but have not been tried on
  real machines yet.

The *Status* column and capacity meter track songs converted with version 0.10.0 or later. To mark older output,
convert it once more: existing files are skipped.

## Build from source

macOS and Linux packages are built by [the release workflow](.github/workflows/release.yml).
For Windows, requirements: Windows 10 or 11, [Rust](https://rustup.rs) with the MSVC toolchain, Python 3 and
[Inno Setup 6](https://jrsoftware.org/isinfo.php).

1. Download `ffmpeg-release-essentials.7z` from [gyan.dev](https://www.gyan.dev/ffmpeg/builds/).
2. Copy `ffmpeg.exe`, `ffprobe.exe`, `LICENSE` and `README.txt` from it into `vendor\ffmpeg`.
3. Run `.\build_rust.ps1`. The installer is written to `release\`.

## Code signing policy

Current releases are **not signed yet**, so Windows SmartScreen may warn you. An application to
SignPath Foundation is planned. Signed releases will use:

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

## Privacy

This program will not transfer any information to other networked systems unless specifically requested by
the user or the person installing or operating it.

The app uses the network in these cases only:

- **Check for new version**: on start-up (turn it off in *Settings > About*) and when you click the button, it asks
  GitHub for the latest release of this repository. An update is downloaded only after you accept it.
- **FFmpeg update** (Windows): *Settings > Check for update* contacts [gyan.dev](https://www.gyan.dev/ffmpeg/builds/)
  and the download host it redirects to.

Links in the *About* tab open in your web browser.

## Credits

- [ZenPod](https://github.com/ishiichan-dayo/ZenPod) by ishiichan-dayo (GPL-3.0): workflow inspiration,
  iPod-safe AAC settings and the layout of the info dialogs. No code is copied from it.
- [FFmpeg](https://ffmpeg.org) (GPL-3.0), build by [gyan.dev](https://www.gyan.dev/ffmpeg/builds/),
  including LAME (LGPL), for Windows; static macOS build by [Martin Riedl](https://ffmpeg.martin-riedl.de)
- [Tauri](https://tauri.app) and the Rust libraries listed in the installed `licenses` folder
- [Inno Setup](https://jrsoftware.org/isinfo.php)
- Microsoft Edge WebView2 loader (BSD-style license)

Full license texts are installed in the `licenses` folder. The source code of the bundled FFmpeg is attached to
each release.

## License

The iPodConvert source code is released under the [MIT License](LICENSE). The installer also ships FFmpeg,
which is a separate program under GPL-3.0; its license text is in the installed `licenses` folder.
