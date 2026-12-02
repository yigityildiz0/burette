//! Bağla akışı (`plan.md §8`): salt-okunur platform taraması, "Test et" sonucu özeti ve
//! Claude `statusLine` zincirleme planı.
//!
//! Tarama hiçbir şey kurmaz, hiçbir ayarı değiştirmez ve gizli değer okumaz: yalnız dosya/ikili
//! varlığı ve anahtarın tanımlı olup olmadığı kontrol edilir (`auth.json` içeriği okunmaz).

pub use kadran_ortak::{
    STATUSLINE_ISARETI, StatuslinePlani, TaramaSonucu, TestSonucu, agy_izni_coz, agy_izni_metne,
    claude_settings_yolu, deepseek_env_adi, git_bash_yolu, git_bash_yolu_ortamla, hex_coz,
    hex_kodla, kabukta_tirnaksiz_guvenli, kisa_yol_al, kullanici_ev_dizini,
    settings_yedekle_ve_yaz, statusline_cagri_metni_hazirla, statusline_exe_metni,
    statusline_komutu, statusline_onceki_komutu_coz, statusline_plani, statusline_yedek_adi,
};
use std::ffi::OsString;
use std::path::PathBuf;

use kadran_baglayici::{YerelArac, agy_ikili_coz, codex_ikili_coz, yerel_arac_var_mi};
use kadran_depo::{Ayarlar, ortam_hkcu_veya_kimlik_var_mi};
use kadran_model::{Durum, HavuzAnlik, UtcZaman};
use serde_json::{Value, json};

/// Bağla "Test et" platform adını normalize eder (`codex`, `agy`, `deepseek`, `claude`,
/// `opencode`, `dsh`).
pub fn platform_normalize(platform: &str) -> Option<&'static str> {
    match platform.trim().to_ascii_lowercase().as_str() {
        "claude" | "claude_max" => Some("claude"),
        "codex" | "codex_plus" => Some("codex"),
        "agy" | "antigravity" => Some("agy"),
        "deepseek" => Some("deepseek"),
        "opencode" => Some("opencode"),
        "dsh" | "deepseek_harness" | "harness" => Some("dsh"),
        // Dinamik havuz kimlikleri platformlarına iner (`agy_gemini_5_xenon`, `claude_pro`).
        diger if diger.starts_with("agy_") => Some("agy"),
        diger if diger.starts_with("claude_") => Some("claude"),
        _ => None,
    }
}

fn path_icinde_ikili_var_mi(adlar: &[&str]) -> bool {
    let Some(path_val) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_val).any(|d| adlar.iter().any(|ad| d.join(ad).is_file()))
}

fn claude_durumu_tara() -> (bool, bool, bool, Option<String>) {
    let Some(ev) = kullanici_ev_dizini() else {
        return (false, false, false, None);
    };
    let claude_dir = ev.join(".claude");
    let claude_kurulu = claude_dir.is_dir();

    let statusline = std::fs::read_to_string(claude_dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("statusLine").cloned());
    let statusline_tanimli = statusline.is_some();
    let statusline_kadran = statusline
        .as_ref()
        .and_then(|s| s.get("command"))
        .and_then(Value::as_str)
        .is_some_and(|k| k.contains(STATUSLINE_ISARETI));

    let plugins_dir = claude_dir.join("plugins");
    let mut surum_ipucu = None;
    if let Ok(icerik) = std::fs::read_to_string(plugins_dir.join("installed_plugins.json"))
        && icerik.contains("kota-bandi")
    {
        surum_ipucu = Some("kota-bandi".to_string());
    }
    if surum_ipucu.is_none()
        && let Ok(girdiler) = std::fs::read_dir(plugins_dir.join("cache").join("kota-bandi"))
    {
        surum_ipucu = girdiler
            .flatten()
            .take(8)
            .filter_map(|g| g.file_name().to_str().map(str::to_string))
            .find(|ad| !ad.is_empty());
    }

    (
        claude_kurulu,
        statusline_tanimli,
        statusline_kadran,
        surum_ipucu,
    )
}

