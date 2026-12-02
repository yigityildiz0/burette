<#
.SYNOPSIS
  ARM64 Windows'ta ring'in C kodu için clang'ı PATH'e koyar (yalnız CI, windows-11-arm).

.DESCRIPTION
  ring 0.17, aarch64-pc-windows-msvc hedefinde C kodunu clang ile derler. Sıra: PATH'te clang
  varsa dokunmaz; yoksa LLVM'in olağan kurulum yeri ve Visual Studio'nun Llvm\ARM64 klasörü
  aranır; bulunamazsa Chocolatey ile LLVM kurulur. Bulunan klasör GITHUB_PATH'e eklenir.
#>
$ErrorActionPreference = 'Stop'

function Yaz-Path([string]$klasor) {
    if ($env:GITHUB_PATH) { Add-Content -Path $env:GITHUB_PATH -Value $klasor }
    $env:PATH = "$klasor;$env:PATH"
    Write-Host "clang: $klasor"
}

$var = Get-Command clang -ErrorAction SilentlyContinue
if ($var) { Write-Host "clang PATH'te: $($var.Source)"; & clang --version; exit 0 }

$adaylar = @("$env:ProgramFiles\LLVM\bin")
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path $vswhere) {
    foreach ($vs in & $vswhere -all -products * -property installationPath) {
        $adaylar += Join-Path $vs 'VC\Tools\Llvm\ARM64\bin'
        $adaylar += Join-Path $vs 'VC\Tools\Llvm\x64\bin'
    }
}
foreach ($k in $adaylar) {
    if (Test-Path (Join-Path $k 'clang.exe')) { Yaz-Path $k; & (Join-Path $k 'clang.exe') --version; exit 0 }
}

if (Get-Command choco -ErrorAction SilentlyContinue) {
    choco install llvm -y --no-progress
    if (Test-Path "$env:ProgramFiles\LLVM\bin\clang.exe") { Yaz-Path "$env:ProgramFiles\LLVM\bin"; exit 0 }
}
throw 'clang bulunamadı ve kurulamadı; ring ARM64 derlemesi için LLVM gerekli.'
