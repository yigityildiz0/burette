<#
.SYNOPSIS
  Kadran Windows paketlerini (kurulum .exe + taşınabilir .zip) üretir ve dağıtılacak ikililerde
  derleyen makinenin kullanıcı klasörü yolunun kalmadığını doğrular.

.DESCRIPTION
  Cargo, kayıt defteri (registry) crate'lerinin mutlak yollarını panic ve hata konumu
  dizgilerine gömer: `<kullanıcı klasörü>\.cargo\registry\src\...`. C kodu da `__FILE__` ile aynı
  yolu taşıyabilir. Paketler herkese açık dağıtılacağı için bu yollar Windows kullanıcı adını
  sızdırır.

  Bu betik:
    1. rustc'ye `--remap-path-prefix` verir (kullanıcı klasörü, CARGO_HOME, depo kökü) ve
       PE içindeki PDB yolunu yalnız dosya adına indirir (`/PDBALTPATH:%_PDB%`);
    2. MSVC C derleyicisine `/d1trimfile:` verir (x64 ve x86; ARM64'te ring C kodunu clang
       derlediği için verilmez, tarama yine çalışır);
    3. `cargo tauri build` çalıştırır (-Hedef/-Mimari verilirse `--target` ile);
    4. kurulum dosyasını ve taşınabilir zip'i dist\ altına sürüm numarasız adlarla koyar:
       Kadran-<mimari>-setup.exe, Kadran-<mimari>-portable.zip;
    5. kadran.exe, kadran-masaustu.exe, zip içeriği ve (7-Zip varsa) kurulum dosyasının açılmış
       içeriğinde kullanıcı klasörü yolunu arar (ASCII/UTF-8 ve UTF-16, büyük/küçük harf
       duyarsız); bulursa 1 koduyla çıkar ve zip üretmez;
    6. -Ozetler verilirse dist\SHA256SUMS.txt yazar (bkz. sha256-ozetleri-uret.ps1).

  Yollar çalışma anında hesaplanır (yerelde ve CI'da aynı); depoya kişisel yol yazılmaz. Ortam
  ayarları yalnız bu betiğin süresince geçerlidir, bitince eski değerler geri yüklenir.

.PARAMETER Mimari
  x64 | arm64 | x86. -Hedef ile birlikte verilirse ikisi eşleşmelidir.

.PARAMETER Hedef
  Rust hedef üçlüsü: x86_64-pc-windows-msvc | aarch64-pc-windows-msvc | i686-pc-windows-msvc.
  İkisi de verilmezse ana makinenin hedefi `--target` OLMADAN derlenir (eski davranış;
  çıktılar target\release altında).

.PARAMETER DagitimKlasoru
  Paketlerin toplanacağı klasör (varsayılan: <depo>\dist).

.PARAMETER Ozetler
  Paketlemeden sonra dağıtım klasöründeki Kadran-* dosyaları için SHA256SUMS.txt yazar.

.PARAMETER YalnizDogrula
  Derlemeden ve paketlemeden yalnız mevcut çıktıları tarar.

.PARAMETER OnbellekTut
  Verilmezse betik başarıyla bitince target klasöründeki büyük ara çıktılar (debug, deps, build,
  incremental) silinir; paketler kalır. CI'da ve aynı sürümü tekrar derlerken verin.

.EXAMPLE
  pwsh -File paketleme\kurulum-dosyasi-uret.ps1
  pwsh -File paketleme\kurulum-dosyasi-uret.ps1 -Mimari x86 -Ozetler
  pwsh -File paketleme\kurulum-dosyasi-uret.ps1 -Hedef aarch64-pc-windows-msvc -OnbellekTut
#>
[CmdletBinding()]
param(
    [ValidateSet('x64', 'arm64', 'x86')][string]$Mimari,
    [ValidateSet('x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc', 'i686-pc-windows-msvc')][string]$Hedef,
    [string]$DagitimKlasoru,
    [switch]$Ozetler,
    [switch]$YalnizDogrula,
    [switch]$OnbellekTut
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3
# Türkçe iletiler yönlendirilen çıktıda (CI günlüğü, boru) bozulmasın.
try { [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false } catch { }

$kok = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$profil = [Environment]::GetFolderPath('UserProfile')
$cargoEv = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $profil '.cargo' }
$cargoEv = $cargoEv.TrimEnd('\')
$targetKoku = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR.TrimEnd('\') } else { Join-Path $kok 'target' }
if (-not $DagitimKlasoru) { $DagitimKlasoru = Join-Path $kok 'dist' }

# --- Hedef ve mimari -------------------------------------------------------------------------
$mimariUclu = [ordered]@{
    'x64'   = 'x86_64-pc-windows-msvc'
    'arm64' = 'aarch64-pc-windows-msvc'
    'x86'   = 'i686-pc-windows-msvc'
}
$acikHedef = [bool]($Mimari -or $Hedef)
if ($Mimari -and $Hedef -and $mimariUclu[$Mimari] -ne $Hedef) {
    throw "-Mimari $Mimari ile -Hedef $Hedef eşleşmiyor."
}
if ($Mimari) { $Hedef = $mimariUclu[$Mimari] }
if (-not $Hedef) {
    $hostSatiri = (& rustc -vV | Select-String '^host:').ToString()
    $Hedef = $hostSatiri.Substring(5).Trim()
}
$Mimari = ($mimariUclu.GetEnumerator() | Where-Object Value -eq $Hedef | Select-Object -First 1).Key
if (-not $Mimari) { throw "Desteklenmeyen hedef: $Hedef (yalnız Windows MSVC: x64, arm64, x86)." }

# --target verilince ikililer target\<üçlü>\release, verilmezse target\release altına düşer.
$cikti = if ($acikHedef) { Join-Path $targetKoku "$Hedef\release" } else { Join-Path $targetKoku 'release' }
$cliYolu = Join-Path $cikti 'kadran.exe'
$masaustuYolu = Join-Path $cikti 'kadran-masaustu.exe'
Write-Host "Hedef: $Hedef ($Mimari)"

function Kisa-Yol([string]$yol) {
    try { return (New-Object -ComObject Scripting.FileSystemObject).GetFolder($yol).ShortPath }
    catch { return $yol }
}

# --- 1-2. Derleme ortamı ---------------------------------------------------------------------
$kayitKaynak = Join-Path $cargoEv 'registry\src'
$cflagsAdi = 'CFLAGS_' + ($Hedef -replace '-', '_')
$izlenen = @('CARGO_ENCODED_RUSTFLAGS', 'CC_SHELL_ESCAPED_FLAGS', 'KADRAN_CLI_YOLU', $cflagsAdi)
$eski = @{}
foreach ($ad in $izlenen) { $eski[$ad] = [Environment]::GetEnvironmentVariable($ad) }

# rustc birden çok eşleşmede SONUNCUYU uygular: genelden özele sıralanır.
$rustBayraklari = @()
if ($env:RUSTFLAGS) { $rustBayraklari += $env:RUSTFLAGS -split '\s+' | Where-Object { $_ } }
$rustBayraklari += "--remap-path-prefix=$profil=~"
$rustBayraklari += "--remap-path-prefix=$cargoEv=/cargo"
$rustBayraklari += "--remap-path-prefix=$kok=/kadran"
$rustBayraklari += '-Clink-arg=/PDBALTPATH:%_PDB%'

$cBayraklari = @()
if ($eski[$cflagsAdi]) { $cBayraklari += $eski[$cflagsAdi] }
# ARM64'te ring C kodunu GNU sürücülü clang derler; MSVC'ye özgü /d1trimfile ona dosya adı gibi
# görünür. x64/x86'da C bağımlılıklarını cl.exe derler.
if ($Hedef -ne 'aarch64-pc-windows-msvc') {
    # Sondaki ters bölü tırnağı kaçırmasın diye önek ters bölüsüz verilir.
    foreach ($onek in @($kayitKaynak, (Kisa-Yol $kayitKaynak)) | Select-Object -Unique) {
        $cBayraklari += "`"/d1trimfile:$onek`""
    }
}

function Ortami-Uygula {
    $env:CARGO_ENCODED_RUSTFLAGS = $rustBayraklari -join [char]0x1f
    $env:CC_SHELL_ESCAPED_FLAGS = '1'
    # NSIS kancası (paketleme\nsis\kancalar.nsh) kadran.exe'yi bu yoldan pakete alır.
    $env:KADRAN_CLI_YOLU = $cliYolu
    [Environment]::SetEnvironmentVariable($cflagsAdi, ($cBayraklari -join ' '))
}

function Ortami-Geri-Al {
    foreach ($ad in $izlenen) { [Environment]::SetEnvironmentVariable($ad, $eski[$ad]) }
}

# --- 5. Tarama -------------------------------------------------------------------------------
$aranan = @($profil, (Kisa-Yol $profil), ($profil -replace '\\', '/')) | Select-Object -Unique
$latin1 = [Text.Encoding]::GetEncoding(28591)

function Say([string]$metin, [string]$igne) {
    $n = 0; $i = 0
    while (($i = $metin.IndexOf($igne, $i, [StringComparison]::OrdinalIgnoreCase)) -ge 0) { $n++; $i += $igne.Length }
    return $n
}

function Dosyayi-Tara([string]$yol) {
    $b = [IO.File]::ReadAllBytes($yol)
    $tek = $latin1.GetString($b)
    $cift0 = [Text.Encoding]::Unicode.GetString($b)
    $cift1 = if ($b.Length -gt 1) { [Text.Encoding]::Unicode.GetString($b, 1, $b.Length - 1) } else { '' }
    $toplam = 0
    foreach ($igne in $aranan) {
        $toplam += Say $tek ($latin1.GetString([Text.Encoding]::UTF8.GetBytes($igne)))
        $toplam += Say $cift0 $igne
        $toplam += Say $cift1 $igne
    }
    return $toplam
}

function Yedi-Zip {
    $adaylar = @("$env:ProgramFiles\7-Zip\7z.exe", "${env:ProgramFiles(x86)}\7-Zip\7z.exe")
    $komut = Get-Command 7z -ErrorAction SilentlyContinue
    if ($komut) { $adaylar = @($komut.Source) + $adaylar }
    return $adaylar | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
}

function Kurulum-Dosyasi {
    # Tauri adı: <ürün>_<sürüm>_<x64|arm64|x86>-setup.exe
    return Get-ChildItem (Join-Path $cikti 'bundle\nsis') -Filter "*_$Mimari-setup.exe" -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
}

function Ciktilari-Tara([string[]]$ekKlasorler) {
    $sorun = 0
    $hedefler = @($cliYolu, $masaustuYolu)
    foreach ($k in $ekKlasorler) {
        if ($k -and (Test-Path $k)) { $hedefler += Get-ChildItem $k -Recurse -File | ForEach-Object FullName }
    }
    $kurulum = Kurulum-Dosyasi
    $gecici = $null
    $yediZip = Yedi-Zip
    if ($kurulum -and $yediZip) {
        $gecici = Join-Path ([IO.Path]::GetTempPath()) ("kadran-kurulum-tarama-" + [Guid]::NewGuid().ToString('N'))
        & $yediZip x $kurulum.FullName "-o$gecici" -y | Out-Null
        $hedefler += Get-ChildItem $gecici -Recurse -File | ForEach-Object FullName
    } elseif ($kurulum) {
        Write-Warning "7-Zip bulunamadı; kurulum dosyasının içi taranmadı (yalnız ikililer)."
    }
    try {
        foreach ($dosya in $hedefler) {
            if (-not (Test-Path $dosya)) { Write-Warning "Bulunamadı: $dosya"; $sorun++; continue }
            $n = Dosyayi-Tara $dosya
            $gorunen = if ($gecici -and $dosya.StartsWith($gecici)) { 'kurulum:' + $dosya.Substring($gecici.Length) }
                       elseif ($dosya.StartsWith($kok)) { $dosya.Substring($kok.Length + 1) }
                       else { 'zip:' + (Split-Path $dosya -Leaf) }
            if ($n -gt 0) { Write-Host "  SIZINTI  $gorunen : kullanıcı klasörü yolu $n kez" -ForegroundColor Red; $sorun++ }
            else { Write-Host "  temiz    $gorunen" }
        }
    } finally {
        if ($gecici -and (Test-Path $gecici)) { Remove-Item $gecici -Recurse -Force }
    }
    return $sorun
}

# --- 4. Paketleri topla ----------------------------------------------------------------------
function Paketle([datetime]$baslangic) {
    $kurulum = Kurulum-Dosyasi
    if (-not $kurulum) { throw "Kurulum dosyası bulunamadı: $cikti\bundle\nsis\*_$Mimari-setup.exe" }
    if ($kurulum.LastWriteTime -lt $baslangic) { throw "Kurulum dosyası bu derlemeden eski: $($kurulum.Name)" }

    # Taşınabilir zip: düz yapı. Masaüstü ikilisi kadran-masaustu.exe adını korur: NTFS büyük/küçük
    # harf duyarsızdır, `Kadran.exe` ile `kadran.exe` aynı klasörde bulunamaz.
    $sahne = Join-Path ([IO.Path]::GetTempPath()) ("kadran-tasinabilir-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force $sahne | Out-Null
    try {
        Copy-Item $masaustuYolu (Join-Path $sahne 'kadran-masaustu.exe')
        Copy-Item $cliYolu (Join-Path $sahne 'kadran.exe')
        Copy-Item (Join-Path $kok 'LICENSE-MIT') (Join-Path $sahne 'LICENSE-MIT.txt')
        Copy-Item (Join-Path $kok 'LICENSE-APACHE') (Join-Path $sahne 'LICENSE-APACHE.txt')
        Copy-Item (Join-Path $kok 'THIRD-PARTY-NOTICES.txt') (Join-Path $sahne 'THIRD-PARTY-NOTICES.txt')
        # Not Defteri dahil her yerde doğru açılsın: UTF-8 BOM + CRLF.
        $kullanim = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'tasinabilir\KULLANIM.txt')) -replace "`r?`n", "`r`n"
        [IO.File]::WriteAllText((Join-Path $sahne 'KULLANIM.txt'), $kullanim, (New-Object Text.UTF8Encoding $true))

        $taramaSorunu = Ciktilari-Tara @($sahne)
        if ($taramaSorunu -gt 0) { return $taramaSorunu }

        New-Item -ItemType Directory -Force $DagitimKlasoru | Out-Null
        $setupHedef = Join-Path $DagitimKlasoru "Kadran-$Mimari-setup.exe"
        Copy-Item $kurulum.FullName $setupHedef -Force
        $zipHedef = Join-Path $DagitimKlasoru "Kadran-$Mimari-portable.zip"
        if (Test-Path $zipHedef) { Remove-Item $zipHedef -Force }
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::CreateFromDirectory($sahne, $zipHedef, [IO.Compression.CompressionLevel]::Optimal, $false)
    } finally {
        Remove-Item $sahne -Recurse -Force -ErrorAction SilentlyContinue
    }
    foreach ($d in @($setupHedef, $zipHedef)) {
        $f = Get-Item $d
        Write-Host ("  {0,-28} {1,8:N1} MB  sha256 {2}" -f $f.Name, ($f.Length / 1MB), (Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant())
    }
    return 0
}

# --- Akış ------------------------------------------------------------------------------------
$baslangic = Get-Date
if (-not $YalnizDogrula) {
    Ortami-Uygula
    $yapilandirma = $null
    try {
        $tauriArgs = @('tauri', 'build')
        if ($acikHedef) {
            # beforeBuildCommand kadran.exe'yi de aynı hedefe derlesin (tauri.conf.json'daki komut
            # hedefsizdir; dosyaya dokunmadan yalnız bu derleme için birleştirilir).
            $yapilandirma = Join-Path ([IO.Path]::GetTempPath()) ("kadran-tauri-" + [Guid]::NewGuid().ToString('N') + '.json')
            $ek = @{ build = @{ beforeBuildCommand = "cargo build --release --locked -p kadran --target $Hedef" } }
            [IO.File]::WriteAllText($yapilandirma, ($ek | ConvertTo-Json -Depth 4), (New-Object Text.UTF8Encoding $false))
            $tauriArgs += @('--target', $Hedef, '--config', $yapilandirma)
        }
        Push-Location (Join-Path $kok 'crates\kadran-masaustu')
        try {
            & cargo @tauriArgs
            if ($LASTEXITCODE -ne 0) { throw "cargo tauri build $LASTEXITCODE koduyla bitti." }
        } finally { Pop-Location }
    } finally {
        Ortami-Geri-Al
        if ($yapilandirma -and (Test-Path $yapilandirma)) { Remove-Item $yapilandirma -Force }
    }
}

Write-Host 'Dağıtılacak dosyalarda kullanıcı klasörü yolu taranıyor...'
$sorunSayisi = if ($YalnizDogrula) { Ciktilari-Tara @() } else { Paketle $baslangic }
if ($sorunSayisi -gt 0) {
    Write-Host "$sorunSayisi dosyada kullanıcı klasörü yolu ya da eksik dosya var; paketleri yayımlamayın." -ForegroundColor Red
    exit 1
}
Write-Host 'Temiz: dağıtılacak dosyalarda kullanıcı klasörü yolu yok.' -ForegroundColor Green

if ($Ozetler -and -not $YalnizDogrula) {
    & (Join-Path $PSScriptRoot 'sha256-ozetleri-uret.ps1') -Klasor $DagitimKlasoru
}

if (-not $OnbellekTut -and -not $YalnizDogrula) {
    # --target ile derlemede derleme betikleri ve yordamsal makrolar target\release altına,
    # hedef ikilileri target\<üçlü>\release altına düşer; ikisinin ara çıktıları da silinir.
    $profiller = @((Join-Path $targetKoku 'release'))
    if ($acikHedef) { $profiller += $cikti }
    $silinecek = @((Join-Path $targetKoku 'debug'), (Join-Path $targetKoku 'tmp'))
    foreach ($p in $profiller) {
        $silinecek += @('deps', 'build', 'incremental', '.fingerprint', 'examples', 'wix', 'resources') | ForEach-Object { Join-Path $p $_ }
    }
    foreach ($yol in $silinecek) {
        if (Test-Path $yol) { Remove-Item $yol -Recurse -Force -ErrorAction SilentlyContinue }
    }
    Write-Host 'Büyük ara derleme çıktıları silindi (paketler kaldı).' -ForegroundColor Green
}
