//! Mesin konversi. Perilakunya mengikuti converter.py (versi Python jadi patokan).
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, OnceLock};
use std::time::UNIX_EPOCH;

const COPY_AUDIO: [&str; 2] = ["mp3", "m4a"];
const IMAGES: [&str; 3] = ["jpg", "jpeg", "png"];
const COVER_NAMES: [&str; 6] = ["cover", "folder", "front", "album", "albumart", "albumartlarge"];

type Res<T> = Result<T, String>;
type Tags = BTreeMap<String, String>;

// PNS/IS/TNS menimbulkan noise di iPod (ZenPod issue #26)
pub const AAC_ARGS: [&str; 10] = ["-c:a", "aac", "-profile:a", "aac_low", "-aac_is", "0", "-aac_pns", "0", "-aac_tns", "0"];

/// Folder milik pengguna: FFmpeg hasil pembaruan disimpan di sini.
pub fn data_dir() -> PathBuf {
    let var = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_default());
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").join("Library/Application Support")
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| var("HOME").join(".local/share"))
    };
    base.join("iPodConvert")
}

/// Urutan: hasil pembaruan, bawaan installer, lalu FFmpeg milik sistem.
pub fn tool(name: &str) -> PathBuf {
    let file = |n: &str| format!("{n}{}", std::env::consts::EXE_SUFFIX);
    let updated = data_dir().join("ffmpeg");
    if updated.join(file("ffmpeg")).is_file() && updated.join(file("ffprobe")).is_file() {
        return updated.join(file(name));
    }
    let bundled = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("ffmpeg").join(file(name))));
    if let Some(path) = bundled.filter(|p| p.is_file()) {
        return path;
    }
    #[cfg(target_os = "macos")]
    if let Some(path) = std::env::current_exe().ok()
        .and_then(|e| e.parent()?.parent().map(|d| d.join("Resources/ffmpeg").join(name)))
        .filter(|p| p.is_file())
    {
        return path;
    }
    // aplikasi macOS yang dibuka dari Finder tidak mendapat PATH Homebrew
    #[cfg(not(windows))]
    for dir in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
        let path = Path::new(dir).join(name);
        if path.is_file() {
            return path;
        }
    }
    PathBuf::from(name)
}

fn run<I, S>(name: &str, args: I) -> Res<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    run_exe(&tool(name), args)
}

pub fn run_exe<I, S>(exe: &Path, args: I) -> Res<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let mut cmd = Command::new(exe);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // tanpa jendela hitam
    }
    let out = cmd.output().map_err(|e| format!("{} could not be started: {e}", exe.display()))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.trim().lines().last().unwrap_or("ffmpeg failed").to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn probe(path: &Path) -> Res<Value> {
    let mut args: Vec<std::ffi::OsString> =
        ["-v", "error", "-of", "json", "-show_format", "-show_streams"].iter().map(Into::into).collect();
    args.push(path.into());
    serde_json::from_str(&run("ffprobe", args)?).map_err(|e| e.to_string())
}

fn lower_tags(v: &Value, into: &mut Tags) {
    if let Some(map) = v.get("tags").and_then(Value::as_object) {
        for (k, val) in map {
            if let Some(s) = val.as_str() {
                into.insert(k.to_lowercase(), s.to_string());
            }
        }
    }
}

fn streams(info: &Value) -> &[Value] {
    info.get("streams").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn audio_of(info: &Value) -> Res<&Value> {
    streams(info).iter().find(|s| s["codec_type"] == "audio").ok_or_else(|| "no audio stream".into())
}

/// Tag stream audio digabung tag container.
fn all_tags(info: &Value) -> Tags {
    let mut t = Tags::new();
    if let Ok(a) = audio_of(info) {
        lower_tags(a, &mut t);
    }
    lower_tags(&info["format"], &mut t);
    t
}

fn number(v: &Value) -> u32 {
    v.as_u64().map(|n| n as u32).or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0)
}

fn bit_depth(audio: &Value) -> u32 {
    match number(&audio["bits_per_raw_sample"]) {
        0 => number(&audio["bits_per_sample"]),
        n => n,
    }
}

fn first<'a>(t: &'a Tags, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|k| t.get(*k).map(String::as_str).filter(|s| !s.is_empty()))
}

fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn regex(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("regex"))
}

fn folder_cover(folder: &Path) -> Option<PathBuf> {
    let mut found: Vec<(usize, PathBuf)> = fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| IMAGES.contains(&ext_of(p).as_str()))
        .filter_map(|p| {
            let stem = p.file_stem()?.to_string_lossy().to_lowercase();
            COVER_NAMES.iter().position(|n| *n == stem).map(|i| (i, p))
        })
        .collect();
    found.sort();
    found.into_iter().next().map(|(_, p)| p)
}

pub(crate) fn resize(src: &Path, dst: &Path, stream: &str, size: u32) -> Res<()> {
    let vf = format!(
        "scale=w='min({size},iw)':h='min({size},ih)':force_original_aspect_ratio=decrease,format=yuvj420p"
    );
    let mut a: Vec<std::ffi::OsString> = Vec::new();
    for s in ["-nostdin", "-v", "error", "-y", "-i"] {
        a.push(s.into());
    }
    a.push(src.into());
    for s in ["-map", stream, "-vf", &vf, "-frames:v", "1", "-c:v", "mjpeg", "-q:v", "3", "-update", "1", "-f", "image2"] {
        a.push(s.into());
    }
    a.push(dst.into());
    run("ffmpeg", a).map(drop)
}

fn extract_cover(src: &Path, info: &Value, work: &Path, size: u32) -> Res<Option<PathBuf>> {
    let out = work.join("art.jpg");
    let pics: Vec<&Value> = streams(info).iter().filter(|s| s["codec_type"] == "video").collect();
    if !pics.is_empty() {
        let front = pics.iter().find(|s| {
            let mut t = Tags::new();
            lower_tags(s, &mut t);
            t.get("comment").is_some_and(|c| c.to_lowercase().contains("front"))
        });
        let index = number(&front.unwrap_or(&pics[0])["index"]);
        resize(src, &out, &format!("0:{index}"), size)?;
        return Ok(Some(out));
    }
    let parent = src.parent().unwrap_or(Path::new("."));
    let mut image = folder_cover(parent);
    static DISC: OnceLock<Regex> = OnceLock::new();
    let name = parent.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if image.is_none() && regex(&DISC, r"(?i)^(cd|dis[ck])[ _-]*\d+$").is_match(&name) {
        image = parent.parent().and_then(folder_cover);
    }
    match image {
        Some(i) => {
            resize(&i, &out, "0:v:0", size)?;
            Ok(Some(out))
        }
        None => Ok(None),
    }
}

fn extra_tags(info: &Value) -> Tags {
    let t = all_tags(info);
    let mut out = Tags::new();
    for (key, totals) in [("track", ["tracktotal", "totaltracks"]), ("disc", ["disctotal", "totaldiscs"])] {
        if let (Some(value), Some(total)) = (t.get(key), first(&t, &totals)) {
            if !value.contains('/') {
                out.insert(key.into(), format!("{value}/{total}"));
            }
        }
    }
    for (src, dst) in [
        ("titlesort", "sort_name"), ("artistsort", "sort_artist"), ("albumsort", "sort_album"),
        ("albumartistsort", "sort_album_artist"), ("composersort", "sort_composer"),
        ("unsyncedlyrics", "lyrics"), ("album artist", "album_artist"),
    ] {
        if let Some(v) = t.get(src) {
            out.insert(dst.into(), v.clone());
        }
    }
    out
}

