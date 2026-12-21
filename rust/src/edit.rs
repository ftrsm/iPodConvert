//! Lihat rincian lagu, ubah tag FLAC, dan ganti nama. Dua yang terakhir mengubah file asli.
use crate::engine::{probe, resize, workdir};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const VORBIS: u8 = 4;
const PADDING: u8 = 1;
const STREAMINFO: u8 = 0;
const PICTURE: u8 = 6;
/// Kolom di jendela Get Info dan nama tag Vorbis-nya.
const FIELDS: [&str; 14] = [
    "TITLE", "ARTIST", "ALBUMARTIST", "ALBUM", "GENRE", "COMPOSER", "DATE", "TRACKNUMBER", "DISCNUMBER",
    "TITLESORT", "ARTISTSORT", "ALBUMARTISTSORT", "ALBUMSORT", "LYRICS",
];

/// Perubahan gambar yang diminta dari jendela Get Info.
#[derive(Deserialize)]
pub struct ArtRequest {
    /// "remove", "file", atau "shrink"
    mode: String,
    path: Option<String>,
    size: Option<u32>,
}

enum Art {
    Keep,
    Remove,
    Set { data: Vec<u8>, width: u32, height: u32 },
}

struct Picture<'a> {
    kind: u32,
    mime: String,
    width: u32,
    height: u32,
    data: &'a [u8],
}

fn read_picture(block: &[u8]) -> Option<Picture<'_>> {
    let mut at = 0usize;
    let mut take = |n: usize| {
        let part = block.get(at..at.checked_add(n)?)?;
        at += n;
        Some(part)
    };
    let int = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    let kind = int(take(4)?);
    let n = int(take(4)?) as usize;
    let mime = String::from_utf8_lossy(take(n)?).into_owned();
    let n = int(take(4)?) as usize;
    take(n)?;
    let width = int(take(4)?);
    let height = int(take(4)?);
    take(8)?;
    let n = int(take(4)?) as usize;
    Some(Picture { kind, mime, width, height, data: take(n)? })
}

fn picture_block(data: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mime = b"image/jpeg";
    let mut out = 3u32.to_be_bytes().to_vec(); // front cover
    out.extend((mime.len() as u32).to_be_bytes());
    out.extend_from_slice(mime);
    for n in [0, width, height, 24, 0, data.len() as u32] {
        out.extend(n.to_be_bytes());
    }
    out.extend_from_slice(data);
    out
}

/// Sampul depan, atau gambar pertama.
fn front(flac: &Flac) -> Option<Picture<'_>> {
    let pictures = || flac.blocks.iter().filter(|(k, _)| *k == PICTURE).filter_map(|(_, b)| read_picture(b));
    pictures().find(|p| p.kind == 3).or_else(|| pictures().next())
}

struct Flac {
    /// isi sebelum "fLaC" (kadang ada tag ID3)
    prefix: Vec<u8>,
    blocks: Vec<(u8, Vec<u8>)>,
    audio: usize,
}

fn parse(data: &[u8]) -> Result<Flac, String> {
    let bad = || "Berkas FLAC tidak dikenali.".to_string();
    let mut start = 0;
    if data.len() > 10 && &data[..3] == b"ID3" {
        start = 10 + data[6..10].iter().fold(0usize, |n, b| (n << 7) | (*b & 0x7F) as usize);
    }
    if data.get(start..start + 4) != Some(b"fLaC".as_slice()) {
        return Err(bad());
    }
    let mut at = start + 4;
    let mut blocks = Vec::new();
    loop {
        let head = data.get(at..at + 4).ok_or_else(bad)?;
        let size = u32::from_be_bytes([0, head[1], head[2], head[3]]) as usize;
        blocks.push((head[0] & 0x7F, data.get(at + 4..at + 4 + size).ok_or_else(bad)?.to_vec()));
        at += 4 + size;
        if head[0] & 0x80 != 0 {
            break;
        }
    }
    Ok(Flac { prefix: data[..start].to_vec(), blocks, audio: at })
}

/// (vendor, daftar "NAMA=isi")
fn read_comments(block: &[u8]) -> Option<(Vec<u8>, Vec<String>)> {
    let mut at = 0usize;
    let mut take = |n: usize| {
        let part = block.get(at..at.checked_add(n)?)?;
        at += n;
        Some(part)
    };
    let int = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let n = int(take(4)?);
    let vendor = take(n)?.to_vec();
    let count = int(take(4)?);
    let mut list = Vec::new();
    for _ in 0..count {
        let n = int(take(4)?);
        list.push(String::from_utf8_lossy(take(n)?).into_owned());
    }
    Some((vendor, list))
}