/// Codex varlık durumunu iki dosya varlığından (`auth.json` içeriği okunmaz) ve servisteki son
/// okumanın hata türünden türetir: `auth.json` dursa da app-server "oturum kapalı" dediyse
/// (`giris_gerek`, ör. süresi dolmuş giriş) Bağla "Giriş gerek" gösterir.
pub fn codex_durumu(ikili_var: bool, auth_var: bool, son_hata: Option<&str>) -> &'static str {
    match (ikili_var, auth_var) {
        (false, _) => "yok",
        (true, false) => "giris_gerek",
        (true, true) if son_hata == Some("giris_gerek") => "giris_gerek",
        (true, true) => "bulundu",
    }
}

/// Salt-okunur platform taraması (`bagla.tara`).
pub fn tara(
    ayarlar: &Ayarlar,
    claude_havuz: Option<&HavuzAnlik>,
    codex_havuz: Option<&HavuzAnlik>,
    simdi: UtcZaman,
) -> TaramaSonucu {
    let (claude_kurulu, claude_statusline_tanimli, claude_statusline_kadran, kota_bandi_ipucu) =
        claude_durumu_tara();
    let codex_ikili_var = codex_ikili_coz().is_some();
    let codex_auth_var =
        kullanici_ev_dizini().is_some_and(|ev| ev.join(".codex").join("auth.json").is_file());
    let agy_ikili_var = agy_ikili_coz().is_some();
    let ds_env = deepseek_env_adi(ayarlar);

    TaramaSonucu {
        zaman: simdi,
        claude_kurulu,
        claude_statusline_tanimli,
        claude_statusline_kadran,
        kota_bandi_ipucu,
        claude_kopru_yas_sn: claude_havuz
            .and_then(|h| h.kaynak.as_ref())
            .map(|k| simdi.fark_sn(k.okuma).max(0) as u64),
        codex_ikili_var,
        codex_auth_var,
        codex_durum: codex_durumu(
            codex_ikili_var,
            codex_auth_var,
            codex_havuz
                .and_then(|h| h.hata.as_ref())
                .map(|h| h.tur.as_str()),
        )
        .to_string(),
        agy_ikili_var,
        agy_okuma: agy_izni_metne(ayarlar.agy.okuma).to_string(),
        deepseek_anahtar_var: ortam_hkcu_veya_kimlik_var_mi(&ds_env),
        opencode_var: yerel_arac_var_mi(YerelArac::OpenCode, ayarlar.opencode.dizin.as_deref())
            || path_icinde_ikili_var_mi(&["opencode.exe", "opencode.cmd"]),
        opencode_etkin: ayarlar.opencode.etkin,
        dsh_var: yerel_arac_var_mi(YerelArac::Dsh, ayarlar.dsh.dizin.as_deref())
            || path_icinde_ikili_var_mi(&["dsh.exe", "dsh.cmd"]),
        dsh_etkin: ayarlar.dsh.etkin,
    }
}

/// Havuzdan maskeli test özeti üretir: `(başarılı, tr, en)`. Gizli değer veya üçüncü taraf metni içermez.
pub fn havuz_test_ozeti(havuz: &HavuzAnlik) -> (bool, String, String) {
    if havuz.durum == Durum::Ok {
        if let Some(bakiye) = &havuz.bakiye {
            let bakiye_metin = format!("{:.2} {}", bakiye.toplam, bakiye.para_birimi);
            return (
                true,
                format!("bakiye {bakiye_metin}"),
                format!("balance {bakiye_metin}"),
            );
        }
        let mut parca_tr = Vec::new();
        let mut parca_en = Vec::new();
        for (ad, olcum) in &havuz.pencereler {
            let yuzde = (olcum.kullanilan.clamp(0.0, 1.0) * 100.0).round() as u32;
            parca_tr.push(format!("{ad} %{yuzde} kullanıldı"));
            parca_en.push(format!("{ad} {yuzde}% used"));
        }
        if !parca_tr.is_empty() {
            return (true, parca_tr.join(" · "), parca_en.join(" · "));
        }
        return (
            true,
            "bağlantı başarılı".to_string(),
            "connected".to_string(),
        );
    }

    let kod = havuz
        .hata
        .as_ref()
        .map(|h| h.tur.clone())
        .unwrap_or_else(|| match havuz.durum {
            Durum::Baglanmadi => "baglanmadi".to_string(),
            Durum::Kapali => "kapali".to_string(),
            _ => "okunamadi".to_string(),
        });
    (false, format!("durum: {kod}"), format!("status: {kod}"))
}