/// Rapikan untuk iPod: satu artis utama, featuring ke judul, nama album umum diberi nama artis.
fn tidy_tags(info: &Value) -> Tags {
    static GENERIC: OnceLock<Regex> = OnceLock::new();
    static SPLIT: OnceLock<Regex> = OnceLock::new();
    static HAS_FEAT: OnceLock<Regex> = OnceLock::new();
    let generic = regex(&GENERIC, r"(?i)^(?:(the )?(very )?(greatest hits|greatest|best of|the best|hits|essentials?|anthology|collection|singles|gold)( (vol(ume|\.)? ?)?(\d+|[ivx]+))?)$");
    let split = regex(&SPLIT, r"(?i)\s*;\s*|\s+(?:feat\.?|ft\.|featuring)\s+");
    let has_feat = regex(&HAS_FEAT, r"(?i)\b(feat|ft\.|featuring)\b");

    let t = all_tags(info);
    let mut owner = first(&t, &["album_artist", "album artist"]).unwrap_or("").trim().to_string();
    let artist = t.get("artist").cloned().unwrap_or_default();
    let names: Vec<&str> = split.split(&artist).map(str::trim).filter(|n| !n.is_empty()).collect();
    let mut out = Tags::new();
    if names.len() > 1 {
        let main = names.iter().copied().find(|n| n.to_lowercase() == owner.to_lowercase()).unwrap_or(names[0]);
        let guests: Vec<&str> = names.iter().copied().filter(|n| *n != main).collect();
        out.insert("artist".into(), main.to_string());
        let title = t.get("title").cloned().unwrap_or_default();
        if !title.is_empty() && !has_feat.is_match(&title) {
            out.insert("title".into(), format!("{title} (feat. {})", guests.join(", ")));
        }
    }
    let album = t.get("album").map(|a| a.trim().to_string()).unwrap_or_default();
    if owner.is_empty() {
        owner = out.get("artist").cloned().unwrap_or(artist);
    }
    if generic.is_match(&album) && !owner.is_empty() && owner.to_lowercase() != "various artists" {
        out.insert("album".into(), format!("{album} ({owner})"));
    }
    out
}

fn target_rate(rate: u32) -> u32 {
    if rate <= 48000 {
        rate
    } else if rate % 44100 == 0 {
        44100
    } else {
        48000
    }
}

// ffmpeg tidak menulis tag urutan ke M4A, jadi atomnya ditambahkan sendiri.
const SORT_ATOMS: [(&str, &[u8; 4]); 5] = [
    ("sort_name", b"sonm"), ("sort_artist", b"soar"), ("sort_album", b"soal"),
    ("sort_album_artist", b"soaa"), ("sort_composer", b"soco"),
];

fn atom(kind: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut v = ((payload.len() + 8) as u32).to_be_bytes().to_vec();
    v.extend_from_slice(kind);
    v.extend_from_slice(payload);
    v
}

fn be32(b: &[u8], at: usize) -> Res<u32> {
    b.get(at..at + 4).map(|s| u32::from_be_bytes(s.try_into().unwrap())).ok_or_else(|| "truncated M4A".into())
}

fn walk(buf: &[u8], mut start: usize, end: usize) -> Res<Vec<([u8; 4], usize, usize)>> {
    let mut out = Vec::new();
    while start + 8 <= end {
        let size = be32(buf, start)? as usize;
        if size < 8 || start + size > end {
            return Err("unrecognized M4A structure".into());
        }
        out.push((buf[start + 4..start + 8].try_into().unwrap(), start, size));
        start += size;
    }
    Ok(out)
}

fn patch_moov(buf: &[u8], start: usize, size: usize, kind: &[u8; 4], extra: &[u8], shift: u64) -> Res<Vec<u8>> {
    let body = start + 8;
    match kind {
        b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"udta" | b"meta" | b"ilst" => {
            let head = if kind == b"meta" { 4 } else { 0 };
            let mut out = buf[body..body + head].to_vec();
            for (k, a, n) in walk(buf, body + head, start + size)? {
                out.extend(patch_moov(buf, a, n, &k, extra, shift)?);
            }
            if kind == b"ilst" {
                out.extend_from_slice(extra);
            }
            Ok(atom(kind, &out))
        }
        b"stco" | b"co64" => {
            let wide = kind == b"co64";
            let count = be32(buf, body + 4)? as usize;
            let mut out = buf[body..body + 8].to_vec();
            for i in 0..count {
                if wide {
                    let at = body + 8 + i * 8;
                    let v = u64::from_be_bytes(buf[at..at + 8].try_into().unwrap());
                    out.extend((v + shift).to_be_bytes());
                } else {
                    let v = be32(buf, body + 8 + i * 4)?;
                    out.extend((v + shift as u32).to_be_bytes());
                }
            }
            Ok(atom(kind, &out))
        }
        _ => Ok(buf[start..start + size].to_vec()),
    }
}