fn write_comments(vendor: &[u8], list: &[String]) -> Vec<u8> {
    let mut out = (vendor.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(vendor);
    out.extend((list.len() as u32).to_le_bytes());
    for item in list {
        out.extend((item.len() as u32).to_le_bytes());
        out.extend_from_slice(item.as_bytes());
    }
    out
}

fn comments_of(flac: &Flac) -> (Vec<u8>, Vec<String>) {
    flac.blocks
        .iter()
        .find(|(kind, _)| *kind == VORBIS)
        .and_then(|(_, b)| read_comments(b))
        .unwrap_or_else(|| (b"iPodConvert".to_vec(), Vec::new()))
}

/// Ganti tag tertentu saja. Audio, gambar, dan tag lain disalin apa adanya.
fn write_flac(path: &Path, changes: &HashMap<String, String>, art: &Art) -> Result<(), String> {
    let data = fs::read(path).map_err(|e| e.to_string())?;
    let mut flac = parse(&data)?;
    let (vendor, mut list) = comments_of(&flac);
    for (key, value) in changes {
        let same = |item: &String| {
            let name = item.split('=').next().unwrap_or("").to_uppercase();
            name == *key
                || (key == "ALBUMARTIST" && name == "ALBUM ARTIST")
                || (key == "DATE" && name == "YEAR")
                || (key == "LYRICS" && name == "UNSYNCEDLYRICS")
        };
        list.retain(|item| !same(item));
        if !value.trim().is_empty() {
            list.push(format!("{key}={}", value.trim()));
        }
    }
    flac.blocks.retain(|(kind, _)| *kind != VORBIS && *kind != PADDING);
    let after_info = 1.min(flac.blocks.len());
    flac.blocks.insert(after_info, (VORBIS, write_comments(&vendor, &list)));
    if !matches!(art, Art::Keep) {
        flac.blocks.retain(|(kind, _)| *kind != PICTURE);
    }
    if let Art::Set { data, width, height } = art {
        flac.blocks.push((PICTURE, picture_block(data, *width, *height)));
    }
    flac.blocks.push((PADDING, vec![0; 4096]));

    let mut out = flac.prefix.clone();
    out.extend_from_slice(b"fLaC");
    let last = flac.blocks.len() - 1;
    for (i, (kind, body)) in flac.blocks.iter().enumerate() {
        if body.len() > 0xFF_FFFF {
            return Err("Tag terlalu besar.".into());
        }
        out.push(kind | if i == last { 0x80 } else { 0 });
        out.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
        out.extend_from_slice(body);
    }
    out.extend_from_slice(&data[flac.audio..]);

    // tulis ke file sementara dulu, baru menggantikan yang asli
    let temp = path.with_extension("flac.tmp");
    let written = fs::File::create(&temp)
        .and_then(|mut f| f.write_all(&out).and_then(|_| f.sync_all()))
        .and_then(|_| fs::rename(&temp, path));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written.map_err(|e| e.to_string())
}

fn is_flac(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("flac"))
}

/// JPEG baseline tidak lebih besar dari `size`, beserta ukurannya.
fn jpeg(source: &Path, work: &Path, size: u32) -> Result<Art, String> {
    let out = work.join("cover.jpg");
    resize(source, &out, "0:v:0", size)?;
    let info = probe(&out)?;
    let data = fs::read(&out).map_err(|e| e.to_string())?;
    Ok(Art::Set { data, width: number(&info["streams"][0]["width"]), height: number(&info["streams"][0]["height"]) })
}

fn art_for(path: &Path, request: Option<&ArtRequest>, work: &Path) -> Result<Art, String> {
    let Some(r) = request else { return Ok(Art::Keep) };
    let size = r.size.unwrap_or(3000).clamp(100, 3000);
    match r.mode.as_str() {
        "remove" => Ok(Art::Remove),
        "file" => jpeg(Path::new(r.path.as_deref().unwrap_or_default()), work, size),
        "shrink" => {
            let head = head_of(path).ok_or("Unrecognized FLAC file.")?;
            let Some(picture) = front(&head).filter(|p| p.width.max(p.height) > size) else { return Ok(Art::Keep) };
            let source = work.join("original");
            fs::write(&source, picture.data).map_err(|e| e.to_string())?;
            jpeg(&source, work, size)
        }
        _ => Ok(Art::Keep),
    }
}

