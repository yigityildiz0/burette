; Kadran NSIS kurulum kancaları (Tauri 2 `bundle > windows > nsis > installerHooks`).
;
; Bu dosya Tauri şablonunun başında, ${PRODUCTNAME} gibi tanımlardan ÖNCE !include edilir:
; - İşlev gövdeleri burada derlenir, o yüzden onlarda sabit adlar kullanılır.
; - Makrolar eklendikleri yerde (Install/Uninstall bölümleri) açılır; orada şablon tanımları ve
;   değişkenleri ($UpdateMode, $DeleteAppDataCheckboxState, ${MAINBINARYNAME}) kullanılabilir.
;
; Akış
;   kurulum  : (eski servis varsa durdur; başka süreç kilitliyorsa eski kopyayı kenara al)
;              -> kadran.exe ve lisans belgelerini kopyala -> Tauri dosyaları, kısayol,
;              kaldırma kaydı -> `kadran gecis` (eski Cetvel kurulumu: servis durur, veri
;              %LOCALAPPDATA%\Kadran'a taşınır ve eski yol junction olur, eski görev/Run/kısayol
;              ve eski ikililerle kaldırma kaydı silinir; veri silinmez, eski kaldırıcı
;              çalıştırılmaz) -> `kadran kur --uygulama <masaüstü> --baslat`
;              (servis kaydı: Görev Zamanlayıcı kökünde kullanıcının SID'ine bağlı `KadranServis`; reddedilirse yedek
;              HKCU\...\Run\KadranServis = `kadran.exe servis --gizli`; ikisi de yönetici istemez)
;   kaldırma : Tauri dosyaları silinir (açık uygulama kapatılır) -> `kadran kaldir [--veri-sil]`
;              (görev, eski `Cetvel\CetvelServis` görevi ve Run yedeği birlikte silinir)
;              -> kadran.exe ve kurulum klasörü silinir
;   sessiz   : kurulum `/S`, kaldırma `/S` (verileri silmek için ayrıca `/VERISIL`)

!include LogicLib.nsh
!include FileFunc.nsh

; kadran.exe (servis + CLI) `beforeBuildCommand` ile derlenir ve buradan pakete alınır.
; Varsayılan yol bu dosyanın konumuna göredir (depo kökü/target/release). Çapraz mimari derlemede
; (`cargo tauri build --target <üçlü>`) ikili target/<üçlü>/release altına düşer; paketleme betiği
; doğru yolu derleme anı ortam değişkeni KADRAN_CLI_YOLU ile verir (tanımsızsa NSIS `$%AD%`
; metnini olduğu gibi bırakır; `!searchparse` bunu yakalar). Tauri `externalBin`/`resources`
; kullanılmadı: ikisi de dosyayı her `cargo build`'de `target/<profil>/kadran.exe` üzerine
; kopyalayıp geliştirme derlemesindeki gerçek kadran.exe'yi ezer.
!define KADRAN_CLI_ORTAM "$%KADRAN_CLI_YOLU%"
!searchparse /noerrors "${KADRAN_CLI_ORTAM}" "$%" KADRAN_CLI_ORTAM_TANIMSIZ
!ifdef KADRAN_CLI_ORTAM_TANIMSIZ
  !define KADRAN_CLI_KAYNAK "${__FILEDIR__}\..\..\target\release\kadran.exe"
!else
  !define KADRAN_CLI_KAYNAK "${KADRAN_CLI_ORTAM}"
!endif
; Lisans belgeleri kurulum klasörüne de konur (Hakkında ekranı ikiliye gömülü kopyayı gösterir).
!define KADRAN_DEPO_KOKU "${__FILEDIR__}\..\.."

; Tauri'nin kullanıcı başına varsayılan dizini %LOCALAPPDATA%\Kadran, Kadran'in veri klasörüyle
; aynıdır. Programlar Windows'un kullanıcı başına uygulama yerine alınır:
; %LOCALAPPDATA%\Programs\Kadran. Dizin sayfası açılmadan önce (GUI) burada, sessiz kurulumda
; NSIS_HOOK_PREINSTALL içinde düzeltilir. Kullanıcının seçtiği başka bir dizine dokunulmaz.
!define MUI_CUSTOMFUNCTION_GUIINIT KadranKurulumDiziniDuzelt

