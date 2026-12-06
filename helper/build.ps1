# Membangun helper ber-driver dan menaruhnya di src-tauri/helper (dipaket Tauri
# sebagai resource). Butuh .NET SDK 6+ (https://dotnet.microsoft.com/download).
$ErrorActionPreference = 'Stop'

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$project = Join-Path $here 'ArxseusHelper\ArxseusHelper.csproj'
$out = Join-Path $here '..\src-tauri\helper'

if (-not (Get-Command dotnet -ErrorAction SilentlyContinue)) {
    throw 'dotnet SDK tidak ditemukan. Pasang .NET SDK lalu ulangi.'
}

dotnet publish $project -c Release -o $out -p:DebugType=None -p:DebugSymbols=false
if ($LASTEXITCODE -ne 0) { throw "dotnet publish gagal (kode $LASTEXITCODE)" }

# Sisa build lama (mis. PDB) tidak boleh ikut dipaketkan.
Get-ChildItem $out -Filter *.pdb -File | Remove-Item -Force

if (-not (Test-Path (Join-Path $out 'ArxseusHelper.exe'))) {
    throw 'ArxseusHelper.exe tidak ada di folder keluaran.'
}
Write-Host "Helper siap di $out"
