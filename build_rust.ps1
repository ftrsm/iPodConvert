# Membuat release\iPodConvert-Setup-0.10.0.exe
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
cargo build --release --manifest-path "$root\rust\Cargo.toml"
if ($LASTEXITCODE -ne 0) { throw "cargo build gagal" }
python "$root\make_licenses.py"
if ($LASTEXITCODE -ne 0) { throw "Pengumpulan lisensi gagal" }
$iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
if (-not (Test-Path $iscc)) { $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
& $iscc /Qp "$root\installer\rust.iss"
if ($LASTEXITCODE -ne 0) { throw "Inno Setup gagal" }
