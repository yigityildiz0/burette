# winget taslağı

Durum: **planlanıyor, yayında değil.** Bu klasördeki dosyalar yalnız taslaktır; `microsoft/winget-pkgs` deposuna gönderim ayrıca ve proje sahibinin onayıyla yapılır.

## Dosyalar

- `sablon/`: winget manifest şablonları (şema 1.10.0; version, installer, locale en-US varsayılan, locale tr-TR). `{{SURUM}}`, `{{URL_<MİMARİ>}}`, `{{SHA256_<MİMARİ>}}` yer tutucuları içerir.
- `manifests/y/yigityildiz0/Kadran/<sürüm>/`: şablonlardan üretilmiş, gönderime hazır manifestler (aşağıdaki komutla oluşur).

## Bir sürüm için manifest üretme

Sürüm GitHub'da yayımlandıktan sonra (özetler CI'da derlenen kurulum dosyalarından gelir):

```
python paketleme/scoop_guncelle.py 0.3.0 --winget
```

Komut `SHA256SUMS.txt`'yi sürümden indirir, Scoop manifestini ve winget manifestlerini doldurur.

## Gönderimden önce

1. `winget validate --manifest paketleme/winget/manifests/y/yigityildiz0/Kadran/<sürüm>` hatasız bitmeli.
2. Temiz bir Windows'ta `winget install --manifest <klasör>` ile kur, `/S` sessiz kurulumu ve kaldırmayı dene.
3. Gönderim: `wingetcreate submit <klasör>` ya da winget-pkgs'e çekme isteği. Bu adım otomatik değildir.

Notlar: kurulum NSIS, kullanıcı başına (yönetici istemez), sessiz anahtar `/S`. WebView2 yoksa kurulum dosyası Microsoft önyükleyicisini kendisi indirir.
