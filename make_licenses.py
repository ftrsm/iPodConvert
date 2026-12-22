"""Kumpulkan lisensi semua yang ikut di installer versi Rust ke build/licenses."""
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

root = Path(__file__).parent
# tanpa argumen = Windows. Linux/macOS tidak membawa FFmpeg maupun loader WebView2.
target = sys.argv[1] if len(sys.argv) > 1 else "x86_64-pc-windows-msvc"
windows = "windows" in target
out = root / "build" / "licenses"
shutil.rmtree(out, ignore_errors=True)
out.mkdir(parents=True)

if windows:
    shutil.copy(root / "vendor" / "ffmpeg" / "LICENSE", out / "FFmpeg-GPL-3.0.txt")
    shutil.copy(root / "vendor" / "ffmpeg" / "README.txt", out / "FFmpeg-build-README.txt")
    shutil.copy(root / "installer" / "notices" / "WebView2Loader-LICENSE.txt", out)

    # GPL: sebutkan persis versi FFmpeg yang dibagikan dan di mana sumbernya
    build = (root / "vendor" / "ffmpeg" / "README.txt").read_text(encoding="utf-8", errors="replace")
    version = re.search(r"Version:\s*(\S+)", build)[1]
    commit = re.search(r"Source Code:\s*\S+/commit/(\w+)", build)[1]
    (out / "FFmpeg-SOURCE.txt").write_text(
        f"ffmpeg.exe and ffprobe.exe: version {version}, GPL-3.0, unmodified build from https://www.gyan.dev/ffmpeg/builds/\n\n"
        f"FFmpeg source code of this exact version:\n  https://github.com/FFmpeg/FFmpeg/archive/{commit}.tar.gz\n"
        "  The same archive is attached to each iPodConvert release:\n  https://github.com/ftrsm/iPodConvert/releases\n\n"
        "The libraries built into these programs (including x264, x265 and LAME) and their versions are listed in\n"
        "FFmpeg-build-README.txt; their source code is published by their own projects.\n"
        "If you cannot get any of this source code, open an issue at https://github.com/ftrsm/iPodConvert/issues\n",
        encoding="utf-8")
(out / "README.txt").write_text(
    "iPodConvert - ftrsm.github.io\n\n"
    "With thanks to:\n"
    "- ZenPod by ishiichan-dayo (GPL-3.0): workflow inspiration and iPod-safe AAC settings.\n"
    "  https://github.com/ishiichan-dayo/ZenPod\n"
    + ("- FFmpeg (GPL-3.0), build by gyan.dev, including LAME (LGPL) for MP3.\n"
       "  Source code: https://ffmpeg.org/download.html and https://www.gyan.dev/ffmpeg/builds/\n" if windows else
       ("- FFmpeg (GPL), static build by Martin Riedl (https://ffmpeg.martin-riedl.de), including LAME (LGPL).\n"
        "  Source code of this version is attached to the iPodConvert release; build scripts:\n"
        "  https://git.martin-riedl.de/ffmpeg/build-script\n" if "apple" in target else
        "- FFmpeg, installed separately through your system (not included in this package).\n")) +
    "- Rust, Tauri and the libraries listed in RUST-LIBRARIES.txt.\n"
    + ("- Inno Setup by Jordan Russell and Martijn Laan (installer).\n" if windows else ""),
    encoding="utf-8")

meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", target,
     "--manifest-path", str(root / "rust" / "Cargo.toml")],
    capture_output=True, check=True).stdout)
lines, texts, missing, mpl = [], {}, [], []
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if p["name"] == "ipodconvert":
        continue
    lines.append(f"{p['name']} {p['version']} - {p['license'] or 'see package'} - {p['repository'] or ''}")
    if "MPL" in (p["license"] or ""):
        mpl.append(f"{p['name']} {p['version']}: https://crates.io/api/v1/crates/{p['name']}/{p['version']}/download")
    found = False
    for f in Path(p["manifest_path"]).parent.iterdir():
        if f.is_file() and f.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "UNLICENSE")):
            texts.setdefault(f.read_text(encoding="utf-8", errors="replace"), []).append(p["name"])
            found = True
    if not found:
        missing.append(p)
# beberapa pustaka tidak membawa berkas lisensi: pakai teks baku + nama pembuatnya
MIT = ("MIT License\n\nCopyright (c) {owner}\n\nPermission is hereby granted, free of charge, to any person obtaining a copy "
       "of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, "
       "including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell "
       "copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following "
       "conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial "
       "portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, "
       "INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. "
       "IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN "
       "ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER "
       "DEALINGS IN THE SOFTWARE.\n")


def standard(start):
    """Ambil teks lisensi baku dari pustaka lain yang membawanya."""
    return next(t for t, _ in texts.items() if start in t)


apache = standard("TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION")
mozilla = standard("Mozilla Public License Version 2.0")
for p in missing:
    name, license_ = p["name"], p["license"] or ""
    owner = ", ".join(p["authors"]) or f"the {name} authors ({p['repository']})"
    if "MIT" in license_ and "AND" not in license_:  # "MIT OR ...": kita pakai MIT
        text = MIT.format(owner=owner)
    elif license_ == "BSD-3-Clause" and name == "alloc-stdlib":
        text = next(t for t, n in texts.items() if "alloc-no-stdlib" in n)  # pembuat dan lisensi sama
    elif license_ == "Apache-2.0":
        text = f"Copyright: {owner}\n\n{apache}"
    elif license_ == "MPL-2.0":
        text = f"Copyright: {owner}\n\n{mozilla}"
    else:
        raise SystemExit(f"Belum ada teks lisensi untuk {name} ({license_})")
    texts.setdefault(text, []).append(name)

with (out / "README.txt").open("a", encoding="utf-8") as f:
    if windows:
        f.write("\nFFmpeg source code: see FFmpeg-SOURCE.txt.\n"
                "Microsoft WebView2 loader: see WebView2Loader-LICENSE.txt.\n")
    f.write("\n"
            "These libraries are under the Mozilla Public License 2.0 and are used unmodified. Source code:\n"
            + "".join(f"  {line}\n" for line in mpl))
(out / "RUST-LIBRARIES.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
(out / "RUST-LICENSE-TEXTS.txt").write_text(
    "".join(f"{'=' * 70}\nUsed by: {', '.join(n)}\n{'=' * 70}\n{t}\n\n" for t, n in texts.items()),
    encoding="utf-8")
print(f"{len(lines)} pustaka, {len(texts)} teks lisensi")