fn write_sort_tags(path: &Path, tags: &Tags) -> Res<()> {
    let mut extra = Vec::new();
    for (name, code) in SORT_ATOMS {
        if let Some(v) = tags.get(name).filter(|v| !v.is_empty()) {
            let mut data = 1u32.to_be_bytes().to_vec();
            data.extend(0u32.to_be_bytes());
            data.extend_from_slice(v.as_bytes());
            extra.extend(atom(code, &atom(b"data", &data)));
        }
    }
    if extra.is_empty() {
        return Ok(());
    }
    let buf = fs::read(path).map_err(|e| e.to_string())?;
    let top = walk(&buf, 0, buf.len())?;
    let find = |k: &[u8; 4]| top.iter().find(|a| &a.0 == k).map(|a| (a.1, a.2));
    let (start, size) = find(b"moov").ok_or("moov tidak ada")?;
    let (mdat, _) = find(b"mdat").ok_or("mdat tidak ada")?;
    let shift = if start < mdat { extra.len() as u64 } else { 0 };
    let moov = patch_moov(&buf, start, size, b"moov", &extra, shift)?;
    if moov.len() != size + extra.len() {
        return Err("could not write sort tags".into());
    }
    let mut out = buf[..start].to_vec();
    out.extend(moov);
    out.extend_from_slice(&buf[start + size..]);
    fs::write(path, out).map_err(|e| e.to_string())
}

#[derive(Clone, Debug)]
pub struct Options {
    pub fmt: String,
    pub kbps: u32,
    pub overwrite: bool,
    pub art_size: u32,
    pub by_tags: bool,
    pub tidy: bool,
    pub only: Option<Vec<PathBuf>>,
    /// lagu yang dikerjakan sekaligus, 0 = otomatis
    pub threads: usize,
}

