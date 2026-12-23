const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const $ = (id) => document.getElementById(id);
const QUALITY = {
  ALAC: ["lossless"],
  AAC: ["320", "256", "224", "192", "160", "128"],
  MP3: ["320", "256", "224", "192", "160", "128"],
};

// Profil iPod: format bawaan, pilihan yang boleh, dan penjelasannya.
const PROFILES = {
  "": { allow: ["AAC", "MP3", "ALAC"], tip: "" }, // belum dipilih
  ipod12: { fmt: "AAC", quality: "192", allow: ["AAC", "MP3"], tip: "Tanpa ALAC. AAC butuh firmware 1.3 ke atas, kalau tidak terbaca pakai MP3. Butuh FireWire." },
  ipod34: { fmt: "AAC", quality: "192", allow: ["AAC", "MP3", "ALAC"], warn: "ALAC bisa diputar, tetapi boros baterai di iPod ini.", tip: "AAC 192 irit tempat dan baterai." },
  ipod5: { fmt: "AAC", quality: "256", allow: ["AAC", "MP3", "ALAC"], tip: "AAC 256 seimbang antara kualitas dan tempat." },
  classic: { fmt: "ALAC", quality: "lossless", allow: ["AAC", "MP3", "ALAC"], tip: "Kapasitas besar, lossless masuk akal." },
  nano: { fmt: "AAC", quality: "256", allow: ["AAC", "MP3", "ALAC"], note: "ZenPod: sebagian eksperimental, iTunes bisa", tip: "Transfer ZenPod untuk sebagian model nano masih eksperimental. iTunes biasa bisa dipakai." },
  shuffle: { fmt: "AAC", quality: "192", allow: ["AAC", "MP3", "ALAC"], warn: "ALAC hanya untuk shuffle 3rd dan 4th gen.", note: "ZenPod: eksperimental, iTunes bisa", tip: "Tanpa layar, kapasitas kecil. Transfer ZenPod masih eksperimental, iTunes biasa bisa dipakai." },
  touch: { fmt: "AAC", quality: "256", allow: ["AAC", "MP3", "ALAC"], note: "Transfer lewat iTunes / Apple Devices", tip: "Masukkan lewat iTunes atau Apple Devices, bukan ZenPod." },
  custom: { allow: ["AAC", "MP3", "ALAC"], tip: "Format dan kualitas ditentukan sendiri di Pengaturan." },
};
const DEFAULTS = { art: "400", layout: "Artis / Tahun - Album (dari tag)", threads: "0", tidy: true };

// Kapasitas standar tiap iPod; selebihnya hanya mungkin dengan flash mod (GB).
const STOCK = { ipod12: [5, 10, 20], ipod34: [10, 15, 20, 30, 40, 60], ipod5: [30, 60, 80], classic: [80, 120, 160] };
const FLASH = [32, 64, 128, 256, 512, 1000, 2000];
const FIXED = { nano: [1, 2, 4, 8, 16], shuffle: [0.5, 1, 2, 4], touch: [8, 16, 32, 64, 128, 256], custom: [8, 30, 80, 160, 512, 1000, 2000] };

// done: file sumber yang hasilnya sudah ada di folder hasil -> ukuran hasil
let done_ = {}, capacity = "0";
// folder lagu terakhir, hanya untuk titik awal jendela pilih folder
let lastDir = "";
// folder hasil bawaan; disimpan kosong selama pengguna belum menggantinya
let autoOut = "";

async function fillOutput() {
  const value = $("output").value.trim();
  if (value && value !== autoOut) return;
  autoOut = await invoke("default_output", { sources });
  $("output").value = autoOut;
}
const arts = new Map();

let lang = "en", updating = false;
// checked: file lagu yang dicentang. expanded: satu file dari tiap album yang dibuka.
let sources = [], albums = [], checked = new Set(), expanded = new Set(), loaded = false;
let sortBy = "artist", reverse = false, busy = false, began = 0, phaseBegan = 0, phase = "", done = 0, total = 0, stopping = false;

let english = {}, indonesian = {};
let os = "windows", SEP = "\\"; // diisi saat mulai: "windows", "linux", atau "macos"
// Kunci teks adalah pengenal; kamusnya assets/en.json dan assets/id.json.
const t = (text, values = {}) => ((lang === "en" ? english : indonesian)[text] ?? text)
  .replace(/\{(\w+)\}/g, (all, name) => values[name] ?? all);
function applyLanguage() {
  document.documentElement.lang = lang;
  document.querySelectorAll("[data-lang]").forEach((b) => b.classList.toggle("on", b.dataset.lang === lang));
  document.querySelectorAll("[data-t]").forEach((e) => { e.textContent = t(e.dataset.t); });
  document.querySelectorAll("[data-tp]").forEach((e) => { e.placeholder = t(e.dataset.tp); });
  fillCapacity();
  formatNote();
  renderSources();
  render();
}

const fmt = () => document.querySelector('input[name="fmt"]:checked').value;
const say = (text) => { $("status").textContent = text; };
const clock = (s) => {
  s = Math.floor(s);
  const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, ss = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
};

function settings() {
  return {
    schema: 3, lastDir: sources.at(-1) ?? lastDir, output: $("output").value.trim() === autoOut ? "" : $("output").value.trim(), profile: $("profile").value, fmt: fmt(),
    quality: $("quality").value, art: $("art").value, layout: $("layout").value, threads: $("threads").value,
    tidy: $("tidy").checked, theme: $("theme").value, lang,
    openAfter: $("openAfter").checked, sound: $("sound").checked, capacity, autoUpdate: $("autoUpdate").checked,
  };
}
const save = () => invoke("save_settings", { settings: settings() });

function setFormat(value, quality) {
  document.querySelector(`input[name="fmt"][value="${value}"]`).checked = true;
  $("quality").replaceChildren(...QUALITY[value].map((q) => new Option(q)));
  $("quality").value = quality ?? (QUALITY[value].includes("256") ? "256" : QUALITY[value][0]);
  formatNote();
}

