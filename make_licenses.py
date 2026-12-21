"""Kumpulkan lisensi semua yang ikut di installer versi Rust ke build/licenses."""
import json
import shutil
import subprocess
from pathlib import Path

root = Path(__file__).parent
out = root / "build" / "licenses"
shutil.rmtree(out, ignore_errors=True)
out.mkdir(parents=True)

shutil.copy(root / "vendor" / "ffmpeg" / "LICENSE", out / "FFmpeg-GPL-3.0.txt")
shutil.copy(root / "vendor" / "ffmpeg" / "README.txt", out / "FFmpeg-build-README.txt")
(out / "README.txt").write_text(
    "iPodConvert - ftrsm.github.io\n\n"
    "With thanks to:\n"
    "- ZenPod by ishiichan-dayo (GPL-3.0): workflow inspiration and iPod-safe AAC settings.\n"
    "  https://github.com/ishiichan-dayo/ZenPod\n"
    "- FFmpeg (GPL-3.0), build by gyan.dev, including LAME (LGPL) for MP3.\n"
    "  Source code: https://ffmpeg.org/download.html and https://www.gyan.dev/ffmpeg/builds/\n"
    "- Rust, Tauri and the libraries listed in RUST-LIBRARIES.txt.\n"
    "- Inno Setup by Jordan Russell and Martijn Laan (installer).\n",
    encoding="utf-8")

meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc",
     "--manifest-path", str(root / "rust" / "Cargo.toml")],
    capture_output=True, check=True).stdout)
lines, texts = [], {}
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if p["name"] == "ipodconvert":
        continue
    lines.append(f"{p['name']} {p['version']} - {p['license'] or 'see package'} - {p['repository'] or ''}")
    for f in Path(p["manifest_path"]).parent.iterdir():
        if f.is_file() and f.name.upper().startswith(("LICENSE", "COPYING", "NOTICE")):
            texts.setdefault(f.read_text(encoding="utf-8", errors="replace"), []).append(p["name"])
(out / "RUST-LIBRARIES.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
(out / "RUST-LICENSE-TEXTS.txt").write_text(
    "".join(f"{'=' * 70}\nUsed by: {', '.join(n)}\n{'=' * 70}\n{t}\n\n" for t, n in texts.items()),
    encoding="utf-8")
print(f"{len(lines)} pustaka, {len(texts)} teks lisensi")