// ---------------------------------------------------------------------------
// Claude statusLine zincirleme (`plan.md §8`: önizle → tarihli yedek → açık onay → yaz)
// ---------------------------------------------------------------------------

/// Claude Code'un Windows'ta statusLine/hook komutlarını çalıştırdığı kabuk: Git Bash bulunursa
/// onu (`bash -c`), bulunmazsa PowerShell'i kullanır. Kadran önceki komutu aynı kabukla çalıştırır.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatuslineKabugu {
    Bash(PathBuf),
    PowerShell(PathBuf),
}

/// PowerShell yürütücüsü (`pwsh.exe` PATH'te varsa o, yoksa Windows PowerShell).
pub fn powershell_yolu() -> PathBuf {
    if let Some(path_val) = std::env::var_os("PATH") {
        for dizin in std::env::split_paths(&path_val) {
            let aday = dizin.join("pwsh.exe");
            if aday.is_file() {
                return aday;
            }
        }
    }
    let kok = std::env::var_os("SystemRoot").unwrap_or_else(|| OsString::from(r"C:\Windows"));
    PathBuf::from(kok).join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
}

/// Claude Code'un statusLine komutlarını çalıştıracağı kabuk.
pub fn statusline_kabugu() -> StatuslineKabugu {
    match git_bash_yolu() {
        Some(b) => StatuslineKabugu::Bash(b),
        None => StatuslineKabugu::PowerShell(powershell_yolu()),
    }
}

/// `kadran kaldir` için statusLine geri alma planı.
#[derive(Debug, Clone, PartialEq)]
pub struct StatuslineGeriAlma {
    pub yeni_settings: Value,
    pub onceki_komut: Option<String>,
    pub fark_metni: String,
}

/// statusLine Kadran köprüsünü kullanıyorsa özgün komutu geri koyan (önceki komut yoksa
/// `statusLine` alanını kaldıran) planı döndürür; Kadran'e ait değilse `None`.
pub fn statusline_geri_al_plani(mevcut: &Value) -> Option<StatuslineGeriAlma> {
    let mut nesne = mevcut.as_object()?.clone();
    let sl = nesne.get("statusLine")?.as_object()?.clone();
    let komut = sl.get("command")?.as_str()?;
    if !komut.contains(STATUSLINE_ISARETI) {
        return None;
    }
    let onceki = statusline_onceki_komutu_coz(komut);
    let eski_metin = format!("- \"statusLine\": {}\n", Value::Object(sl.clone()));
    let fark_metni = match &onceki {
        Some(o) => {
            let mut yeni_sl = sl;
            yeni_sl.insert("command".to_string(), json!(o));
            let yeni_deger = Value::Object(yeni_sl);
            let fark = format!("{eski_metin}+ \"statusLine\": {yeni_deger}");
            nesne.insert("statusLine".to_string(), yeni_deger);
            fark
        }
        None => {
            nesne.remove("statusLine");
            format!("{eski_metin}(statusLine kaldırılır; Kadran öncesinde tanımlı değildi)")
        }
    };
    Some(StatuslineGeriAlma {
        yeni_settings: Value::Object(nesne),
        onceki_komut: onceki,
        fark_metni,
    })
}