function formatNote() {
  const profile = PROFILES[$("profile").value];
  const quality = $("quality").value;
  $("unit").hidden = fmt() === "ALAC";
  document.querySelectorAll('input[name="fmt"]').forEach((r) => { r.disabled = !profile.allow.includes(r.value); });
  $("formatWarning").textContent = fmt() === "ALAC" && profile.warn ? t(profile.warn) : "";
  $("profile").dataset.tip = profile.tip;
  summary();
}

function useProfile() {
  const profile = PROFILES[$("profile").value];
  if (profile.fmt) setFormat(profile.fmt, profile.quality);
  else formatNote();
}

function applyTheme() {
  const theme = $("theme").value;
  document.documentElement.dataset.theme = theme;
  appWindow.setTheme(theme === "light" || theme === "lcd" ? "light" : "dark");
}

const extension = (file) => file.split(".").pop().toUpperCase();
const stem = (file) => baseName(file).replace(/\.[^.]+$/, "");
const megabytes = (bytes) => `${Math.round(bytes / 1e6).toLocaleString("en-US")} MB`;

function format(a) {
  if (!a.flac) return extension(a.files[0]);
  return a.bits > 16 || a.rate > 48000 ? `FLAC ${a.bits}/${a.rate / 1000}` : "FLAC 16";
}

// Perkiraan ukuran hasil untuk satu lagu.
function estimate(a, i) {
  if (a.files[i] in done_) return done_[a.files[i]];
  if (extension(a.files[i]) !== "FLAC") return a.sizes[i];
  if (fmt() !== "ALAC") return a.durations[i] * (Number($("quality").value) || 0) * 125;
  return a.bits > 16 || a.rate > 48000 ? a.durations[i] * 900 * 125 : a.sizes[i] * 1.03;
}

// 0 = semua lagu dicentang, 1 = sebagian, 2 = tidak ada
function mark(a) {
  const n = a.files.filter((f) => checked.has(f)).length;
  return n === a.files.length ? 0 : n ? 1 : 2;
}

function toggle(files) {
  const all = files.every((f) => checked.has(f));
  files.forEach((f) => (all ? checked.delete(f) : checked.add(f)));
  render();
}

const searchWords = () => $("search").value.toLowerCase().split(/\s+/).filter(Boolean);
const matches = (text, words) => words.every((w) => text.toLowerCase().includes(w));

function visible() {
  const words = searchWords();
  return albums.map((_, i) => i).filter((i) => {
    const a = albums[i], name = `${a.artist} ${a.year} ${a.album}`;
    return matches(name, words) || a.files.some((f) => matches(`${name} ${stem(f)}`, words));
  });
}

function sortValue(i) {
  const a = albums[i];
  return {
    check: mark(a), artist: a.artist.toLowerCase(), year: a.year, album: a.album.toLowerCase(),
    tracks: a.files.length, format: (a.flac ? 1e9 : 0) + a.bits * 1e6 + a.rate, size: a.size,
  }[sortBy];
}

function compare(i, j) {
  const pairs = [[sortValue(i), sortValue(j)]];
  for (const k of ["artist", "year", "album"]) pairs.push([albums[i][k].toLowerCase(), albums[j][k].toLowerCase()]);
  for (const [x, y] of pairs) if (x !== y) return (x < y ? -1 : 1) * (reverse ? -1 : 1);
  return 0;
}

function cell(text, cls) {
  const td = document.createElement("td");
  td.textContent = text;
  td.title = text;
  if (cls) td.className = cls;
  return td;
}

function boxCell(isChecked, partly) {
  const td = document.createElement("td"), box = document.createElement("input");
  box.type = "checkbox";
  box.checked = isChecked;
  box.indeterminate = !!partly;
  td.className = "c";
  td.append(box);
  return td;
}

function songRow(a, i) {
  const file = a.files[i], tr = document.createElement("tr");
  tr.className = checked.has(file) ? "song on" : "song";
  const name = cell(stem(file), "name");
  name.colSpan = 3;
  tr.append(boxCell(checked.has(file)), name, cell(clock(a.durations[i]), "c"), cell(extension(file), "c"),
    cell(megabytes(a.sizes[i]), "r"), statusCell(file in done_ ? 1 : 0, 1));
  tr.onclick = () => toggle([file]);
  tr.oncontextmenu = (e) => openMenu(e, songTarget(file));
  return tr;
}

function render() {
  const words = searchWords();
  const rows = visible().sort(compare).flatMap((i) => {
    const a = albums[i], tr = document.createElement("tr"), state = mark(a);
    const name = `${a.artist} ${a.year} ${a.album}`;
    // pencarian judul lagu langsung memperlihatkan lagunya
    const found = !matches(name, words);
    const open = found || a.files.some((f) => expanded.has(f));
    tr.className = state < 2 ? "on" : "";
    const artist = cell(a.artist), arrow = document.createElement("button");
    arrow.className = "arrow";
    arrow.textContent = open ? "▾" : "▸";
    arrow.onclick = (e) => {
      e.stopPropagation();
      if (open) a.files.forEach((f) => expanded.delete(f));
      else expanded.add(a.files[0]);
      render();
    };
    artist.prepend(arrow);
    arrow.after(artOf(a));
    tr.append(boxCell(state === 0, state === 1), artist, cell(a.year, "c"), cell(a.album),
      cell(a.files.length, "c"), cell(format(a), "c"), cell(megabytes(a.size), "r"),
      statusCell(a.files.filter((f) => f in done_).length, a.files.length));
    tr.onclick = () => toggle(a.files);
    tr.oncontextmenu = (e) => openMenu(e, albumTarget(a));
    const songs = !open ? [] : a.files
      .map((f, n) => (!found || matches(`${name} ${stem(f)}`, words) ? songRow(a, n) : null))
      .filter(Boolean);
    return [tr, ...songs];
  });
  $("rows").replaceChildren(...rows);
  document.querySelectorAll("th[data-key]").forEach((th) => {
    th.textContent = t(th.dataset.label) + (th.dataset.key === sortBy ? (reverse ? " ▼" : " ▲") : "");
  });
  const shown = visible().flatMap((i) => albums[i].files), marked = shown.filter((f) => checked.has(f)).length;
  $("allBox").checked = shown.length > 0 && marked === shown.length;
  $("allBox").indeterminate = marked > 0 && marked < shown.length;
  $("sortCheck").classList.toggle("on", sortBy === "check");
  $("sortCheck").textContent = sortBy === "check" ? (reverse ? "▼" : "▲") : "⇅";
  $("empty").style.display = albums.length ? "none" : "flex";
  summary();
}