pub fn save_tags(files: &[String], changes: &HashMap<String, String>, art: Option<ArtRequest>) -> Result<(), String> {
    if changes.keys().any(|k| !FIELDS.contains(&k.as_str())) {
        return Err("Tag tidak dikenal.".into());
    }
    let work = workdir()?;
    let mut failed = Vec::new();
    for file in files {
        let path = Path::new(file);
        if !is_flac(path) {
            continue;
        }
        let result = art_for(path, art.as_ref(), &work).and_then(|art| {
            if changes.is_empty() && matches!(art, Art::Keep) {
                return Ok(());
            }
            write_flac(path, changes, &art)
        });
        if let Err(e) = result {
            failed.push(format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy()));
        }
    }
    let _ = fs::remove_dir_all(&work);
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("\n"))
    }
}

fn base64(data: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for part in data.chunks(3) {
        let n = part.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= part.len() { SET[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// Gambar untuk pratinjau: sampul di dalam FLAC, atau file gambar yang dipilih.
pub fn preview(path: &str) -> Option<String> {
    let path = Path::new(path);
    if is_flac(path) {
        let head = head_of(path)?;
        let picture = front(&head)?;
        return Some(format!("data:{};base64,{}", picture.mime, base64(picture.data)));
    }
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        _ => return None,
    };
    if fs::metadata(path).ok()?.len() > 20 << 20 {
        return None;
    }
    Some(format!("data:{mime};base64,{}", base64(&fs::read(path).ok()?)))
}

#[derive(Serialize)]
pub struct PictureInfo {
    kind: u32,
    mime: String,
    width: u32,
    height: u32,
    size: usize,
}

#[derive(Serialize)]
pub struct Song {
    path: String,
    name: String,
    editable: bool,
    title: String,
    artist: String,
    codec: String,
    duration: f64,
    size: u64,
    kbps: u32,
    rate: u32,
    bits: u32,
    channels: u32,
    total_kbps: u32,
    modified: u64,
    md5: String,
    pictures: Vec<PictureInfo>,
    /// kolom Get Info, kunci = nama tag Vorbis
    fields: HashMap<String, String>,
    tags: Vec<(String, String)>,
}

fn number(v: &Value) -> u32 {
    v.as_u64().map(|n| n as u32).or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0)
}

/// Kepala file cukup untuk membaca tag dan gambar, tanpa memuat audionya.
fn head_of(path: &Path) -> Option<Flac> {
    let mut head = Vec::new();
    fs::File::open(path).ok()?.take(32 << 20).read_to_end(&mut head).ok()?;
    parse(&head).ok()
}

fn tags_of(flac: &Flac) -> Vec<(String, String)> {
    let list = comments_of(flac).1;
    list.iter().filter_map(|i| i.split_once('=')).map(|(k, v)| (k.to_uppercase(), v.to_string())).collect()
}

pub fn song(path: &str) -> Song {
    let file = Path::new(path);
    let info = probe(file).unwrap_or(Value::Null);
    let none = Vec::new();
    let streams = info["streams"].as_array().unwrap_or(&none);
    let audio = streams.iter().find(|s| s["codec_type"] == "audio").cloned().unwrap_or(Value::Null);
    let picture = streams.iter().find(|s| s["codec_type"] == "video");

    let editable = is_flac(file);
    let flac = if editable { head_of(file) } else { None };
    let tags = flac.as_ref().map(tags_of).unwrap_or_else(|| {
        let mut list = Vec::new();
        for source in [&info["format"], &audio] {
            if let Some(map) = source["tags"].as_object() {
                list.extend(map.iter().filter_map(|(k, v)| Some((k.to_uppercase(), v.as_str()?.to_string()))));
            }
        }
        list
    });
    let get = |names: &[&str]| {
        let values: Vec<&str> = names
            .iter()
            .map(|n| tags.iter().filter(|(k, _)| k == n).map(|(_, v)| v.as_str()).collect::<Vec<_>>())
            .find(|v| !v.is_empty())
            .unwrap_or_default();
        values.join("; ")
    };
    let aliases: [&[&str]; 14] = [
        &["TITLE"], &["ARTIST"], &["ALBUMARTIST", "ALBUM ARTIST", "ALBUM_ARTIST"], &["ALBUM"], &["GENRE"],
        &["COMPOSER"], &["DATE", "YEAR"], &["TRACKNUMBER", "TRACK"], &["DISCNUMBER", "DISC"],
        &["TITLESORT"], &["ARTISTSORT"], &["ALBUMARTISTSORT"], &["ALBUMSORT"], &["LYRICS", "UNSYNCEDLYRICS"],
    ];
    let fields: HashMap<String, String> =
        FIELDS.iter().zip(aliases).map(|(f, names)| (f.to_string(), get(names))).collect();
    let bits = match number(&audio["bits_per_raw_sample"]) {
        0 => number(&audio["bits_per_sample"]),
        n => n,
    };
    let duration: f64 = info["format"]["duration"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let meta = fs::metadata(file).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let modified = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let per_second = |bytes: u64| if duration > 0.0 { (bytes as f64 * 8.0 / duration / 1000.0).round() as u32 } else { 0 };
    let total_kbps = per_second(size);
    // FLAC tidak menyimpan bit rate audio: hitung tanpa bagian tag dan gambar
    let kbps = match (number(&audio["bit_rate"]) / 1000, &flac) {
        (0, Some(f)) => per_second(size.saturating_sub(f.audio as u64)),
        (0, None) => total_kbps,
        (n, _) => n,
    };
    let md5 = flac
        .as_ref()
        .and_then(|f| f.blocks.iter().find(|(k, _)| *k == STREAMINFO))
        .and_then(|(_, b)| b.get(18..34))
        .map(|m| m.iter().map(|b| format!("{b:02x}")).collect())
        .unwrap_or_default();
    let mut pictures: Vec<PictureInfo> = flac
        .iter()
        .flat_map(|f| f.blocks.iter().filter(|(k, _)| *k == PICTURE))
        .filter_map(|(_, b)| read_picture(b))
        .map(|p| PictureInfo { kind: p.kind, mime: p.mime.clone(), width: p.width, height: p.height, size: p.data.len() })
        .collect();
    if let (true, Some(p)) = (flac.is_none(), picture) {
        pictures.push(PictureInfo {
            kind: 3,
            mime: p["codec_name"].as_str().unwrap_or("").to_uppercase(),
            width: number(&p["width"]),
            height: number(&p["height"]),
            size: 0,
        });
    }
    Song {
        path: path.to_string(),
        name: file.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        editable,
        title: fields["TITLE"].clone(),
        artist: fields["ARTIST"].clone(),
        codec: audio["codec_name"].as_str().unwrap_or("?").to_uppercase(),
        duration,
        size,
        kbps,
        total_kbps,
        modified,
        md5,
        pictures,
        rate: number(&audio["sample_rate"]),
        bits,
        channels: number(&audio["channels"]),
        fields,
        tags,
    }
}

fn check_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() || name.ends_with('.') || name.chars().any(|c| c < ' ' || "\\/:*?\"<>|".contains(c)) {
        return Err("Nama tidak boleh kosong atau memakai \\ / : * ? \" < > |".into());
    }
    Ok(name)
}

fn move_to(from: &Path, to: &Path) -> Result<(), String> {
    // beda huruf besar-kecil saja = file yang sama di Windows dan macOS, tidak di Linux
    let same = if cfg!(target_os = "linux") {
        from == to
    } else {
        from.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase()
    };
    if !same && to.exists() {
        return Err("Nama itu sudah dipakai.".into());
    }
    fs::rename(from, to).map_err(|e| e.to_string())
}

/// Ganti nama satu lagu (ekstensi tetap). File lirik .lrc senama ikut diganti.
pub fn rename_song(path: &str, name: &str) -> Result<String, String> {
    let from = PathBuf::from(path);
    let ext = from.extension().unwrap_or_default().to_string_lossy().into_owned();
    let to = from.with_file_name(format!("{}.{ext}", check_name(name)?));
    let (lyrics, new_lyrics) = (from.with_extension("lrc"), to.with_extension("lrc"));
    move_to(&from, &to)?;
    if lyrics.is_file() {
        let _ = move_to(&lyrics, &new_lyrics);
    }
    Ok(to.to_string_lossy().into_owned())
}

pub fn rename_folder(path: &str, name: &str) -> Result<String, String> {
    let from = PathBuf::from(path);
    if from.parent().is_none() || !from.is_dir() {
        return Err("Folder tidak bisa diganti namanya.".into());
    }
    let to = from.with_file_name(check_name(name)?);
    move_to(&from, &to)?;
    Ok(to.to_string_lossy().into_owned())
}

pub fn reveal(path: &str) {
    if !Path::new(path).exists() {
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{path}\"")).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        // pengelola file Linux tidak punya cara baku memilih file: buka foldernya
        if let Some(dir) = Path::new(path).parent() {
            let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
        }
    }
}
