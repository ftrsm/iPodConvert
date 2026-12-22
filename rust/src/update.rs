//! Pembaruan FFmpeg (LAME ikut di dalamnya). Hanya berjalan kalau diminta pengguna.
use crate::engine::{data_dir, run_exe, tool, AAC_ARGS};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const ARCHIVE: &str = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.7z";

#[derive(Serialize)]
pub struct Info {
    pub version: String,
    pub lame: String,
    pub updated: bool,
}

#[derive(Serialize)]
pub struct Check {
    pub current: String,
    pub latest: String,
    pub newer: bool,
}

fn args(list: &[&str], last: &Path) -> Vec<OsString> {
    let mut a: Vec<OsString> = list.iter().map(OsString::from).collect();
    a.push(last.into());
    a
}

fn version_of(ffmpeg: &Path) -> Result<String, String> {
    let out = run_exe(ffmpeg, ["-hide_banner", "-version"])?;
    // "ffmpeg version 9.1-essentials_build-..."
    Ok(out.split_whitespace().nth(2).and_then(|v| v.split('-').next()).unwrap_or("?").to_string())
}

/// Versi LAME tidak dicetak ffmpeg, tetapi tertulis di dalam MP3 buatannya.
fn lame_of(ffmpeg: &Path) -> String {
    let file = std::env::temp_dir().join(format!("ipodconvert-lame-{}.mp3", std::process::id()));
    let list = ["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "sine=d=0.3", "-c:a", "libmp3lame"];
    let data = run_exe(ffmpeg, args(&list, &file)).ok().and_then(|_| fs::read(&file).ok());
    let _ = fs::remove_file(&file);
    let found = data.and_then(|d| {
        let at = d.windows(5).position(|w| w.starts_with(b"LAME") && w[4].is_ascii_digit())?;
        let text: String = d[at + 4..].iter().take_while(|c| c.is_ascii_digit() || **c == b'.').map(|c| *c as char).collect();
        Some(text.trim_end_matches('.').to_string())
    });
    found.unwrap_or_else(|| "?".into())
}

pub fn info() -> Result<Info, String> {
    let ffmpeg = tool("ffmpeg");
    Ok(Info {
        version: version_of(&ffmpeg)?,
        lame: lame_of(&ffmpeg),
        updated: ffmpeg.starts_with(data_dir()),
    })
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .build()
}

fn text(url: &str) -> Result<String, String> {
    agent()
        .get(url)
        .call()
        .map_err(|_| "Tidak bisa menghubungi server FFmpeg.".to_string())?
        .into_string()
        .map(|s| s.trim().to_string())
        .map_err(|e| e.to_string())
}

fn numbers(version: &str) -> Vec<u32> {
    version.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn check() -> Result<Check, String> {
    let current = version_of(&tool("ffmpeg"))?;
    let latest = text(&format!("{ARCHIVE}.ver"))?;
    if latest.len() > 20 || !latest.starts_with(|c: char| c.is_ascii_digit()) {
        return Err("Jawaban server FFmpeg tidak dikenali.".into());
    }
    let newer = numbers(&latest) > numbers(&current);
    Ok(Check { current, latest, newer })
}

fn download(to: &Path, stop: &AtomicBool, progress: &mut dyn FnMut(&str, usize, usize)) -> Result<(), String> {
    let response = agent().get(ARCHIVE).call().map_err(|_| "Unduhan gagal.".to_string())?;
    let total: usize = response.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut reader = response.into_reader();
    let mut file = fs::File::create(to).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    let (mut done, mut shown) = (0usize, 0usize);
    loop {
        if stop.load(Ordering::SeqCst) {
            return Err("Dibatalkan.".into());
        }
        let n = reader.read(&mut buffer).map_err(|_| "Unduhan gagal.".to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
        file.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
        done += n;
        let mb = done >> 20;
        if mb != shown {
            shown = mb;
            progress("Mengunduh", mb, total >> 20);
        }
    }
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let want = text(&format!("{ARCHIVE}.sha256"))?;
    if want.split_whitespace().next().map(str::to_lowercase) != Some(got) {
        return Err("Sidik jari file unduhan tidak cocok.".into());
    }
    Ok(())
}

const LATEST: &str = "https://api.github.com/repos/ftrsm/iPodConvert/releases/latest";

#[derive(Serialize)]
pub struct AppCheck {
    pub current: String,
    pub latest: String,
    pub newer: bool,
    pub notes: String,
}

/// Rilis terbaru di GitHub (draf dan pre-release tidak ikut).
fn latest_release() -> Result<serde_json::Value, String> {
    let body = agent()
        .get(LATEST)
        .call()
        .map_err(|_| "Tidak bisa menghubungi GitHub.".to_string())?
        .into_string()
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&body).map_err(|e| e.to_string())
}

pub fn check_app() -> Result<AppCheck, String> {
    let release = latest_release()?;
    let current = env!("CARGO_PKG_VERSION").to_string();
    let latest = release["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    let newer = numbers(&latest) > numbers(&current);
    let notes = release["body"].as_str().unwrap_or("").chars().take(1500).collect();
    Ok(AppCheck { current, latest, newer, notes })
}

/// Unduh installer rilis terbaru, cocokkan sidik jarinya dengan yang dicatat GitHub, lalu jalankan.
pub fn install_app(stop: &AtomicBool, progress: &mut dyn FnMut(&str, usize, usize)) -> Result<(), String> {
    let release = latest_release()?;
    let asset = release["assets"]
        .as_array()
        .and_then(|list| list.iter().find(|a| {
            a["name"].as_str().is_some_and(|n| n.starts_with("iPodConvert-Setup-") && n.ends_with(".exe"))
        }))
        .ok_or("Installer tidak ada di rilis terbaru.")?;
    let name = asset["name"].as_str().unwrap_or_default();
    let url = asset["browser_download_url"].as_str().unwrap_or_default();
    if name.contains(['/', '\\']) || !url.starts_with("https://github.com/ftrsm/iPodConvert/") {
        return Err("Alamat unduhan tidak dikenali.".into());
    }
    let want = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or("Sidik jari file unduhan tidak cocok.")?;
    let target = std::env::temp_dir().join(name);
    let response = agent().get(url).call().map_err(|_| "Unduhan gagal.".to_string())?;
    let total: usize = response.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut reader = response.into_reader();
    let mut file = fs::File::create(&target).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    let mut done = 0usize;
    loop {
        if stop.load(Ordering::SeqCst) {
            return Err("Dibatalkan.".into());
        }
        let n = reader.read(&mut buffer).map_err(|_| "Unduhan gagal.".to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
        file.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
        done += n;
        progress("Mengunduh", done >> 20, total >> 20);
    }
    drop(file);
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if !got.eq_ignore_ascii_case(want) {
        let _ = fs::remove_file(&target);
        return Err("Sidik jari file unduhan tidak cocok.".into());
    }
    std::process::Command::new(&target).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find(&path, name) {
                return Some(found);
            }
        } else if path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(path);
        }
    }
    None
}

/// FFmpeg baru harus bisa membuat ALAC, AAC, dan MP3 sebelum dipakai.
fn self_test(dir: &Path, work: &Path) -> Result<(), String> {
    let (ffmpeg, ffprobe) = (dir.join("ffmpeg.exe"), dir.join("ffprobe.exe"));
    let source = work.join("uji.flac");
    let make = ["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "sine=d=1", "-c:a", "flac"];
    run_exe(&ffmpeg, args(&make, &source))?;
    let aac: Vec<&str> = AAC_ARGS.iter().copied().chain(["-b:a", "256k"]).collect();
    let cases: [(&str, &str, Vec<&str>); 3] = [
        ("uji-alac.m4a", "alac", vec!["-c:a", "alac", "-sample_fmt", "s16p"]),
        ("uji-aac.m4a", "aac", aac),
        ("uji.mp3", "mp3", vec!["-c:a", "libmp3lame", "-b:a", "320k", "-id3v2_version", "3"]),
    ];
    for (name, codec, options) in cases {
        let out = work.join(name);
        let mut a: Vec<OsString> = ["-nostdin", "-v", "error", "-y", "-i"].iter().map(OsString::from).collect();
        a.push(source.clone().into());
        a.extend(options.iter().map(OsString::from));
        a.push(out.clone().into());
        run_exe(&ffmpeg, a)?;
        let probe = ["-v", "error", "-show_entries", "stream=codec_name", "-of", "csv=p=0"];
        if run_exe(&ffprobe, args(&probe, &out))?.trim() != codec {
            return Err("FFmpeg baru tidak lolos uji, yang lama tetap dipakai.".into());
        }
    }
    Ok(())
}

pub fn install(stop: &AtomicBool, progress: &mut dyn FnMut(&str, usize, usize)) -> Result<(), String> {
    let work = data_dir().join("update");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result = install_in(&work, stop, progress);
    let _ = fs::remove_dir_all(&work);
    result
}

fn install_in(work: &Path, stop: &AtomicBool, progress: &mut dyn FnMut(&str, usize, usize)) -> Result<(), String> {
    let archive = work.join("ffmpeg.7z");
    download(&archive, stop, progress)?;
    progress("Membuka paket", 0, 0);
    let unpacked = work.join("isi");
    sevenz_rust::decompress_file(&archive, &unpacked).map_err(|e| format!("Paket tidak bisa dibuka: {e}"))?;

    let fresh = work.join("baru");
    fs::create_dir_all(&fresh).map_err(|e| e.to_string())?;
    for (name, required) in [("ffmpeg.exe", true), ("ffprobe.exe", true), ("LICENSE", false), ("README.txt", false)] {
        match find(&unpacked, name) {
            Some(from) => {
                fs::copy(from, fresh.join(name)).map_err(|e| e.to_string())?;
            }
            None if required => return Err("Paket tidak lengkap.".into()),
            None => {}
        }
    }
    progress("Menguji", 0, 0);
    self_test(&fresh, work)?;

    let target = data_dir().join("ffmpeg");
    if target.exists() {
        fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
    }
    fs::rename(&fresh, &target).map_err(|e| e.to_string())
}

pub fn revert() -> Result<(), String> {
    let target = data_dir().join("ffmpeg");
    if target.exists() {
        fs::remove_dir_all(target).map_err(|e| e.to_string())?;
    }
    Ok(())
}