pub(crate) fn workdir() -> Res<PathBuf> {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("ipodconvert-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

fn convert(src: &Path, dst: &Path, o: &Options) -> Res<()> {
    let work = workdir()?;
    let result = convert_in(src, dst, o, &work);
    let _ = fs::remove_dir_all(&work);
    result
}

fn convert_in(src: &Path, dst: &Path, o: &Options, work: &Path) -> Res<()> {
    let info = probe(src)?;
    let audio = audio_of(&info)?;
    let rate = number(&audio["sample_rate"]);
    let new_rate = target_rate(rate);
    let bits = match bit_depth(audio) {
        0 => 16,
        n => n,
    };
    let art = extract_cover(src, &info, work, o.art_size)?;
    let m4a = ext_of(dst) == "m4a";

    let mut a: Vec<std::ffi::OsString> = Vec::new();
    macro_rules! arg {
        ($($x:expr),*) => {{ $( a.push(AsRef::<std::ffi::OsStr>::as_ref(&$x).into()); )* }};
    }
    arg!("-nostdin", "-v", "error", "-y", "-i", src);
    if let Some(art) = &art {
        arg!("-i", art);
    }
    arg!("-map", "0:a:0");
    if art.is_some() {
        arg!("-map", "1:v:0", "-c:v", "copy", "-disposition:v:0", "attached_pic");
    }
    arg!("-map_metadata", "0");
    let mut tags = extra_tags(&info);
    if o.tidy {
        tags.extend(tidy_tags(&info));
    }
    for (k, v) in &tags {
        arg!("-metadata", format!("{k}={v}"));
    }
    if number(&audio["channels"]) > 2 {
        arg!("-ac", "2");
    }
    let kbps = format!("{}k", o.kbps);
    if o.fmt == "ALAC" {
        if bits > 16 || new_rate != rate {
            arg!("-af", format!("aresample=osr={new_rate}:osf=s16p:dither_method=triangular"));
        }
        arg!("-c:a", "alac", "-sample_fmt", "s16p");
    } else {
        if new_rate != rate {
            arg!("-ar", new_rate.to_string());
        }
        if o.fmt == "AAC" {
            for s in AAC_ARGS {
                arg!(s);
            }
            arg!("-b:a", kbps);
        } else {
            arg!("-c:a", "libmp3lame", "-b:a", kbps, "-id3v2_version", "3");
            if art.is_some() {
                arg!("-metadata:s:v", "comment=Cover (front)");
            }
        }
    }
    if m4a {
        arg!("-movflags", "+faststart");
    }
    let stem = dst.file_stem().unwrap_or_default().to_string_lossy();
    let part = dst.with_file_name(format!("{stem}.part.{}", ext_of(dst)));
    arg!(part);
    let result = run("ffmpeg", a)
        .and_then(|_| if m4a { write_sort_tags(&part, &tags) } else { Ok(()) })
        .and_then(|_| fs::rename(&part, dst).map_err(|e| e.to_string()));
    let _ = fs::remove_file(&part);
    result
}

/// M4A boleh disalin hanya kalau isinya AAC/ALAC stereo yang sanggup diputar iPod.
fn ipod_ready(path: &Path) -> bool {
    let Ok(info) = probe(path) else { return true };
    let Ok(a) = audio_of(&info) else { return true };
    let codec = a["codec_name"].as_str().unwrap_or("");
    (codec == "aac" || codec == "alac")
        && number(&a["channels"]) <= 2
        && number(&a["sample_rate"]) <= 48000
        && !(codec == "alac" && bit_depth(a) > 16)
}

fn safe_name(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || (c as u32) < 32 { '_' } else { c })
        .collect();
    let out: String = cleaned.trim().trim_end_matches(['.', ' ']).chars().take(100).collect();
    if out.is_empty() { "_".into() } else { out }
}

fn year_of(t: &Tags) -> String {
    static YEAR: OnceLock<Regex> = OnceLock::new();
    let date = first(t, &["date", "year"]).unwrap_or("");
    regex(&YEAR, r"^\s*(\d{4})").captures(date).map(|c| c[1].to_string()).unwrap_or_default()
}

fn artist_album(t: &Tags) -> (String, String) {
    (
        first(t, &["album_artist", "album artist", "artist"]).unwrap_or("Unknown Artist").to_string(),
        first(t, &["album"]).unwrap_or("Unknown Album").to_string(),
    )
}

/// (Artis / Tahun - Album, nomor disc, jumlah disc) dari tag.
fn tag_folder(path: &Path) -> Res<(PathBuf, u32, u32)> {
    let info = probe(path)?;
    audio_of(&info)?;
    let t = all_tags(&info);
    let (artist, album) = artist_album(&t);
    let year = year_of(&t);
    let name = if year.is_empty() { album } else { format!("{year} - {album}") };
    let folder = Path::new(&safe_name(&artist)).join(safe_name(&name));
    let disc_tag = t.get("disc").cloned().unwrap_or_default();
    let (disc, total) = disc_tag.split_once('/').unwrap_or((&disc_tag, ""));
    let total = if total.is_empty() { first(&t, &["disctotal", "totaldiscs"]).unwrap_or("1") } else { total };
    Ok((folder, disc.parse().unwrap_or(0), total.parse().unwrap_or(1)))
}

/// Jalankan pekerjaan secara paralel; on_item dipanggil di thread pemanggil.
fn parallel<T: Sync, R: Send>(items: &[T], threads: usize, work: impl Fn(&T) -> R + Sync, mut on_item: impl FnMut(usize, usize, R)) {
    let next = AtomicUsize::new(0);
    let (tx, rx) = mpsc::channel();
    std::thread::scope(|s| {
        for _ in 0..threads.min(items.len()) {
            let tx = tx.clone();
            let (next, work) = (&next, &work);
            s.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(item) = items.get(i) else { break };
                if tx.send((i, work(item))).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        for (done, (i, r)) in rx.iter().enumerate() {
            on_item(done + 1, i, r);
        }
    });
}

fn cores() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
}

fn files_under(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(dir) = fs::read_dir(root) else { return };
    for e in dir.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            files_under(&e.path(), out);
        } else if e.path().is_file() {
            out.push(e.path());
        }
    }
}

fn sort_paths(paths: &mut [PathBuf]) {
    paths.sort_by_cached_key(|p| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>());
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Convert,
    Copy,
    Image,
}

struct Job {
    action: Action,
    src: PathBuf,
    dst: PathBuf,
}