/// statusLine stdin JSON'undan köprüye gönderilebilecek kota yükünü çıkarır (varsa).
/// Yalnız `rate_limits` nesnesi iletilir; biçim köprüde doğrulanır, uymazsa reddedilir.
pub fn statusline_kota_yuku(stdin_json: &Value) -> Option<Value> {
    let mut rl = stdin_json.get("rate_limits")?.as_object()?.clone();
    if rl.is_empty() {
        return None;
    }
    // Köprü kaynağı statusLine olarak etiketlesin (hassasiyet 1.0; OAuth 0.1 sanılmasın).
    rl.insert("kaynak".to_string(), json!("statusline"));
    Some(Value::Object(rl))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kadran_depo::AgyOkumaIzni;
    use std::path::Path;

    const EXE: &str = "C:/Araclar/Kadran/kadran.exe";

    #[test]
    fn hex_kodlama_gidis_donus_ve_gecersiz_girdi() {
        let k = "node \"C:\\x y\\sl.js\" --a 'b' & echo ç";
        assert_eq!(hex_coz(&hex_kodla(k)).as_deref(), Some(k));
        assert!(hex_coz("abc").is_none());
        assert!(hex_coz("zz").is_none());
    }

    #[test]
    fn statusline_yoksa_yeni_kadran_komutu_eklenir_diger_ayarlar_korunur() {
        let mevcut = json!({ "model": "opus", "env": { "A": "1" } });
        let plan = statusline_plani(Some(&mevcut), EXE).expect("plan");
        assert!(!plan.zaten_kadran);
        assert!(plan.onceki_komut.is_none());
        assert_eq!(plan.yeni_settings["model"], "opus");
        assert_eq!(plan.yeni_settings["env"]["A"], "1");
        let komut = plan.yeni_settings["statusLine"]["command"]
            .as_str()
            .unwrap();
        assert_eq!(komut, format!("{EXE} kopru statusline"));
        assert!(plan.fark_metni.starts_with("+ \"statusLine\""));
    }

    #[test]
    fn mevcut_statusline_ezilmez_zincirlenir_ve_alanlari_korunur() {
        let mevcut = json!({
            "statusLine": { "type": "command", "command": "bash ~/.claude/sl.sh", "padding": 2 }
        });
        let plan = statusline_plani(Some(&mevcut), EXE).expect("plan");
        assert_eq!(plan.onceki_komut.as_deref(), Some("bash ~/.claude/sl.sh"));
        let sl = &plan.yeni_settings["statusLine"];
        assert_eq!(sl["padding"], 2);
        let komut = sl["command"].as_str().unwrap();
        let hex = komut.split("--onceki-hex ").nth(1).expect("zincir");
        assert_eq!(hex_coz(hex).as_deref(), Some("bash ~/.claude/sl.sh"));
        assert!(plan.fark_metni.contains("- \"statusLine\""));
    }

    #[test]
    fn zaten_kadran_ise_degisiklik_yok_ve_desteklenmeyen_tur_reddedilir() {
        let ayni =
            json!({ "statusLine": { "type": "command", "command": statusline_komutu(EXE, None) } });
        let plan = statusline_plani(Some(&ayni), EXE).expect("plan");
        assert!(plan.zaten_kadran);
        assert_eq!(plan.yeni_settings, ayni);

        let diger = json!({ "statusLine": { "type": "static", "text": "x" } });
        assert!(statusline_plani(Some(&diger), EXE).is_err());
        assert!(statusline_plani(Some(&json!([1, 2])), EXE).is_err());
        assert!(statusline_plani(None, EXE).is_ok());
    }

    #[test]
    fn yedek_adi_tarihli_ve_cakismada_sirali() {
        assert_eq!(
            statusline_yedek_adi("2026-11-16 14:30:05", 1),
            "settings.kadran-yedek 2026-11-16 14.30.05.json"
        );
        assert_eq!(
            statusline_yedek_adi("2026-11-16 14:30:05", 2),
            "settings.kadran-yedek 2026-11-16 14.30.05 (2).json"
        );
    }

    #[test]
    fn kota_yuku_yalniz_rate_limits_nesnesinden_cikar() {
        let girdi = json!({ "model": { "id": "x" }, "rate_limits": { "five_hour": { "used_percentage": 12 } } });
        assert_eq!(
            statusline_kota_yuku(&girdi),
            Some(json!({ "five_hour": { "used_percentage": 12 }, "kaynak": "statusline" }))
        );
        assert!(statusline_kota_yuku(&json!({ "model": "x" })).is_none());
        assert!(statusline_kota_yuku(&json!({ "rate_limits": {} })).is_none());
    }

    #[test]
    fn exe_metni_kabuklarda_calisacak_bicimde_uretilir() {
        // Boşluksuz yol: tırnaksız, ileri bölülü (Git Bash, PowerShell, cmd ortak).
        assert_eq!(
            statusline_exe_metni(r"C:\Araclar\Kadran\kadran.exe", None, true),
            "C:/Araclar/Kadran/kadran.exe"
        );
        // Boşluklu yol: kısa yol varsa o kullanılır.
        assert_eq!(
            statusline_exe_metni(
                r"C:\Program Files\Kadran\kadran.exe",
                Some(r"C:\PROGRA~1\Kadran\kadran.exe"),
                false
            ),
            "C:/PROGRA~1/Kadran/kadran.exe"
        );
        // Kısa yol yoksa kabuğa özgü: bash `"..."`, PowerShell `& "..."`.
        assert_eq!(
            statusline_exe_metni(r"C:\Program Files\Kadran\kadran.exe", None, true),
            "\"C:/Program Files/Kadran/kadran.exe\""
        );
        assert_eq!(
            statusline_exe_metni(r"C:\Program Files (x86)\C\kadran.exe", None, false),
            "& \"C:/Program Files (x86)/C/kadran.exe\""
        );
        // Türkçe karakter sorun değil, virgül/ampersand tırnak gerektirir.
        assert_eq!(
            statusline_exe_metni(r"C:\Kullanıcı\Çetvel\kadran.exe", None, false),
            "C:/Kullanıcı/Çetvel/kadran.exe"
        );
        assert!(statusline_exe_metni(r"C:\a,b\kadran.exe", None, false).starts_with("& "));
    }

    #[test]
    fn eski_bicimli_kadran_sarmalayicisi_ozgun_komutla_guncellenir() {
        let eski_komut = format!(
            "\"C:\\Program Files\\Kadran\\kadran.exe\" kopru statusline --onceki-hex {}",
            hex_kodla("jq -r '.model.display_name'")
        );
        let mevcut = json!({ "statusLine": { "type": "command", "command": eski_komut } });
        let plan = statusline_plani(Some(&mevcut), EXE).expect("plan");
        assert!(!plan.zaten_kadran, "eski biçim güncellenmeli");
        assert_eq!(
            plan.onceki_komut.as_deref(),
            Some("jq -r '.model.display_name'")
        );
        let yeni = plan.yeni_settings["statusLine"]["command"]
            .as_str()
            .unwrap();
        assert!(yeni.starts_with("C:/Araclar/Kadran/kadran.exe kopru statusline"));
        assert_eq!(
            statusline_onceki_komutu_coz(yeni).as_deref(),
            Some("jq -r '.model.display_name'"),
            "zincir iç içe sarılmaz"
        );
        // Güncel biçim ikinci kez sarılmaz.
        let ikinci = statusline_plani(Some(&plan.yeni_settings), EXE).expect("plan");
        assert!(ikinci.zaten_kadran);
    }

    #[test]
    fn kisa_yol_bosluksuz_ve_var_olan_dosyayi_gosterir() {
        let d = std::env::temp_dir().join(format!("kadran kisa yol {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("kadran.exe");
        std::fs::write(&exe, b"").unwrap();
        // Birimde 8.3 adları kapalıysa `None` (o zaman kabuğa özgü tırnaklı biçim kullanılır).
        if let Some(kisa) = kisa_yol_al(&exe) {
            assert!(!kisa.contains(' '), "{kisa}");
            assert!(Path::new(&kisa).is_file());
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn geri_alma_onceki_komutu_koyar_ya_da_alani_kaldirir() {
        let zincir = json!({
            "model": "opus",
            "statusLine": {
                "type": "command",
                "command": statusline_komutu(EXE, Some("bash ~/.claude/sl.sh")),
                "padding": 1
            }
        });
        let plan = statusline_geri_al_plani(&zincir).expect("kadran");
        assert_eq!(plan.onceki_komut.as_deref(), Some("bash ~/.claude/sl.sh"));
        assert_eq!(
            plan.yeni_settings["statusLine"]["command"],
            "bash ~/.claude/sl.sh"
        );
        assert_eq!(plan.yeni_settings["statusLine"]["padding"], 1);
        assert_eq!(plan.yeni_settings["model"], "opus");

        let yalniz =
            json!({ "statusLine": { "type": "command", "command": statusline_komutu(EXE, None) } });
        let plan = statusline_geri_al_plani(&yalniz).expect("kadran");
        assert!(plan.onceki_komut.is_none());
        assert!(plan.yeni_settings.get("statusLine").is_none());

        let baskasi = json!({ "statusLine": { "type": "command", "command": "jq -r .x" } });
        assert!(statusline_geri_al_plani(&baskasi).is_none());
        assert!(statusline_geri_al_plani(&json!({})).is_none());
    }

    #[test]
    fn settings_yedekle_ve_yaz_tarihli_yedek_birakir() {
        let d = std::env::temp_dir().join(format!("kadran-settings-yaz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let yol = d.join("settings.json");
        std::fs::write(&yol, "{\"a\":1}").unwrap();
        let yedek = settings_yedekle_ve_yaz(
            &yol,
            Some("{\"a\":1}"),
            &json!({"a": 2}),
            "2026-11-16 10:00:00",
        )
        .unwrap()
        .expect("yedek adı");
        assert_eq!(
            std::fs::read_to_string(d.join(&yedek)).unwrap(),
            "{\"a\":1}"
        );
        let yeni: Value = serde_json::from_str(&std::fs::read_to_string(&yol).unwrap()).unwrap();
        assert_eq!(yeni["a"], 2);
        let ikinci = settings_yedekle_ve_yaz(
            &yol,
            Some("{\"a\":2}"),
            &json!({"a": 3}),
            "2026-11-16 10:00:00",
        )
        .unwrap()
        .unwrap();
        assert_ne!(ikinci, yedek, "yedek üzerine yazılmaz");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn git_bash_wsl_yerine_git_kokunden_bulunur() {
        let d = std::env::temp_dir().join(format!("kadran-gitbash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let git_cmd = d.join("Git").join("cmd");
        let git_bin = d.join("Git").join("bin");
        let wsl = d.join("System32");
        for k in [&git_cmd, &git_bin, &wsl] {
            std::fs::create_dir_all(k).unwrap();
        }
        std::fs::write(git_cmd.join("git.exe"), b"").unwrap();
        std::fs::write(git_bin.join("bash.exe"), b"").unwrap();
        std::fs::write(wsl.join("bash.exe"), b"").unwrap();
        let path = std::env::join_paths([wsl.clone(), git_cmd.clone()]).unwrap();
        let bulunan = git_bash_yolu_ortamla(|ad| (ad == "PATH").then(|| path.clone()));
        assert_eq!(bulunan, Some(git_bin.join("bash.exe")));
        // Git yoksa (yalnız WSL bash) bulunmaz → PowerShell'e düşülür.
        let yalniz_wsl = std::env::join_paths([wsl.clone()]).unwrap();
        assert!(git_bash_yolu_ortamla(|ad| (ad == "PATH").then(|| yalniz_wsl.clone())).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn platform_ve_codex_durum_esleme() {
        assert_eq!(platform_normalize("Codex"), Some("codex"));
        assert_eq!(platform_normalize("claude_max"), Some("claude"));
        assert_eq!(platform_normalize("opencode"), Some("opencode"));
        assert_eq!(platform_normalize("DeepSeek_Harness"), Some("dsh"));
        assert_eq!(platform_normalize("gemini"), None);
        assert_eq!(codex_durumu(false, true, None), "yok");
        assert_eq!(codex_durumu(true, false, None), "giris_gerek");
        assert_eq!(codex_durumu(true, true, None), "bulundu");
        // auth.json var ama app-server oturumu reddetti (süresi dolmuş giriş).
        assert_eq!(codex_durumu(true, true, Some("giris_gerek")), "giris_gerek");
        assert_eq!(codex_durumu(true, true, Some("zaman_asimi")), "bulundu");
        assert_eq!(codex_durumu(false, true, Some("giris_gerek")), "yok");
        assert_eq!(agy_izni_coz("OTOMATIK").unwrap(), AgyOkumaIzni::Otomatik);
        assert!(agy_izni_coz("her_sey").is_err());
    }
}