function statusCell(n, total) {
  const td = document.createElement("td"), span = document.createElement("span"), dot = document.createElement("span");
  td.className = "status";
  span.className = n === total ? "done" : n ? "part" : "new";
  dot.className = "dot";
  span.append(dot, n === total ? t("Sudah") : n ? t("{n} dari {total}", { n, total }) : t("Baru"));
  td.append(span);
  return td;
}

// Sampul kecil; inisial artis dipakai sampai gambarnya terbaca.
function artOf(a) {
  const key = a.files[0];
  if (!arts.has(key)) {
    arts.set(key, null);
    artQueue = artQueue.then(() => loadArt(key));
  }
  const src = arts.get(key);
  const el = document.createElement(src ? "img" : "span");
  el.className = "art";
  if (src) el.src = src;
  else {
    el.textContent = [...a.artist][0] ?? "";
    el.style.background = `hsl(${[...a.artist].reduce((h, c) => h + c.charCodeAt(0), 0) * 7 % 360} 45% 50%)`;
  }
  return el;
}

let artQueue = Promise.resolve(), artTimer;
async function loadArt(key) {
  try {
    const data = await invoke("preview", { path: key });
    if (!data) return;
    const image = new Image();
    image.src = data;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 40;
    canvas.getContext("2d").drawImage(image, 0, 0, 40, 40);
    arts.set(key, canvas.toDataURL("image/jpeg", 0.8));
    artTimer ??= setTimeout(() => { artTimer = null; render(); }, 250);
  } catch { /* tanpa sampul */ }
}

async function refreshDone() {
  try {
    done_ = await invoke("converted", { output: $("output").value.trim() });
  } catch {
    done_ = {};
  }
  render();
}

function fillCapacity() {
  const profile = $("profile").value, stock = STOCK[profile];
  if (!profile) return $("capacity").replaceChildren(new Option(t("Tidak ada"), "0"));
  const list = stock ? [...new Set([...stock, ...FLASH])].sort((x, y) => x - y) : FIXED[profile] ?? FIXED.custom;
  const label = (g) => (g < 1 ? `${g * 1000} MB` : g >= 1000 ? `${g / 1000} TB` : `${g} GB`)
    + (stock && !stock.includes(g) ? " (flash mod)" : "");
  $("capacity").replaceChildren(new Option(t("Tidak ada"), "0"), ...list.map((g) => new Option(label(g), g)));
  if (!list.map(String).includes(capacity)) capacity = "0";
  $("capacity").value = capacity;
}

function specs() {
  $("specs").hidden = !$("profile").value;
  const format = fmt(), note = PROFILES[$("profile").value].note;
  const list = [format === "ALAC" ? "ALAC lossless" : `${format} ${$("quality").value} kbps`,
    format === "ALAC" ? "16-bit" : format === "AAC" ? "AAC-LC" : "ID3v2.3", t("maks 48 kHz"), t("Sampul {px} px", { px: $("art").value })];
  if (note) list.push(t(note));
  const title = document.createElement("b"), change = document.createElement("a");
  title.textContent = t("Hasil");
  change.textContent = t("Ubah");
  change.onclick = () => { showTab("convert"); $("settings").showModal(); };
  $("specs").replaceChildren(title, ...list.map((x) => Object.assign(document.createElement("span"), { textContent: x })), change);
}