#[allow(clippy::too_many_arguments)]
fn plan(source: &Path, output: &Path, o: &Options, taken: &mut HashSet<String>, stop: &AtomicBool,
        preparing: &mut dyn FnMut(usize, usize), jobs: &mut Vec<Job>) {
    let mut files = Vec::new();
    files_under(source, &mut files);
    sort_paths(&mut files);
    let parent = |p: &Path| p.parent().map(Path::to_path_buf).unwrap_or_default();
    if let Some(only) = &o.only {
        let only: HashSet<&PathBuf> = only.iter().collect();
        let mut dirs: HashSet<PathBuf> = only.iter().map(|p| parent(p)).collect();
        let up: Vec<PathBuf> = dirs.iter().filter(|d| d.as_path() != source).map(|d| parent(d)).collect();
        dirs.extend(up);
        files.retain(|p| {
            let e = ext_of(p);
            // lirik hanya ikut lagunya; gambar folder ikut albumnya
            only.contains(p)
                || (IMAGES.contains(&e.as_str()) && dirs.contains(&parent(p)))
                || (e == "lrc" && only.iter().any(|song| song.with_extension("") == p.with_extension("")))
        });
    }

    let mut by_file: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut by_dir: HashMap<PathBuf, PathBuf> = HashMap::new();
    if o.by_tags {
        let flacs: Vec<PathBuf> = files.iter().filter(|p| ext_of(p) == "flac").cloned().collect();
        let relative = |p: &Path| parent(p).strip_prefix(source).map(Path::to_path_buf).unwrap_or_default();
        let mut found: Vec<Option<(PathBuf, u32, u32)>> = vec![None; flacs.len()];
        parallel(
            &flacs,
            cores(),
            |p| {
                if stop.load(Ordering::SeqCst) {
                    return (relative(p), 0, 0);
                }
                tag_folder(p).unwrap_or_else(|_| (relative(p), 0, 0))
            },
            |done, i, r| {
                found[i] = Some(r);
                preparing(done, flacs.len());
            },
        );
        let multi: HashSet<PathBuf> =
            found.iter().flatten().filter(|f| f.1 > 1 || f.2 > 1).map(|f| f.0.clone()).collect();
        for (path, f) in flacs.iter().zip(found.into_iter().flatten()) {
            let (folder, disc, _) = f;
            let folder = if multi.contains(&folder) && disc > 0 { folder.join(format!("CD {disc}")) } else { folder };
            by_file.insert(path.clone(), folder);
        }
        for path in &flacs {
            by_dir.entry(parent(path)).or_insert_with(|| by_file[path].clone());
        }
        for path in &flacs {
            if parent(path) != source {
                let folder = &by_file[path];
                let is_disc = folder.file_name().is_some_and(|n| n.to_string_lossy().starts_with("CD "));
                let album = if is_disc { parent(folder) } else { folder.clone() };
                by_dir.entry(parent(&parent(path))).or_insert(album);
            }
        }
    }

    let key = |p: &Path| p.to_string_lossy().to_lowercase();
    for path in files {
        let ext = ext_of(&path);
        let mut rel = path.strip_prefix(source).map(Path::to_path_buf).unwrap_or_default();
        let folder = by_file.get(&path).or_else(|| by_dir.get(&parent(&path)));
        if let (Some(folder), Some(name)) = (folder.filter(|f| !f.as_os_str().is_empty()), path.file_name()) {
            rel = folder.join(name);
        }
        let (action, mut dst) = if ext == "flac" || (ext == "m4a" && !ipod_ready(&path)) {
            let new_ext = if o.fmt == "MP3" { "mp3" } else { "m4a" };
            (Action::Convert, output.join(rel).with_extension(new_ext))
        } else if COPY_AUDIO.contains(&ext.as_str()) || ext == "lrc" {
            (Action::Copy, output.join(rel))
        } else if IMAGES.contains(&ext.as_str()) {
            (Action::Image, output.join(rel).with_extension("jpg"))
        } else {
            continue;
        };
        if taken.contains(&key(&dst)) {
            if action == Action::Image {
                continue;
            }
            let stem = dst.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let suffix = ext_of(&dst);
            let base = dst.clone();
            let mut n = 2;
            while taken.contains(&key(&dst)) {
                dst = base.with_file_name(format!("{stem} ({n}).{suffix}"));
                n += 1;
            }
        }
        taken.insert(key(&dst));
        jobs.push(Job { action, src: path, dst });
    }
}

