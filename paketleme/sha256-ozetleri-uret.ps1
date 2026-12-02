<#
.SYNOPSIS
  Bir klasördeki Kadran sürüm varlıkları için SHA256SUMS.txt yazar.

.DESCRIPTION
  Satır biçimi sha256sum ile uyumludur: "<küçük harf sha256>  <dosya adı>", LF satır sonu,
  dosya adına göre sıralı. Yalnız Kadran-*-setup.exe ve Kadran-*-portable.zip dosyaları alınır.

  Doğrulama (Linux/macOS/Git Bash):  sha256sum -c SHA256SUMS.txt --ignore-missing
  Doğrulama (PowerShell):            Get-FileHash .\Kadran-x64-setup.exe -Algorithm SHA256

.PARAMETER Klasor
  Varlıkların bulunduğu klasör; SHA256SUMS.txt da buraya yazılır.
#>
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Klasor)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3

$dosyalar = @(Get-ChildItem $Klasor -File | Where-Object { $_.Name -match '^Kadran-(x64|arm64|x86)-(setup\.exe|portable\.zip)$' } |
    Sort-Object { $_.Name } -Culture 'en-US')
if ($dosyalar.Count -eq 0) { throw "Özetlenecek Kadran varlığı yok: $Klasor" }

$satirlar = foreach ($f in $dosyalar) {
    '{0}  {1}' -f (Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant(), $f.Name
}
$hedef = Join-Path $Klasor 'SHA256SUMS.txt'
[IO.File]::WriteAllText($hedef, (($satirlar -join "`n") + "`n"), (New-Object Text.UTF8Encoding $false))
Write-Host "SHA256SUMS.txt yazıldı ($($dosyalar.Count) dosya):"
$satirlar | ForEach-Object { Write-Host "  $_" }
