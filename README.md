# iPodConvert

**English** | [Bahasa Indonesia](README.id.md)

Convert FLAC music libraries to iPod-ready ALAC, AAC or MP3 on Windows.

> Beta. Not affiliated with, endorsed by or sponsored by Apple. iPod is a trademark of Apple Inc.

![Picking albums and single songs](docs/library.png)

| File details | Get Info |
|---|---|
| ![File details](docs/details.png) | ![Get Info](docs/get-info.png) |

## Features

- ALAC (16-bit, up to 48 kHz), AAC-LC or MP3, with presets for every iPod generation
- Album art resized to baseline JPEG (400 px by default)
- Keeps file names and tags, optionally arranged as `Artist / Year - Album`
- "Tidy up for iPod": featured artists move to the title, generic albums such as *Greatest Hits* get the artist name
- Convert whole albums or selected songs
- View file details; edit tags, artwork and lyrics of FLAC files; rename files and album folders
- English and Indonesian, four themes
- Optional FFmpeg update from inside the app

iPodConvert converts files on your computer. Copy the results to your iPod with iTunes, Apple Devices or
[ZenPod](https://github.com/ishiichan-dayo/ZenPod).

Converting never changes your source files. **Get Info** and **Rename** do, and only when you save.

## Install

Download the installer from [Releases](../../releases) and run it. FFmpeg is included.
Uninstall it from Windows Settings, *Apps*.

## Build from source

Requirements: Windows 10 or 11, [Rust](https://rustup.rs) with the MSVC toolchain, Python 3 and
[Inno Setup 6](https://jrsoftware.org/isinfo.php).

1. Download `ffmpeg-release-essentials.7z` from [gyan.dev](https://www.gyan.dev/ffmpeg/builds/).
2. Copy `ffmpeg.exe`, `ffprobe.exe`, `LICENSE` and `README.txt` from it into `vendor\ffmpeg`.
3. Run `.\build_rust.ps1`. The installer is written to `release\`.

## Code signing policy

Current releases are **not signed yet**, so Windows SmartScreen may warn you. An application to
SignPath Foundation is planned. Signed releases will use:

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

Team roles:

- Committers and reviewers: [@ftrsm](https://github.com/ftrsm)
- Approvers: [@ftrsm](https://github.com/ftrsm)

## Privacy

This program will not transfer any information to other networked systems unless specifically requested by
the user or the person installing or operating it.

The only network access is **Settings > Check for update / Download and install**, which contacts
[gyan.dev](https://www.gyan.dev/ffmpeg/builds/) (and the download host it redirects to) to get FFmpeg.
Links in the *About* tab open in your web browser.

## Credits

- [ZenPod](https://github.com/ishiichan-dayo/ZenPod) by ishiichan-dayo (GPL-3.0): workflow inspiration,
  iPod-safe AAC settings and the layout of the info dialogs. No code is copied from it.
- [FFmpeg](https://ffmpeg.org) (GPL-3.0), build by [gyan.dev](https://www.gyan.dev/ffmpeg/builds/),
  including LAME (LGPL)
- [Tauri](https://tauri.app) and the Rust libraries listed in the installed `licenses` folder
- [Inno Setup](https://jrsoftware.org/isinfo.php)
- Microsoft Edge WebView2 loader (BSD-style license)

Full license texts are installed in the `licenses` folder. The source code of the bundled FFmpeg is attached to
each release.

## License

The iPodConvert source code is released under the [MIT License](LICENSE). The installer also ships FFmpeg,
which is a separate program under GPL-3.0; its license text is in the installed `licenses` folder.