fn do_job(job: &Job, o: &Options, stop: &AtomicBool) -> Res<&'static str> {
    if stop.load(Ordering::SeqCst) {
        return Ok("batal");
    }
    let modified = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
    if !o.overwrite && job.dst.exists() && modified(&job.dst) >= modified(&job.src) {
        return Ok("dilewati");
    }
    if let Some(dir) = job.dst.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    match job.action {
        Action::Convert => convert(&job.src, &job.dst, o)?,
        Action::Copy => {
            fs::copy(&job.src, &job.dst).map_err(|e| e.to_string())?;
        }
        Action::Image => resize(&job.src, &job.dst, "0:v:0", o.art_size)?,
    }
    Ok("selesai")
}

fn absolute(p: &str) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| PathBuf::from(p))
}

fn check_folders(source: &str, output: &str) -> Res<(PathBuf, PathBuf)> {
    let (source, output) = (absolute(source), absolute(output));
    if !source.is_dir() {
        return Err("Folder sumber tidak ditemukan.".into());
    }
    let low = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    let (s, t) = (low(&source), low(&output));
    if s.starts_with(&t) || t.starts_with(&s) {
        return Err("Folder hasil harus terpisah dari folder sumber.".into());
    }
    Ok((source, output))
}

#[derive(Default, Serialize)]
pub struct Count {
    pub selesai: u32,
    pub dilewati: u32,
    pub gagal: u32,
    pub batal: u32,
    pub errors: Vec<String>,
}

/// folder hasil -> (file sumber -> file hasil)
type Record = HashMap<String, HashMap<String, String>>;

fn record_file() -> PathBuf {
    data_dir().join("converted.json")
}

fn record_key(output: &str) -> String {
    absolute(output).to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase()
}