Function KadranKurulumDiziniDuzelt
  ${If} $INSTDIR == "$LOCALAPPDATA\Kadran"
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Kadran"
  ${EndIf}
FunctionEnd

; DOSYA yazmaya kapalıysa (çalışan exe) ONEK-<sayaç>.exe adına taşır; açıksa dokunmaz.
; Kullandığı $1 ve $2 korunur.
!macro KadranKilitliyseKenaraAl DOSYA ONEK
  Push $1
  Push $2
  ClearErrors
  FileOpen $1 "${DOSYA}" a
  ${If} ${Errors}
    System::Call 'kernel32::GetTickCount() i .r2'
    ClearErrors
    Rename "${DOSYA}" "${ONEK}-$2.exe"
    ${If} ${Errors}
      DetailPrint "kadran.exe: kilitli, kenara alınamadı / locked, could not be moved aside"
    ${Else}
      DetailPrint "kadran.exe: kullanımda, eski kopya kenara alındı / in use, old copy moved aside"
      Delete "${ONEK}-$2.exe"
    ${EndIf}
  ${Else}
    FileClose $1
  ${EndIf}
  ClearErrors
  Pop $2
  Pop $1
!macroend

!macro NSIS_HOOK_PREINSTALL
  ${If} $INSTDIR == "$LOCALAPPDATA\Kadran"
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Kadran"
    SetOutPath "$INSTDIR"
  ${EndIf}

  ; Önceki bir yükseltmede kilitli olduğu için kenara alınmış eski kopyalar (artık serbestse).
  Delete "$INSTDIR\kadran-eski-*.exe"

  ; Yükseltme/yeniden kurma: çalışan servis kadran.exe'yi kilitler, önce durdurulur.
  ${If} ${FileExists} "$INSTDIR\kadran.exe"
    ${If} $LANGUAGE = 1055
      DetailPrint "Çalışan Kadran servisi durduruluyor..."
    ${Else}
      DetailPrint "Stopping the running Kadran service..."
    ${EndIf}
    nsExec::ExecToLog '"$INSTDIR\kadran.exe" durdur'
    Pop $0

    ; Servis dışındaki süreçler de kadran.exe'yi açık tutabilir: Claude Code statusLine köprüsü
    ; (`kadran kopru statusline`) ya da bir MCP istemcisinin başlattığı `kadran mcp`. Çalışan bir
    ; exe'nin üzerine yazılamaz ama aynı klasörde yeniden adlandırılabilir; o süreçler eski
    ; kopyayla biter, yeni kopya her durumda yazılır. Kilit yoksa dosyaya dokunulmaz (File üzerine
    ; yazar), böylece kopyalama başarısız olursa eski kadran.exe yerinde kalır.
    !insertmacro KadranKilitliyseKenaraAl "$INSTDIR\kadran.exe" "$INSTDIR\kadran-eski"
  ${EndIf}

  File "/oname=kadran.exe" "${KADRAN_CLI_KAYNAK}"
  File "/oname=LICENSE-MIT.txt" "${KADRAN_DEPO_KOKU}\LICENSE-MIT"
  File "/oname=LICENSE-APACHE.txt" "${KADRAN_DEPO_KOKU}\LICENSE-APACHE"
  File "/oname=THIRD-PARTY-NOTICES.txt" "${KADRAN_DEPO_KOKU}\THIRD-PARTY-NOTICES.txt"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Eski Cetvel kurulumunun izleri (idempotent; Cetvel hiç kurulmamışsa hiçbir şey yapmaz).
  ${If} $LANGUAGE = 1055
    DetailPrint "Eski Cetvel kurulumu varsa Kadran'a geçiriliyor (veriler korunur)..."
  ${Else}
    DetailPrint "Migrating a previous Cetvel installation, if any (data is kept)..."
  ${EndIf}
  nsExec::ExecToLog '"$INSTDIR\kadran.exe" gecis'
  Pop $0

  ${If} $LANGUAGE = 1055
    DetailPrint "Kadran servisi kaydediliyor (Görev Zamanlayıcı ya da oturum açılışı kaydı, Başlat menüsü kısayolu)..."
  ${Else}
    DetailPrint "Registering the Kadran service (Task Scheduler or sign-in entry, Start menu shortcut)..."
  ${EndIf}
  nsExec::ExecToLog '"$INSTDIR\kadran.exe" kur --uygulama "$INSTDIR\${MAINBINARYNAME}.exe" --baslat'
  Pop $0
  ${If} $0 != 0
    ${If} $LANGUAGE = 1055
      DetailPrint "Uyarı: 'kadran kur' $0 koduyla bitti."
      ${IfNot} ${Silent}
        MessageBox MB_ICONEXCLAMATION|MB_OK "Kadran kuruldu ama arka plan servisi kaydedilemedi (kod $0).$\n$\nUygulamayı açıp 'Servisi başlat' düğmesini kullanabilir ya da bir terminalde şunu çalıştırabilirsiniz:$\n$\n$\"$INSTDIR\kadran.exe$\" kur --baslat"
      ${EndIf}
    ${Else}
      DetailPrint "Warning: 'kadran kur' exited with code $0."
      ${IfNot} ${Silent}
        MessageBox MB_ICONEXCLAMATION|MB_OK "Kadran is installed but the background service could not be registered (code $0).$\n$\nOpen the app and use 'Start service', or run this in a terminal:$\n$\n$\"$INSTDIR\kadran.exe$\" kur --baslat"
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Sessiz kaldırmada onay kutusu yok: `/VERISIL` (ya da `/DELETEDATA`) kutunun işaretlenmesiyle
  ; aynıdır. Tauri'nin kutusu (varsayılan: işaretsiz) böylece Kadran verisini de kapsar.
  ClearErrors
  ${GetOptions} $CMDLINE "/VERISIL" $R0
  ${IfNot} ${Errors}
    StrCpy $DeleteAppDataCheckboxState 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $CMDLINE "/DELETEDATA" $R0
  ${IfNot} ${Errors}
    StrCpy $DeleteAppDataCheckboxState 1
  ${EndIf}
  ClearErrors
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Masaüstü uygulaması bu noktada kapatılmış ve dosyaları silinmiştir; kadran.exe kalır.
  ${If} ${FileExists} "$INSTDIR\kadran.exe"
    ${If} $UpdateMode = 1
      ; Güncelleme: yalnız servis durdurulur; servis kaydı (görev ya da Run), kısayol, ayar ve
      ; veri korunur.
      nsExec::ExecToLog '"$INSTDIR\kadran.exe" durdur'
      Pop $0
    ${ElseIf} $DeleteAppDataCheckboxState = 1
      ${If} $LANGUAGE = 1055
        DetailPrint "Kadran kaldırılıyor (veriler, ayarlar ve kayıtlı anahtarlar dahil)..."
      ${Else}
        DetailPrint "Removing Kadran (including data, settings and saved keys)..."
      ${EndIf}
      nsExec::ExecToLog '"$INSTDIR\kadran.exe" kaldir --veri-sil'
      Pop $0
    ${Else}
      ${If} $LANGUAGE = 1055
        DetailPrint "Kadran kaldırılıyor (veriler ve ayarlar korunuyor)..."
      ${Else}
        DetailPrint "Removing Kadran (keeping data and settings)..."
      ${EndIf}
      nsExec::ExecToLog '"$INSTDIR\kadran.exe" kaldir'
      Pop $0
    ${EndIf}
    ${If} $0 != 0
      DetailPrint "kadran: $0"
    ${EndIf}
    Delete "$INSTDIR\kadran.exe"
    ; Hâlâ duruyorsa başka bir süreç (statusLine köprüsü, `kadran mcp`) onu çalıştırıyordur.
    ; Kullanıcı başına kaldırıcı "yeniden başlatınca sil" kaydı yazamaz (yönetici ister); kopya
    ; geçici klasöre taşınır ki kurulum klasörü silinebilsin. Taşınamazsa (başka birim) eski yol.
    ${If} ${FileExists} "$INSTDIR\kadran.exe"
      !insertmacro KadranKilitliyseKenaraAl "$INSTDIR\kadran.exe" "$TEMP\kadran-kaldirilan"
      ${If} ${FileExists} "$INSTDIR\kadran.exe"
        Delete /REBOOTOK "$INSTDIR\kadran.exe"
      ${EndIf}
    ${EndIf}
  ${EndIf}
  Delete "$INSTDIR\kadran-eski-*.exe"
  ${If} $UpdateMode <> 1
    Delete "$INSTDIR\LICENSE-MIT.txt"
    Delete "$INSTDIR\LICENSE-APACHE.txt"
    Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
  ${EndIf}
  RMDir "$INSTDIR"
!macroend