const amount = (bytes) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.round(bytes / 1e6)} MB`);

// Meteran tidak membaca iPod: yang dihitung isi folder hasil ditambah yang dicentang.
function meter() {
  const size = Number($("capacity").value), show = size > 0 && albums.length > 0;
  $("meter").hidden = $("meterSpace").hidden = !show;
  $("summary").hidden = show;
  if (!show) return;
  const have = Object.values(done_).reduce((sum, x) => sum + x, 0);
  let pick = 0, count = 0, chosen = 0;
  for (const a of albums) {
    let any = false;
    a.files.forEach((f, i) => { if (checked.has(f) && !(f in done_)) { pick += estimate(a, i); count++; any = true; } });
    if (any) chosen++;
  }
  const use = size * 1e9 * 0.97, left = use - have - pick;
  const level = left < 0 ? "over" : have + pick > use * 0.9 ? "warn" : "";
  const first = Math.min(100, (have / use) * 100);
  $("meterDone").style.width = `${first}%`;
  $("meterPick").style.width = `${Math.min(100 - first, (pick / use) * 100)}%`;
  $("meter").className = level;
  const fit = level === "over" ? t("✖ Tidak muat. Lebih sekitar {size}", { size: amount(-left) })
    : level === "warn" ? t("▲ Hampir penuh. Sisa sekitar {size}", { size: amount(left) })
      : t("✔ Muat. Sisa sekitar {size}", { size: amount(left) });
  const what = count ? t("{albums} album, {songs} lagu dipilih ({size} {fmt})", { albums: chosen, songs: count, size: amount(pick), fmt: fmt() })
    : checked.size ? t("yang dicentang sudah dikonversi") : t("centang album yang mau dikonversi");
  $("meterText").textContent = `${fit} · ${what}`;
  $("meter").title = t("Sudah dikonversi {have}. Ini tidak membaca isi iPod, hanya folder hasil ditambah yang dicentang.", { have: amount(have) });
  $("meterHint").textContent = $("profile").value === "classic" && size > 128 && !STOCK.classic.includes(size)
    ? t("Flash mod di atas 128 GB: aman di 7th gen; 6th dan 6.5 gen perlu ganti firmware juga.") : "";
}

async function checkApp(quiet) {
  if (!quiet) $("appStatus").textContent = t("Memeriksa...");
  try {
    const c = await invoke("check_app");
    if (!c.newer) {
      if (!quiet) $("appStatus").textContent = t("✔ Sudah versi terbaru ({current})", c);
      return;
    }
    $("appStatus").textContent = t("Versi {latest} tersedia", c);
    if (quiet && (busy || document.querySelector("dialog[open]"))) return;
    $("updateTitle").textContent = t("Versi {latest} tersedia", c);
    $("updateNotes").textContent = c.notes;
    $("update").showModal();
  } catch (e) {
    if (!quiet) $("appStatus").textContent = t(String(e));
  }
}

async function installApp() {
  $("update").close();
  if (busy) return;
  updating = true;
  $("appStatus").textContent = t("Mengunduh");
  say(t("Mengunduh"));
  summary();
  try {
    await invoke("install_app");
  } catch (e) {
    $("appStatus").textContent = t(String(e));
    say(t(String(e)));
  }
  updating = false;
  summary();
}

function summary() {
  specs();
  meter();
  let chosen = 0, size = 0, partly = false;
  for (const a of albums) {
    a.files.forEach((f, i) => { if (checked.has(f)) size += estimate(a, i); });
    const state = mark(a);
    if (state < 2) chosen++;
    if (state === 1) partly = true;
  }
  const songs = checked.size;
  $("summary").textContent = !albums.length ? "" : !$("profile").value ? t("Pilih iPod dulu.") : !songs
    ? t("{n} album. Klik album yang mau dikonversi.", { n: albums.length })
    : t("Dipilih {albums} album, {songs} lagu, hasil ±{size} GB ({fmt})",
      { albums: chosen, songs, size: (size / 1e9).toFixed(1), fmt: fmt() });
  $("go").disabled = updating || (!busy && !$("profile").value);
  $("go").textContent = busy ? "Stop" : !songs ? t("Convert")
    : partly ? t("Convert {n} song(s)", { n: songs }) : t("Convert {n} album", { n: chosen });
}

function renderSources() {
  const chips = sources.map((s) => {
    const span = document.createElement("span");
    span.className = "chip";
    span.textContent = s;
    return span;
  });
  if (!chips.length) {
    const hint = document.createElement("span");
    hint.className = "hint";
    hint.textContent = t("Belum ada folder lagu.");
    chips.push(hint);
  }
  $("sources").replaceChildren(...chips);
}

function showTime() {
  if (!busy || updating || stopping) return;
  const now = performance.now() / 1000;
  let text = total ? `${t(phase)} ${done} / ${total}` : `${t(phase)}...`;
  text += `  ·  ${t("berjalan {time}", { time: clock(now - began) })}`;
  const spent = now - phaseBegan;
  if (done >= 3 && spent >= 3 && done < total) text += `  ·  ${t("sisa ±{time}", { time: clock((spent / done) * (total - done)) })}`;
  say(text);
}
setInterval(showTime, 200);

function start(first) {
  busy = true;
  stopping = false;
  began = phaseBegan = performance.now() / 1000;
  phase = first;
  done = total = 0;
  $("bar").value = 0;
  summary();
}

async function load() {
  if (busy) return;
  arts.clear();
  const keep = checked;
  albums = [];
  checked = new Set();
  loaded = false;
  $("search").value = "";
  render();
  await fillOutput();
  if (!sources.length) return say(t("Pilih atau seret folder lagu ke sini."));
  start("Membaca daftar");
  let message = t("Siap.");
  try {
    const result = await invoke("scan", { sources });
    if (result) {
      albums = result;
      loaded = true;
      albums.forEach((a) => a.files.forEach((f) => keep.has(f) && checked.add(f)));
    } else {
      checked = keep;
      message = t("Dibatalkan.");
    }
  } catch (e) {
    message = t(String(e));
  }
  busy = false;
  say(message);
  await refreshDone();
}

// Folder di dalam folder yang sudah ada tidak dimasukkan dua kali.
async function addFolders(paths) {
  if (busy) return say(t("Tunggu proses selesai, lalu seret lagi."));
  const norm = (p) => p.toLowerCase().replace(/[\\/]+$/, "") + SEP;
  let added = false;
  for (const path of await invoke("only_dirs", { paths })) {
    if (sources.some((s) => norm(path).startsWith(norm(s)))) continue;
    sources = sources.filter((s) => !norm(s).startsWith(norm(path))).concat(path);
    added = true;
  }
  if (!added) return say(t("Tidak ada folder baru (file satuan atau folder sudah ada di daftar)."));
  renderSources();
  await save();
  load();
}

async function go() {
  if (busy) {
    stopping = true;
    say(t("Menghentikan..."));
    return invoke("stop");
  }
  if (!$("profile").value) return say(t("Pilih iPod dulu."));
  if (!sources.length) return $("add").click();
  if (!loaded) return load();
  if (!checked.size) return say(t("Klik dulu album yang mau dikonversi."));
  if (!$("output").value.trim()) {
    const folder = await invoke("pick_folder", {});
    if (!folder) return;
    $("output").value = folder;
  }
  await save();
  const request = {
    sources, output: $("output").value.trim(), fmt: fmt(), kbps: Number($("quality").value) || 0,
    overwrite: $("overwrite").checked, artSize: Number($("art").value), byTags: $("layout").selectedIndex === 0,
    threads: Number($("threads").value), tidy: $("tidy").checked, only: [...checked],
  };
  start("Menyiapkan");
  const poll = setInterval(refreshDone, 1500); // kolom Status bergerak selama konversi
  let message;
  try {
    const c = await invoke("convert", { request });
    message = `${t("Selesai: {selesai} baru, {dilewati} sudah ada, {gagal} gagal, {batal} dibatalkan.", c)}  ${t("Waktu: {time}", { time: clock(performance.now() / 1000 - began) })}`;
    if (c.errors.length) {
      $("message").textContent = `${t("Ada yang gagal")}:\n\n` + c.errors.slice(0, 15).join("\n");
      $("dialog").showModal();
    }
    if ($("sound").checked) beep();
    if ($("openAfter").checked && c.selesai) invoke("open_folder", { path: request.output });
  } catch (e) {
    message = t(String(e));
  }
  clearInterval(poll);
  busy = false;
  say(message);
  await refreshDone();
}

function beep() {
  const audio = new AudioContext(), gain = audio.createGain();
  gain.gain.value = 0.08;
  gain.connect(audio.destination);
  [880, 1320].forEach((frequency, i) => {
    const tone = audio.createOscillator();
    tone.frequency.value = frequency;
    tone.connect(gain);
    tone.start(audio.currentTime + i * 0.16);
    tone.stop(audio.currentTime + i * 0.16 + 0.13);
  });
  setTimeout(() => audio.close(), 800);
}

async function showFfmpeg() {
  try {
    const info = await invoke("ffmpeg_info");
    $("ffVersion").textContent = `FFmpeg ${info.version}  (LAME ${info.lame})`;
    $("ffRevert").hidden = !info.updated;
  } catch (e) {
    $("ffVersion").textContent = t(String(e));
  }
}

async function ffmpegCheck() {
  $("ffInstall").hidden = true;
  $("ffStatus").textContent = t("Memeriksa...");
  try {
    const c = await invoke("check_update");
    $("ffInstall").hidden = !c.newer;
    $("ffStatus").textContent = c.newer
      ? t("Versi {latest} tersedia, unduhan sekitar 35 MB.", c)
      : t("Sudah versi terbaru ({latest}).", c);
  } catch (e) {
    $("ffStatus").textContent = t(String(e));
  }
}

async function ffmpegInstall() {
  if (busy) return ($("ffStatus").textContent = t("Masih ada proses yang berjalan."));
  busy = updating = true;
  $("ffInstall").disabled = true;
  summary();
  try {
    await invoke("install_update");
    $("ffStatus").textContent = t("FFmpeg sudah diperbarui.");
    $("ffInstall").hidden = true;
  } catch (e) {
    $("ffStatus").textContent = t(String(e));
  }
  busy = updating = false;
  $("ffInstall").disabled = false;
  summary();
  showFfmpeg();
}

// ---- menu klik kanan: Get Info, Rename, Details, File Explorer ----

const baseName = (p) => p.split(SEP).pop();
const parentOf = (p) => p.slice(0, p.lastIndexOf(SEP));

// Folder album: induk bersama semua lagunya ("CD 1", "CD 2" naik satu tingkat).
function albumFolder(a) {
  const folders = [...new Set(a.files.map(parentOf))];
  if (folders.length === 1) return folders[0];
  const parents = [...new Set(folders.map(parentOf))];
  return parents.length === 1 && folders.every((f) => /^(cd|disc|disk)\s*\d+$/i.test(baseName(f))) ? parents[0] : null;
}

const albumTarget = (a) => ({ album: a, files: a.files, label: `${a.artist} - ${a.album}`, folder: albumFolder(a) });
const songTarget = (path) => ({ song: path, files: [path], label: baseName(path) });

function closeMenu() {
  $("menu").hidden = true;
}

function openMenu(event, target) {
  event.preventDefault();
  event.stopPropagation();
  const menu = $("menu"), head = document.createElement("div");
  head.textContent = target.label;
  const item = (text, enabled, run) => {
    const button = document.createElement("button");
    button.textContent = t(text);
    button.disabled = !enabled;
    button.onclick = () => { closeMenu(); run(); };
    return button;
  };
  const editable = !busy && target.files.some((f) => extension(f) === "FLAC");
  menu.replaceChildren(head,
    item("Get Info...", editable, () => openInfo(target)),
    item("Rename...", !busy && !!(target.song || target.folder), () => openRename(target)),
    item("Details...", true, () => openDetails(target)),
    item(os === "windows" ? "Tampilkan di File Explorer" : "Tampilkan di pengelola file", true, () => invoke("reveal", { path: target.song ?? target.folder ?? target.files[0] })));
  menu.hidden = false;
  menu.style.left = `${Math.min(event.clientX, innerWidth - menu.offsetWidth - 6)}px`;
  menu.style.top = `${Math.min(event.clientY, innerHeight - menu.offsetHeight - 6)}px`;
}

// ---- Details ----

function node(tag, text, cls) {
  const element = document.createElement(tag);
  if (text !== undefined) element.textContent = text;
  if (cls) element.className = cls;
  return element;
}

function rowsTable(rows) {
  const table = document.createElement("table");
  for (const [name, value] of rows) {
    const tr = table.insertRow();
    tr.insertCell().textContent = name;
    tr.insertCell().textContent = value;
  }
  return table;
}

const channelName = (n) => (n === 1 ? t("Mono") : n === 2 ? t("Stereo") : t("{n} kanal", { n }));
const PICTURE_KINDS = { 3: "Front cover", 4: "Back cover" };
let detailsText = "";

// apa yang terjadi pada lagu ini saat dikonversi dengan setelan sekarang
function conversionNote(song) {
  const target = fmt() === "ALAC" ? "ALAC 16-bit" : `${fmt()} ${$("quality").value} kbps`;
  if (song.editable) return t("Dikonversi ke {target}", { target });
  if (song.codec === "MP3" || song.codec === "AAC" || song.codec === "ALAC") return t("Disalin apa adanya");
  return t("Dikonversi ke {target}", { target });
}

function showSections(title, chips, sections) {
  $("detailsTitle").textContent = title;
  $("detailsChips").replaceChildren(...chips);
  const nodes = [], lines = [title];
  for (const [heading, rows, folded] of sections) {
    if (!rows.length) continue;
    const box = node(folded ? "details" : "div");
    if (folded) {
      box.open = rows.length <= 40;
      box.append(node("summary", `${heading} (${rows.length})`));
    } else box.append(node("h4", heading));
    box.append(rowsTable(rows));
    nodes.push(box);
    lines.push("", heading, ...rows.map(([name, value]) => `${name}: ${value}`));
  }
  $("detailsBody").replaceChildren(...nodes);
  detailsText = lines.join("\n");
  $("details").showModal();
}

async function openDetails(target) {
  if (!target.song) {
    const a = target.album;
    return showSections(target.label, [], [[t("Album"), [
      [t("Lagu"), a.files.length],
      [t("Durasi"), clock(a.durations.reduce((n, d) => n + d, 0))],
      [t("Ukuran"), megabytes(a.size)],
      [t("Format"), format(a)],
      [t("Lokasi"), target.folder ?? parentOf(a.files[0])],
    ]]]);
  }
  const [song] = await invoke("song_details", { paths: [target.song] });
  const chips = [song.codec, song.kbps && `${song.kbps} kbps`, song.rate && `${song.rate / 1000} kHz`,
    song.bits && `${song.bits} bit`, song.channels && channelName(song.channels)].filter(Boolean).map((c) => node("span", c));
  chips.push(node("span", ["FLAC", "ALAC"].includes(song.codec) ? "Lossless" : "Lossy", "badge"));
  showSections([song.title || song.name, song.artist].filter(Boolean).join(" — "), chips, [
    [t("Format"), [
      [t("Format"), extension(song.path)],
      [t("Codec"), song.codec],
      [t("Durasi"), clock(song.duration)],
      [t("Bit rate (audio)"), `${song.kbps} kbps`],
      [t("Bit rate (total)"), `${song.total_kbps} kbps`],
      [t("Sample rate"), `${song.rate / 1000} kHz (${song.rate.toLocaleString("en-US")} Hz)`],
      ...(song.bits ? [[t("Bit depth"), `${song.bits} bit`]] : []),
      [t("Kanal"), channelName(song.channels)],
      ...(song.md5 ? [["Audio MD5", song.md5]] : []),
      [t("Saat dikonversi"), conversionNote(song)],
    ]],
    [t("File"), [
      [t("Lokasi"), song.path],
      [t("Ukuran"), `${(song.size / 1e6).toFixed(1)} MB (${song.size.toLocaleString("en-US")} bytes)`],
      [t("Diubah"), new Date(song.modified * 1000).toLocaleString(lang === "en" ? "en-US" : "id-ID")],
    ]],
    [t("Gambar di dalam file"), song.pictures.map((p) => [
      t(PICTURE_KINDS[p.kind] ?? "Picture"),
      `${p.mime.replace("image/", "").toUpperCase()}  ·  ${p.width}×${p.height}${p.size ? `  ·  ${Math.round(p.size / 1024)} KB` : ""}`,
    ])],
    [t("Tag"), song.tags, true],
  ]);
}

// ---- Get Info ----

// [tag, label, tag urutan, hanya untuk satu lagu]
const NAME_FIELDS = [
  ["TITLE", "Judul", "TITLESORT", true], ["ARTIST", "Artis", "ARTISTSORT"],
  ["ALBUMARTIST", "Artis album", "ALBUMARTISTSORT"], ["ALBUM", "Album", "ALBUMSORT"],
];
const DETAIL_FIELDS = [
  ["GENRE", "Genre"], ["COMPOSER", "Komposer"], ["DATE", "Tahun"],
  ["TRACKNUMBER", "Nomor lagu", true], ["DISCNUMBER", "Nomor disc", true],
];
let infoSongs = [], artChange = null;

function showInfoTab(name) {
  document.querySelectorAll("#info section").forEach((e) => { e.hidden = e.dataset.ipage !== name; });
  document.querySelectorAll("#infoTabs button").forEach((b) => b.classList.toggle("on", b.dataset.itab === name));
}

function field(name, placeholder) {
  const values = new Set(infoSongs.map((s) => s.fields[name]));
  const input = node("input");
  input.type = "text";
  input.dataset.field = name;
  input.value = input.defaultValue = values.size === 1 ? [...values][0] : "";
  input.placeholder = values.size > 1 ? t("Beberapa nilai") : placeholder ?? "";
  return input;
}

function labelled(text, input) {
  const label = node("label");
  label.append(node("span", text), input);
  return label;
}

async function openInfo(target) {
  infoSongs = (await invoke("song_details", { paths: target.files })).filter((s) => s.editable);
  if (!infoSongs.length) return;
  const many = infoSongs.length > 1, first = infoSongs[0];
  $("infoTitle").textContent = many ? t("Info {n} lagu", { n: infoSongs.length }) : first.title || first.name;
  $("infoSub").textContent = many ? target.label
    : [first.fields.ARTIST, first.fields.ALBUM].filter(Boolean).join(" — ");

  $("nameRows").replaceChildren(node("span"), node("span", t("Nama untuk urutan"), "hint"),
    ...NAME_FIELDS.filter((f) => !(many && f[3]))
      .flatMap(([name, label, sort]) => [labelled(t(label), field(name)), field(sort, t("Sama dengan nama"))]));
  $("detailRows").replaceChildren(...DETAIL_FIELDS.filter((f) => !(many && f[2]))
    .map(([name, label]) => labelled(t(label), field(name))));

  document.querySelector('#infoTabs [data-itab="lyrics"]').hidden = many;
  $("lyrics").value = $("lyrics").defaultValue = many ? "" : first.fields.LYRICS;

  artChange = null;
  $("artShrinkSize").value = $("art").value;
  const picture = first.pictures[0];
  $("artSize").textContent = picture
    ? t("Gambar di file: {w}×{h}, {kb} KB", { w: picture.width, h: picture.height, kb: Math.round(picture.size / 1024) })
    : t("Tidak ada gambar di dalam file");
  $("artRemove").disabled = $("artShrink").disabled = !infoSongs.some((s) => s.pictures.length);
  const url = picture ? await invoke("preview", { path: first.path }) : null;
  for (const image of [$("artPreview"), $("infoThumb")]) {
    image.hidden = !url;
    if (url) image.src = url;
  }
  $("infoError").textContent = "";
  showInfoTab("info");
  $("info").showModal();
}

async function chooseArt() {
  const path = await invoke("pick_image");
  if (!path) return;
  const url = await invoke("preview", { path });
  if (!url) return ($("artSize").textContent = t("Gambar itu tidak bisa dibuka."));
  artChange = { mode: "file", path, size: null };
  $("artPreview").src = url;
  $("artPreview").hidden = false;
  $("artSize").textContent = t("Gambar baru, disimpan setelah Anda klik Simpan.");
}

function showError(e) {
  $("message").textContent = String(e).split("\n").map((line) => t(line)).join("\n");
  $("dialog").showModal();
}

// Setelah file asli berubah: baca ulang daftarnya, pencarian tetap.
async function refresh() {
  const search = $("search").value;
  await load();
  $("search").value = search;
  render();
}

async function saveInfo() {
  // hanya kolom yang benar-benar diubah
  const changes = {};
  for (const input of $("info").querySelectorAll("[data-field]")) {
    if (input.value !== input.defaultValue) changes[input.dataset.field] = input.value;
  }
  if (changes.TITLE !== undefined && !changes.TITLE.trim()) {
    return ($("infoError").textContent = t("Judul tidak boleh kosong."));
  }
  $("info").close();
  if (!Object.keys(changes).length && !artChange) return;
  try {
    await invoke("save_tags", { files: infoSongs.map((s) => s.path), changes, art: artChange });
  } catch (e) {
    showError(e);
  }
  refresh();
}

// ---- Rename ----

let renaming = null;

function openRename(target) {
  renaming = target;
  $("renameTitle").textContent = t(target.song ? "Ganti nama file" : "Ganti nama folder album");
  $("renameName").value = target.song ? stem(target.song) : baseName(target.folder);
  $("renameError").textContent = "";
  $("rename").showModal();
  $("renameName").select();
}

async function saveRename() {
  const folder = !renaming.song;
  const from = renaming.song ?? renaming.folder;
  let to;
  try {
    to = await invoke("rename_item", { path: from, name: $("renameName").value, folder });
  } catch (e) {
    $("renameError").textContent = t(String(e));
    return;
  }
  $("rename").close();
  const moved = (f) => (f === from ? to : f.startsWith(from + SEP) ? to + f.slice(from.length) : f);
  sources = sources.map(moved);
  checked = new Set([...checked].map(moved));
  expanded = new Set([...expanded].map(moved));
  renderSources();
  await save();
  refresh();
}

function contextMenu() {
  // menu bawaan browser (Back, Print, ...) hanya dibiarkan di kotak teks
  document.addEventListener("contextmenu", (e) => {
    if (!e.target.closest('input[type="text"], input[type="search"], textarea')) e.preventDefault();
    closeMenu();
  });
  document.addEventListener("mousedown", (e) => { if (!e.target.closest("#menu")) closeMenu(); });
  document.addEventListener("scroll", closeMenu, true);
  addEventListener("blur", closeMenu);
  addEventListener("keydown", (e) => { if (e.key === "Escape") closeMenu(); });
  $("copyDetails").onclick = () => navigator.clipboard.writeText(detailsText);
  document.querySelectorAll("#infoTabs button").forEach((b) => { b.onclick = () => showInfoTab(b.dataset.itab); });
  $("artChoose").onclick = chooseArt;
  $("artShrink").onclick = () => {
    artChange = { mode: "shrink", path: null, size: Number($("artShrinkSize").value) };
    $("artSize").textContent = t("Akan dikecilkan ke {px} px setelah Anda klik Simpan.", { px: artChange.size });
  };
  $("artRemove").onclick = () => {
    artChange = { mode: "remove", path: null, size: null };
    $("artPreview").hidden = true;
    $("artSize").textContent = t("Gambar akan dihapus setelah Anda klik Simpan.");
  };
  $("infoCancel").onclick = () => $("info").close();
  $("infoSave").onclick = saveInfo;
  $("renameCancel").onclick = () => $("rename").close();
  $("renameSave").onclick = saveRename;
  $("renameName").onkeydown = (e) => { if (e.key === "Enter") saveRename(); };
}

function showTab(name) {
  document.querySelectorAll("#settings section").forEach((s) => { s.hidden = s.dataset.page !== name; });
  document.querySelectorAll("#settings nav button").forEach((b) => b.classList.toggle("on", b.dataset.tab === name));
}

// Penjelasan saat penunjuk berhenti di atas sesuatu yang punya data-tip.
function tooltips() {
  const tip = $("tip");
  let timer, target;
  const hide = () => { clearTimeout(timer); target = null; tip.hidden = true; };
  document.addEventListener("mouseover", (e) => {
    const el = e.target.closest("[data-tip]");
    if (el === target) return;
    hide();
    if (!el) return;
    target = el;
    timer = setTimeout(() => {
      (el.closest("dialog") ?? document.body).append(tip); // dialog berada di lapisan paling atas
      tip.textContent = t(el.dataset.tip);
      tip.hidden = false;
      const box = el.getBoundingClientRect();
      const left = Math.min(box.left, innerWidth - tip.offsetWidth - 10);
      const below = box.bottom + 8;
      tip.style.left = `${Math.max(10, left)}px`;
      tip.style.top = `${below + tip.offsetHeight > innerHeight ? box.top - tip.offsetHeight - 8 : below}px`;
    }, 450);
  });
  document.addEventListener("mousedown", hide);
  document.addEventListener("scroll", hide, true);
}

async function init() {
  await listen("progress", ({ payload }) => {
    if (updating) {
      $("appStatus").textContent = `${t(payload.phase)} ${payload.n} / ${payload.total} MB`;
      say($("appStatus").textContent);
      $("ffStatus").textContent = payload.total
        ? `${t(payload.phase)} ${payload.n} / ${payload.total} MB`
        : `${t(payload.phase)}...`;
      return;
    }
    if (payload.phase !== phase) {
      phase = payload.phase;
      phaseBegan = performance.now() / 1000;
    }
    done = payload.n;
    total = payload.total;
    $("bar").max = total || 1;
    $("bar").value = done;
  });
  await listen("tauri://drag-enter", () => document.querySelector("main").classList.add("dropping"));
  await listen("tauri://drag-leave", () => document.querySelector("main").classList.remove("dropping"));
  await listen("tauri://drag-drop", ({ payload }) => {
    document.querySelector("main").classList.remove("dropping");
    addFolders(payload.paths);
  });

  english = await invoke("english");
  os = await invoke("platform");
  SEP = os === "windows" ? "\\" : "/";
  indonesian = await invoke("indonesian");
  const saved = await invoke("load_settings");
  const current = saved.schema >= 2; // setelan versi lama: Rapikan dinyalakan
  lang = saved.schema >= 3 && saved.lang === "id" ? "id" : "en"; // English jadi bawaan
  $("output").value = saved.output ?? "";
  $("art").value = saved.art ?? DEFAULTS.art;
  $("layout").value = saved.layout ?? DEFAULTS.layout;
  $("threads").value = saved.threads ?? DEFAULTS.threads;
  $("tidy").checked = current ? !!saved.tidy : DEFAULTS.tidy;
  $("theme").value = saved.theme ?? (saved.dark ? "dark" : "light");
  $("openAfter").checked = !!saved.openAfter;
  $("sound").checked = !!saved.sound;
  const format = saved.fmt ?? "ALAC", quality = saved.quality ?? "lossless";
  $("profile").value = ""; // harus dipilih setiap aplikasi dibuka
  capacity = String(saved.capacity ?? "0");
  $("autoUpdate").checked = saved.autoUpdate ?? true;
  setFormat(format, quality);
  applyTheme();
  // daftar lagu selalu mulai kosong
  lastDir = saved.lastDir ?? saved.sources?.at(-1) ?? saved.source ?? "";
  await fillOutput();
  applyLanguage();
  fillCapacity();
  tooltips();
  contextMenu();
  const version = await invoke("app_version");
  $("version").textContent = `${version}${version.startsWith("0.") ? " beta" : ""}`;

  $("add").onclick = async () => {
    if (busy) return;
    const folders = await invoke("pick_folders", { start: sources.at(-1) ?? lastDir });
    if (folders.length) addFolders(folders);
  };
  $("pickOutput").onclick = async () => {
    const folder = await invoke("pick_folder", { start: $("output").value });
    if (folder) {
      $("output").value = folder;
      save();
      refreshDone();
    }
  };
  $("output").onchange = async () => { await fillOutput(); save(); refreshDone(); };
  $("chooseFirst").onclick = () => $("add").click();
  $("selectNew").onclick = () => {
    if (busy) return;
    checked = new Set(albums.flatMap((a) => a.files).filter((f) => !(f in done_)));
    render();
  };
  $("capacity").onchange = () => { capacity = $("capacity").value; meter(); save(); };
  $("art").onchange = specs;
  $("appCheck").onclick = () => checkApp(false);
  // di Linux dan macOS cukup buka halaman unduhan
  $("updateNow").onclick = os === "windows" ? installApp : () => { $("update").close(); invoke("open_link", { id: "releases" }); };
  if (os !== "windows") $("updateNow").dataset.t = "Buka halaman unduhan";
  $("updateNow").textContent = t($("updateNow").dataset.t);
  $("updateLater").onclick = () => $("update").close();
  $("search").oninput = render;
  $("allBox").onclick = () => toggle(visible().flatMap((i) => albums[i].files));
  const sortOn = (key) => {
    reverse = key === sortBy ? !reverse : false;
    sortBy = key;
    render();
  };
  $("sortCheck").onclick = () => sortOn("check");
  document.querySelectorAll("th[data-key]").forEach((th) => { th.onclick = () => sortOn(th.dataset.key); });
  $("clear").onclick = () => {
    if (busy) return;
    sources = [];
    albums = [];
    checked = new Set();
    expanded = new Set();
    loaded = false;
    $("search").value = "";
    $("bar").value = 0;
    renderSources();
    render();
    say(t("Pilih atau seret folder lagu ke sini."));
    save();
  };
  document.querySelectorAll("[data-lang]").forEach((b) => {
    b.onclick = () => {
      lang = b.dataset.lang;
      applyLanguage();
      if (!busy) say(t(albums.length ? "Siap." : "Pilih atau seret folder lagu ke sini."));
      $("ffStatus").textContent = "";
      save();
    };
  });
  $("openSettings").onclick = () => {
    showTab("general");
    $("settings").showModal();
    showFfmpeg();
  };
  document.querySelectorAll("#settings nav button").forEach((b) => { b.onclick = () => showTab(b.dataset.tab); });
  $("settings").onclose = save;
  document.querySelectorAll("[data-link]").forEach((a) => { a.onclick = () => invoke("open_link", { id: a.dataset.link }); });
  $("licenses").onclick = () => invoke("open_licenses");
  // Linux/macOS: FFmpeg milik sistem, jadi tidak ada pembaruan dari dalam aplikasi
  if (os !== "windows") {
    $("ffCheck").hidden = true;
    $("ffNote").hidden = false;
    $("openAfter").parentElement.dataset.tip = "Folder hasil dibuka setelah konversi selesai.";
  }
  $("ffCheck").onclick = ffmpegCheck;
  $("ffInstall").onclick = ffmpegInstall;
  $("ffRevert").onclick = async () => {
    try {
      await invoke("revert_ffmpeg");
      $("ffStatus").textContent = t("Kembali memakai FFmpeg bawaan.");
    } catch (e) {
      $("ffStatus").textContent = t(String(e));
    }
    showFfmpeg();
  };
  $("clearCache").onclick = async () => {
    await invoke("clear_cache");
    $("settings").close();
    load();
  };
  $("profile").onchange = () => { useProfile(); fillCapacity(); meter(); save(); };
  // ganti format atau kualitas di luar bawaan profil tetap diizinkan
  document.querySelectorAll('input[name="fmt"]').forEach((r) => { r.onchange = () => setFormat(r.value); });
  $("quality").onchange = formatNote;
  $("theme").onchange = () => { applyTheme(); save(); };
  $("reset").onclick = () => {
    $("art").value = DEFAULTS.art;
    $("layout").value = DEFAULTS.layout;
    $("threads").value = DEFAULTS.threads;
    $("tidy").checked = DEFAULTS.tidy;
    $("overwrite").checked = false;
    $("profile").value = "";
    setFormat("ALAC", "lossless");
    fillCapacity();
  };
  $("go").onclick = go;
  addEventListener("keydown", (e) => {
    if (e.key === "F5") {
      e.preventDefault();
      load();
    }
  });

  if (sources.length) load();
  else say(t("Pilih atau seret folder lagu ke sini."));
  if ($("autoUpdate").checked) checkApp(true);
}

init();