fn load_record() -> Record {
    fs::read(record_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_record(record: &Record) {
    let file = record_file();
    let part = file.with_extension("part");
    let _ = fs::create_dir_all(data_dir());
    if serde_json::to_vec(record).ok().and_then(|b| fs::write(&part, b).ok()).is_some() {
        let _ = fs::rename(&part, &file);
    }
}

/// File sumber yang hasilnya masih ada di folder hasil, beserta ukuran hasilnya.
pub fn converted(output: &str) -> HashMap<String, u64> {
    if output.trim().is_empty() {
        return HashMap::new();
    }
    let mut record = load_record();
    record
        .remove(&record_key(output))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(src, dst)| fs::metadata(dst).ok().map(|m| (src, m.len())))
        .collect()
}

/// progress(tahap, nomor, total)
pub fn convert_all(sources: &[String], output: &str, o: &Options, stop: &AtomicBool,
                   progress: &mut dyn FnMut(&str, usize, usize)) -> Res<Count> {
    let folders = sources.iter().map(|s| check_folders(s, output)).collect::<Res<Vec<_>>>()?;
    let mut taken = HashSet::new();
    let mut jobs = Vec::new();
    for (root, target) in &folders {
        plan(root, target, o, &mut taken, stop, &mut |n, t| progress("Menyiapkan", n, t), &mut jobs);
    }
    let mut count = Count::default();
    let total = jobs.len();
    // catatan lagu yang sudah jadi, untuk kolom Status dan meteran kapasitas
    let key = record_key(output);
    let mut record = load_record();
    let mut saved = std::time::Instant::now();
    let threads = if o.threads == 0 { cores() } else { o.threads };
    parallel(&jobs, threads, |j| do_job(j, o, stop), |done, i, r| {
        if matches!(r, Ok("selesai" | "dilewati")) && jobs[i].action != Action::Image {
            let text = |p: &Path| p.to_string_lossy().into_owned();
            record.entry(key.clone()).or_default().insert(text(&jobs[i].src), text(&jobs[i].dst));
            if saved.elapsed().as_secs() >= 1 {
                save_record(&record);
                saved = std::time::Instant::now();
            }
        }
        match r {
            Ok("selesai") => count.selesai += 1,
            Ok("dilewati") => count.dilewati += 1,
            Ok(_) => count.batal += 1,
            Err(e) => {
                count.gagal += 1;
                let name = jobs[i].src.file_name().unwrap_or_default().to_string_lossy().into_owned();
                count.errors.push(format!("{name}: {e}"));
            }
        }
        progress("Mengonversi", done, total);
    });
    save_record(&record);
    Ok(count)
}

#[derive(Clone, Serialize, Deserialize)]
struct Track {
    stamp: (u64, u64),
    artist: String,
    year: String,
    album: String,
    bits: u32,
    rate: u32,
    duration: f64,
}

#[derive(Serialize)]
pub struct Album {
    pub artist: String,
    pub year: String,
    pub album: String,
    pub bits: u32,
    pub rate: u32,
    pub size: u64,
    pub other: u64,
    pub flac: u32,
    pub duration: f64,
    pub files: Vec<String>,
    /// sejajar dengan files
    pub sizes: Vec<u64>,
    pub durations: Vec<f64>,
}

fn track_info(path: &Path, stamp: (u64, u64)) -> Track {
    let info = probe(path).unwrap_or(Value::Null);
    let t = all_tags(&info);
    let (artist, album) = artist_album(&t);
    let audio = audio_of(&info).ok();
    let or = |n: u32, d: u32| if n == 0 { d } else { n };
    Track {
        stamp,
        artist,
        album,
        year: year_of(&t),
        bits: or(audio.map(|a| number(&a["bits_per_raw_sample"])).unwrap_or(0), 16),
        rate: or(audio.map(|a| number(&a["sample_rate"])).unwrap_or(0), 44100),
        duration: info["format"]["duration"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0.0),
    }
}

/// Daftar album di folder sumber. Tag disimpan di cache supaya buka berikutnya cepat.
pub fn scan(sources: &[String], cache_file: &Path, stop: &AtomicBool,
            progress: &mut dyn FnMut(&str, usize, usize)) -> Res<Vec<Album>> {
    let mut songs = Vec::new();
    for s in sources {
        let root = absolute(s);
        if !root.is_dir() {
            return Err("Folder sumber tidak ditemukan.".into());
        }
        files_under(&root, &mut songs);
    }
    songs.retain(|p| {
        let e = ext_of(p);
        e == "flac" || COPY_AUDIO.contains(&e.as_str())
    });
    sort_paths(&mut songs);
    songs.dedup();

    let mut cache: HashMap<String, Track> =
        fs::read(cache_file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut results: Vec<Option<(u64, Track)>> = (0..songs.len()).map(|_| None).collect();
    parallel(
        &songs,
        cores() * 2,
        |p| {
            let meta = fs::metadata(p).ok()?;
            let mtime = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos() as u64;
            let stamp = (mtime, meta.len());
            if let Some(old) = cache.get(p.to_string_lossy().as_ref()).filter(|t| t.stamp == stamp) {
                return Some((meta.len(), old.clone()));
            }
            if stop.load(Ordering::SeqCst) {
                return None;
            }
            Some((meta.len(), track_info(p, stamp)))
        },
        |done, i, r| {
            results[i] = r;
            progress("Membaca daftar", done, songs.len());
        },
    );

    let mut index: HashMap<(String, String, String), usize> = HashMap::new();
    let mut albums: Vec<Album> = Vec::new();
    for (path, result) in songs.iter().zip(results) {
        let Some((size, t)) = result else { continue };
        let name = path.to_string_lossy().into_owned();
        let key = (t.artist.to_lowercase(), t.year.clone(), t.album.to_lowercase());
        let i = *index.entry(key).or_insert_with(|| {
            albums.push(Album {
                artist: t.artist.clone(), year: t.year.clone(), album: t.album.clone(),
                bits: 16, rate: 44100, size: 0, other: 0, flac: 0, duration: 0.0, files: Vec::new(), sizes: Vec::new(), durations: Vec::new(),
            });
            albums.len() - 1
        });
        let a = &mut albums[i];
        a.files.push(name.clone());
        a.sizes.push(size);
        a.durations.push(t.duration);
        a.size += size;
        if ext_of(path) == "flac" {
            a.flac += 1;
            a.duration += t.duration;
            a.bits = a.bits.max(t.bits);
            a.rate = a.rate.max(t.rate);
        } else {
            a.other += size;
        }
        cache.insert(name, t);
    }
    if let Ok(json) = serde_json::to_vec(&cache) {
        let _ = fs::write(cache_file, json);
    }
    Ok(albums)
}
