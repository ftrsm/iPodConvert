#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod edit;
mod engine;
mod update;

use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

#[derive(Default)]
struct Job {
    busy: AtomicBool,
    stop: AtomicBool,
    closing: AtomicBool,
}

fn home(name: &str) -> PathBuf {
    let base = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    PathBuf::from(base).join(name)
}

const SETTINGS: &str = ".ipodconvert-rust.json";
const CACHE: &str = ".ipodconvert-rust-cache.json";

#[tauri::command]
fn load_settings() -> Value {
    // pemakaian pertama: ambil setelan versi Python kalau ada
    [SETTINGS, ".ipodconvert.json"]
        .iter()
        .find_map(|n| std::fs::read(home(n)).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_else(|| json!({}))
}

/// Kamus bahasa Inggris, satu file dengan versi Python.
#[tauri::command]
fn english() -> Value {
    serde_json::from_str(include_str!("../../assets/en.json")).expect("en.json")
}

#[tauri::command]
fn save_settings(settings: Value) {
    let _ = std::fs::write(home(SETTINGS), settings.to_string());
}

#[tauri::command]
async fn pick_folder(start: Option<String>) -> Option<String> {
    let mut dialog = rfd::AsyncFileDialog::new();
    if let Some(s) = start.filter(|s| Path::new(s).is_dir()) {
        dialog = dialog.set_directory(s);
    }
    dialog.pick_folder().await.map(|f| f.path().to_string_lossy().into_owned())
}

#[tauri::command]
async fn pick_folders(start: Option<String>) -> Vec<String> {
    let mut dialog = rfd::AsyncFileDialog::new();
    if let Some(s) = start.filter(|s| Path::new(s).is_dir()) {
        dialog = dialog.set_directory(s);
    }
    let folders = dialog.pick_folders().await.unwrap_or_default();
    folders.iter().map(|f| f.path().to_string_lossy().into_owned()).collect()
}

// Folder hasil bawaan: Music\iPodConvert. Kalau folder musik yang dimuat mencakupnya (folder hasil harus
// terpisah), dipakai iPodConvert di folder pengguna.
#[tauri::command]
fn default_output(app: AppHandle, sources: Vec<String>) -> String {
    let low = |p: &Path| std::path::PathBuf::from(p.to_string_lossy().to_lowercase());
    let clash = |out: &Path| sources.iter().any(|s| {
        let (s, t) = (low(Path::new(s)), low(out));
        s.starts_with(&t) || t.starts_with(&s)
    });
    let music = app.path().audio_dir().ok().map(|d| d.join("iPodConvert")).filter(|d| !clash(d));
    let home = || app.path().home_dir().ok().map(|d| d.join("iPodConvert"));
    music.or_else(home).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()
}

#[tauri::command]
fn only_dirs(paths: Vec<String>) -> Vec<String> {
    paths.into_iter().filter(|p| Path::new(p).is_dir()).collect()
}

#[tauri::command]
fn stop(job: State<'_, Arc<Job>>) {
    job.stop.store(true, Ordering::SeqCst);
}

/// Jalankan pekerjaan berat di thread terpisah, satu per satu.
async fn background<T: Send + 'static>(
    app: AppHandle,
    job: Arc<Job>,
    work: impl FnOnce(&AtomicBool, &mut dyn FnMut(&str, usize, usize)) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    if job.busy.swap(true, Ordering::SeqCst) {
        return Err("Masih ada proses yang berjalan.".into());
    }
    job.stop.store(false, Ordering::SeqCst);
    let (handle, state) = (app.clone(), job.clone());
    let result = tauri::async_runtime::spawn_blocking(move || {
        work(&state.stop, &mut |phase, n, total| {
            let _ = handle.emit("progress", json!({ "phase": phase, "n": n, "total": total }));
        })
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r);
    job.busy.store(false, Ordering::SeqCst);
    if job.closing.load(Ordering::SeqCst) {
        app.exit(0);
    }
    result
}

#[tauri::command]
async fn scan(app: AppHandle, job: State<'_, Arc<Job>>, sources: Vec<String>) -> Result<Option<Vec<engine::Album>>, String> {
    background(app, job.inner().clone(), move |stop, progress| {
        let albums = engine::scan(&sources, &home(CACHE), stop, progress)?;
        Ok((!stop.load(Ordering::SeqCst)).then_some(albums))
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    sources: Vec<String>,
    output: String,
    fmt: String,
    kbps: u32,
    overwrite: bool,
    art_size: u32,
    by_tags: bool,
    tidy: bool,
    only: Vec<String>,
    threads: usize,
}

#[tauri::command]
async fn convert(app: AppHandle, job: State<'_, Arc<Job>>, request: Request) -> Result<engine::Count, String> {
    background(app, job.inner().clone(), move |stop, progress| {
        let r = request;
        let options = engine::Options {
            fmt: r.fmt,
            kbps: r.kbps,
            overwrite: r.overwrite,
            art_size: r.art_size,
            by_tags: r.by_tags,
            tidy: r.tidy,
            only: Some(r.only.iter().map(PathBuf::from).collect()),
            threads: r.threads,
        };
        engine::convert_all(&r.sources, &r.output, &options, stop, progress)
    })
    .await
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn ffmpeg_info() -> Result<update::Info, String> {
    blocking(update::info).await
}

#[tauri::command]
async fn check_update() -> Result<update::Check, String> {
    blocking(update::check).await
}

#[tauri::command]
async fn install_update(app: AppHandle, job: State<'_, Arc<Job>>) -> Result<(), String> {
    background(app, job.inner().clone(), |stop, progress| update::install(stop, progress)).await
}

#[tauri::command]
fn revert_ffmpeg(job: State<'_, Arc<Job>>) -> Result<(), String> {
    if job.busy.load(Ordering::SeqCst) {
        return Err("Masih ada proses yang berjalan.".into());
    }
    update::revert()
}

/// Buka folder atau tautan dengan aplikasi bawaan sistem.
fn explorer(target: impl AsRef<std::ffi::OsStr>) {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(opener).arg(target).spawn();
}

#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
fn open_folder(path: String) {
    if Path::new(&path).is_dir() {
        explorer(path);
    }
}

/// Hanya tautan yang terdaftar di sini yang bisa dibuka.
#[tauri::command]
fn open_link(id: String) {
    let url = match id.as_str() {
        "releases" => "https://github.com/ftrsm/iPodConvert/releases/latest",
        "web" => "https://ftrsm.github.io",
        "zenpod" => "https://github.com/ishiichan-dayo/ZenPod",
        "ffmpeg" => "https://ffmpeg.org/download.html",
        "gyan" => "https://www.gyan.dev/ffmpeg/builds/",
        _ => return,
    };
    explorer(url);
}

#[tauri::command]
fn open_licenses(app: AppHandle) {
    let base = if cfg!(windows) {
        std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
    } else {
        app.path().resource_dir().ok()
    };
    let dir = base.map(|d| d.join("licenses"));
    if let Some(dir) = dir.filter(|d| d.is_dir()) {
        explorer(dir);
    }
}

#[tauri::command]
fn clear_cache() {
    let _ = std::fs::remove_file(home(CACHE));
}

/// Perubahan file asli hanya boleh saat tidak ada proses lain.
fn idle(job: &Job) -> Result<(), String> {
    if job.busy.load(Ordering::SeqCst) {
        return Err("Masih ada proses yang berjalan.".into());
    }
    Ok(())
}

#[tauri::command]
async fn song_details(paths: Vec<String>) -> Result<Vec<edit::Song>, String> {
    blocking(move || Ok(paths.iter().map(|p| edit::song(p)).collect())).await
}

#[tauri::command]
async fn save_tags(
    job: State<'_, Arc<Job>>,
    files: Vec<String>,
    changes: HashMap<String, String>,
    art: Option<edit::ArtRequest>,
) -> Result<(), String> {
    idle(&job)?;
    blocking(move || edit::save_tags(&files, &changes, art)).await
}

#[tauri::command]
async fn preview(path: String) -> Result<Option<String>, String> {
    blocking(move || Ok(edit::preview(&path))).await
}

#[tauri::command]
async fn pick_image() -> Option<String> {
    let dialog = rfd::AsyncFileDialog::new().add_filter("Images", &["jpg", "jpeg", "png", "bmp", "webp"]);
    dialog.pick_file().await.map(|f| f.path().to_string_lossy().into_owned())
}

/// Teks Indonesia untuk tampilan.
#[tauri::command]
fn indonesian() -> Value {
    serde_json::from_str(include_str!("../../assets/id.json")).expect("id.json")
}

#[tauri::command]
fn rename_item(job: State<'_, Arc<Job>>, path: String, name: String, folder: bool) -> Result<String, String> {
    idle(&job)?;
    if folder {
        edit::rename_folder(&path, &name)
    } else {
        edit::rename_song(&path, &name)
    }
}

#[tauri::command]
fn reveal(path: String) {
    edit::reveal(&path);
}

#[tauri::command]
async fn converted(output: String) -> Result<std::collections::HashMap<String, u64>, String> {
    blocking(move || Ok(engine::converted(&output))).await
}

#[tauri::command]
async fn check_app() -> Result<update::AppCheck, String> {
    blocking(update::check_app).await
}

#[tauri::command]
async fn install_app(app: AppHandle, job: State<'_, Arc<Job>>) -> Result<(), String> {
    background(app.clone(), job.inner().clone(), |stop, progress| update::install_app(stop, progress)).await?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// --cli SUMBER HASIL [FORMAT KBPS TIDY] : tanpa jendela, untuk pengujian.
fn cli(args: &[String]) -> i32 {
    let get = |i: usize, d: &str| args.get(i).cloned().unwrap_or_else(|| d.into());
    let options = engine::Options {
        fmt: get(2, "ALAC"),
        kbps: get(3, "0").parse().unwrap_or(0),
        overwrite: false,
        art_size: 400,
        by_tags: true,
        tidy: get(4, "0") == "1",
        only: None,
        threads: 0,
    };
    match engine::convert_all(&[get(0, "")], &get(1, ""), &options, &AtomicBool::new(false), &mut |_, _, _| {}) {
        Ok(c) if c.gagal == 0 => 0,
        Ok(c) => {
            eprintln!("{}", c.errors.join("\n"));
            1
        }
        Err(e) => {
            eprintln!("{e}");
            2
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--cli") {
        std::process::exit(cli(&args[1..]));
    }
    tauri::Builder::default()
        .manage(Arc::new(Job::default()))
        .invoke_handler(tauri::generate_handler![
            load_settings, english, save_settings, pick_folder, pick_folders, only_dirs, default_output, stop, scan, convert,
            ffmpeg_info, check_update, install_update, revert_ffmpeg, open_folder, open_link,
            open_licenses, clear_cache, app_version, platform,
            song_details, save_tags, rename_item, reveal,
            preview, pick_image, indonesian, converted, check_app, install_app
        ])
        .on_window_event(|window, event| {
            // tunggu lagu yang sedang dikerjakan selesai supaya tidak ada file setengah jadi
            if let WindowEvent::CloseRequested { api, .. } = event {
                let job = window.state::<Arc<Job>>();
                if job.busy.load(Ordering::SeqCst) {
                    job.stop.store(true, Ordering::SeqCst);
                    job.closing.store(true, Ordering::SeqCst);
                    api.prevent_close();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("gagal menjalankan aplikasi");
}
