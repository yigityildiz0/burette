//! Sentetik fikstürlerle uçtan uca tarayıcı testleri (gerçek istem, yanıt, yol ya da kimlik yok).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use kadran_maliyet::{
    FiyatTablosu, MaliyetAyari, MaliyetOzeti, MaliyetTarayici, PlatformOzeti, TurButcesi,
};
use time::{OffsetDateTime, UtcOffset};

struct Kok(PathBuf);

impl Kok {
    fn yeni(ad: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("kadran-maliyet-test-{ad}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }

    fn claude(&self) -> PathBuf {
        self.0.join(".claude")
    }

    fn proje(&self) -> PathBuf {
        let p = self.claude().join("projects").join("C--ornek-proje");
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn codex_gun(&self, z: OffsetDateTime) -> PathBuf {
        let t = z.date();
        let p = self
            .0
            .join(".codex")
            .join("sessions")
            .join(format!("{:04}", t.year()))
            .join(format!("{:02}", u8::from(t.month())))
            .join(format!("{:02}", t.day()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn ayar(&self, durum: Option<PathBuf>) -> MaliyetAyari {
        MaliyetAyari {
            claude_kok: Some(self.claude()),
            codex_kok: Some(self.0.join(".codex")),
            durum_yolu: durum,
            fiyatlar: FiyatTablosu::varsayilan(),
            butce: TurButcesi::default(),
        }
    }
}

impl Drop for Kok {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn iso(z: OffsetDateTime) -> String {
    z.format(&time::format_description::well_known::Rfc3339)
        .unwrap()
}

fn kullanim(giris: u64, cikti: u64, y5: u64, y1: u64, okuma: u64) -> String {
    format!(
        r#"{{"input_tokens":{giris},"cache_creation_input_tokens":{},"cache_read_input_tokens":{okuma},"output_tokens":{cikti},"cache_creation":{{"ephemeral_5m_input_tokens":{y5},"ephemeral_1h_input_tokens":{y1}}},"output_tokens_details":{{"thinking_tokens":7}},"server_tool_use":{{"web_search_requests":0,"web_fetch_requests":0}},"service_tier":"standard","speed":"standard","inference_geo":"global","iterations":[]}}"#,
        y5 + y1
    )
}

fn claude_satiri(id: &str, istek: &str, model: &str, z: OffsetDateTime, usage: &str) -> String {
    format!(
        r#"{{"parentUuid":"p0","isSidechain":false,"message":{{"model":"{model}","id":"{id}","type":"message","role":"assistant","content":[{{"type":"text","text":"sentetik yanıt metni"}}],"stop_reason":"end_turn","usage":{usage}}},"requestId":"{istek}","type":"assistant","uuid":"u0","timestamp":"{}","cwd":"C:\\sentetik\\yol","sessionId":"oturum-0"}}"#,
        iso(z)
    )
}

fn yaz(yol: &Path, satirlar: &[String]) {
    let mut f = std::fs::File::create(yol).unwrap();
    for s in satirlar {
        writeln!(f, "{s}").unwrap();
    }
}

fn ekle(yol: &Path, metin: &str) {
    let mut f = std::fs::OpenOptions::new().append(true).open(yol).unwrap();
    f.write_all(metin.as_bytes()).unwrap();
}

fn tamamla(t: &mut MaliyetTarayici) -> usize {
    let mut tur = 0;
    loop {
        tur += 1;
        assert!(tur < 10_000, "ilk dizinleme bitmedi");
        if t.tur(OffsetDateTime::now_utc()).unwrap().bitti {
            return tur;
        }
    }
}

fn ozet(t: &MaliyetTarayici) -> MaliyetOzeti {
    t.ozet(OffsetDateTime::now_utc(), UtcOffset::UTC).unwrap()
}

fn p<'a>(o: &'a MaliyetOzeti, ad: &str) -> &'a PlatformOzeti {
    &o.platformlar[ad]
}

fn yakin(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn claude_tekrarlar_elenir_eski_ve_sentetik_sayilmaz_maliyet_dogru() {
    let kok = Kok::yeni("claude");
    let proje = kok.proje();
    let simdi = OffsetDateTime::now_utc();
    let s1 = claude_satiri(
        "msg_1",
        "req_1",
        "claude-opus-5-5",
        simdi - Duration::from_secs(3600),
        &kullanim(100_000, 50_000, 200_000, 100_000, 1_000_000),
    );
    let s2 = claude_satiri(
        "msg_2",
        "req_2",
        "claude-sonnet-5-5-20261101",
        simdi - Duration::from_secs(3000),
        &kullanim(10_000, 20_000, 0, 0, 0),
    );
    let s3 = claude_satiri(
        "msg_3",
        "req_3",
        "claude-opus-5-5",
        simdi - Duration::from_secs(2000),
        &kullanim(1_000_000, 0, 0, 0, 0),
    );
    let s4 = claude_satiri(
        "msg_4",
        "req_4",
        "claude-gizemli-9",
        simdi - Duration::from_secs(60),
        &kullanim(5_000, 0, 0, 0, 0),
    );
    let eski = claude_satiri(
        "msg_eski",
        "req_eski",
        "claude-opus-5-5",
        simdi - Duration::from_secs(40 * 86_400),
        &kullanim(999, 0, 0, 0, 0),
    );
    let sentetik = claude_satiri(
        "msg_s",
        "req_s",
        "<synthetic>",
        simdi - Duration::from_secs(100),
        &kullanim(0, 0, 0, 0, 0),
    );
    // İçeriğinde "usage" ve "assistant" geçen kullanıcı satırı ön süzgeçten geçer ama sayılmaz.
    let kullanici = format!(
        r#"{{"type":"user","message":{{"role":"user","content":"\"type\":\"assistant\" \"usage\":{{\"input_tokens\":5}}"}},"timestamp":"{}"}}"#,
        iso(simdi)
    );
    // Aynı yanıt içerik bloğu başına üç satır.
    yaz(
        &proje.join("oturum-a.jsonl"),
        &[
            s1.clone(),
            s1.clone(),
            s1.clone(),
            kullanici,
            sentetik,
            eski,
            s2.clone(),
        ],
    );
    // Alt ajan dökümü: kendi iletisi + ana dosyadaki bir iletinin kopyası.
    let alt = proje.join("oturum-a").join("subagents");
    std::fs::create_dir_all(&alt).unwrap();
    yaz(&alt.join("agent-x.jsonl"), &[s3, s1.clone()]);
    // Devam ettirilen oturum eski iletiyi kopyalar.
    yaz(&proje.join("oturum-b.jsonl"), &[s2, s4]);

    let mut t = MaliyetTarayici::yeni(kok.ayar(None)).unwrap();
    let r = t.tur(OffsetDateTime::now_utc()).unwrap();
    assert!(r.bitti && r.degisti);
    assert_eq!(r.aday_dosya, 3);
    assert_eq!(r.yeni_istek, 4);
    assert_eq!(r.tekrar_atlanan, 4);

    let o = ozet(&t);
    let c = p(&o, "claude");
    assert!(c.kaynak_bulundu && c.ilk_dizinleme_tamam);
    assert_eq!(c.istek_30, 4);
    assert_eq!(c.token_30, 1_450_000 + 30_000 + 1_000_000 + 5_000);
    // Opus 5.5: 0.4 + 1.0 + 1.0 + 0.8 + 0.2 = 3.4; Sonnet 5.5: 0.02 + 0.2; Opus: 4.0.
    assert!(yakin(c.gun30_usd, 7.62), "{}", c.gun30_usd);
    assert_eq!(c.fiyati_bilinmeyen_token, 5_000);
    assert_eq!(c.en_cok_model.as_deref(), Some("Opus 5.5"));
    assert_eq!(c.son_istek_token, Some(5_000));
    assert_eq!(c.token_dokumu_30.akil_yurutme, 4 * 7);
    assert_eq!(c.token_dokumu_30.onbellek_yazma, 300_000);
    let bilinmeyen = c
        .model_paylari
        .iter()
        .find(|m| m.model == "claude-gizemli-9")
        .unwrap();
    assert_eq!(bilinmeyen.usd, None);
    assert_eq!(bilinmeyen.gorunen, "claude-gizemli-9");
    let pay_toplam: f64 = c.model_paylari.iter().map(|m| m.pay).sum();
    assert!(yakin(pay_toplam, 1.0));
    assert_eq!(c.gunluk.len(), 31);
    let gunluk_token: u64 = c.gunluk.iter().map(|g| g.token).sum();
    assert_eq!(gunluk_token, c.token_30);
    // Codex kökü yok: boş ama geçerli.
    let x = p(&o, "codex");
    assert!(!x.kaynak_bulundu && x.ilk_dizinleme_tamam);
    assert_eq!(x.token_30, 0);

    // Değişmemiş dosya açılmaz, diske yazılmaz.
    let r = t.tur(OffsetDateTime::now_utc()).unwrap();
    assert_eq!((r.islenen_dosya, r.yeni_istek, r.degisti), (0, 0, false));

    // JSON şeması: Türkçe snake_case alanlar; metin ve yol sızmaz.
    let json = serde_json::to_string(&o).unwrap();
    for alan in [
        "\"bugun_usd\"",
        "\"gun30_usd\"",
        "\"token_30\"",
        "\"son_istek_token\"",
        "\"gunluk\"",
        "\"model_paylari\"",
        "\"en_cok_model\"",
        "\"fiyati_bilinmeyen_token\"",
        "\"ilk_dizinleme_tamam\"",
        "\"claude\"",
        "\"codex\"",
    ] {
        assert!(json.contains(alan), "{alan} yok");
    }
    for gizli in ["sentetik", "C--ornek-proje", "oturum-0", "msg_1", "req_1"] {
        assert!(!json.contains(gizli), "{gizli} sızdı");
    }
}

fn codex_sayac(z: OffsetDateTime, toplam: [u64; 5], son: [u64; 5]) -> String {
    let k = |d: [u64; 5]| {
        format!(
            r#"{{"input_tokens":{},"cached_input_tokens":{},"cache_write_input_tokens":{},"output_tokens":{},"reasoning_output_tokens":{},"total_tokens":{}}}"#,
            d[0],
            d[1],
            d[2],
            d[3],
            d[4],
            d[0] + d[3]
        )
    };
    format!(
        r#"{{"timestamp":"{}","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{},"last_token_usage":{},"last_usage_includes_reasoning":true,"model_context_window":272000}},"rate_limits":{{"primary":null}}}}}}"#,
        iso(z),
        k(toplam),
        k(son)
    )
}

#[test]
fn codex_toplam_farki_yinelenen_ve_sifirlanan_sayaca_dayanikli() {
    let kok = Kok::yeni("codex");
    let simdi = OffsetDateTime::now_utc() - Duration::from_secs(600);
    let gun = kok.codex_gun(simdi);
    let z = |sn: u64| simdi + Duration::from_secs(sn);
    let a = [100_000, 40_000, 0, 20_000, 5_000];
    let b = [300_000, 140_000, 0, 50_000, 10_000];
    let c = [50_000, 0, 0, 10_000, 0];
    let satirlar = vec![
        format!(
            r#"{{"timestamp":"{}","type":"session_meta","payload":{{"id":"sentetik-oturum","cwd":"C:\\sentetik"}}}}"#,
            iso(z(0))
        ),
        format!(
            r#"{{"timestamp":"{}","type":"turn_context","payload":{{"turn_id":"t1","cwd":"C:\\sentetik","model":"gpt-6.2-sol","effort":"high"}}}}"#,
            iso(z(1))
        ),
        format!(
            r#"{{"timestamp":"{}","type":"event_msg","payload":{{"type":"token_count","info":null,"rate_limits":null}}}}"#,
            iso(z(2))
        ),
        codex_sayac(z(3), a, a),
        // Aynı toplam (yalnız oran sınırı güncellemesi): yeni istek değil.
        codex_sayac(z(4), a, a),
        // Metninde token_count geçen yanıt öğesi sayılmaz.
        format!(
            r#"{{"timestamp":"{}","type":"response_item","payload":{{"type":"message","role":"assistant","content":[{{"type":"output_text","text":"\"token_count\" hakkında sentetik metin"}}]}}}}"#,
            iso(z(5))
        ),
        codex_sayac(z(6), b, [200_000, 100_000, 0, 30_000, 5_000]),
        // Sayaç sıfırlandı: son kullanım alınır.
        codex_sayac(z(7), c, c),
        // Aynı kullanımı ikinci kez taşıyan kayıt okunmaz.
        format!(
            r#"{{"timestamp":"{}","type":"token_usage_record","payload":{{"usage":{{"input_tokens":9999999}}}}}}"#,
            iso(z(8))
        ),
    ];
    yaz(
        &gun.join("rollout-2026-01-01T00-00-00-sentetik.jsonl"),
        &satirlar,
    );
    // Rollout adı taşımayan dosya okunmaz.
    yaz(&gun.join("baska.jsonl"), &[codex_sayac(z(9), b, b)]);

    let mut t = MaliyetTarayici::yeni(kok.ayar(None)).unwrap();
    let r = t.tur(OffsetDateTime::now_utc()).unwrap();
    assert_eq!(r.yeni_istek, 3);
    let o = ozet(&t);
    let x = p(&o, "codex");
    assert!(x.kaynak_bulundu);
    assert_eq!(x.istek_30, 3);
    assert_eq!(x.token_30, 120_000 + 230_000 + 60_000);
    // gpt-6.2-sol (istek girişi 272K altında): giriş 2 $, önbellek okuma 0,10 $, çıktı 10 $.
    assert!(yakin(x.gun30_usd, 0.324 + 0.51 + 0.2), "{}", x.gun30_usd);
    assert_eq!(x.token_dokumu_30.onbellek_okuma, 140_000);
    assert_eq!(x.token_dokumu_30.akil_yurutme, 10_000);
    assert_eq!(x.en_cok_model.as_deref(), Some("GPT-6.2 Sol"));
    assert_eq!(x.son_istek_token, Some(60_000));

    // Artımlı: yeni olay eklenince yalnız fark sayılır.
    let d = [90_000, 10_000, 0, 15_000, 0];
    ekle(
        &gun.join("rollout-2026-01-01T00-00-00-sentetik.jsonl"),
        &format!("{}\n", codex_sayac(z(10), d, d)),
    );
    let r = t.tur(OffsetDateTime::now_utc()).unwrap();
    assert_eq!((r.islenen_dosya, r.yeni_istek), (1, 1));
    let x2 = ozet(&t).platformlar["codex"].clone();
    assert_eq!(x2.token_30, x.token_30 + 45_000);

    // İstek girişi 272K'yı aşınca uzun bağlam katmanı: giriş 4 $.
    let u = [400_000, 0, 0, 0, 0];
    let ikinci = gun.join("rollout-2026-01-01T00-00-01-sentetik.jsonl");
    yaz(
        &ikinci,
        &[
            format!(
                r#"{{"timestamp":"{}","type":"turn_context","payload":{{"model":"gpt-6.2-sol"}}}}"#,
                iso(z(11))
            ),
            codex_sayac(z(12), u, u),
        ],
    );
    t.tur(OffsetDateTime::now_utc()).unwrap();
    let x3 = ozet(&t).platformlar["codex"].clone();
    assert!(
        yakin(x3.gun30_usd - x2.gun30_usd, 1.6),
        "{}",
        x3.gun30_usd - x2.gun30_usd
    );
}

#[test]
fn yarim_satir_tamamlanana_kadar_sayilmaz() {
    let kok = Kok::yeni("yarim");
    let yol = kok.proje().join("oturum.jsonl");
    let simdi = OffsetDateTime::now_utc() - Duration::from_secs(120);
    let s1 = claude_satiri(
        "m1",
        "r1",
        "claude-opus-5-5",
        simdi,
        &kullanim(10, 1, 0, 0, 0),
    );
    let s2 = claude_satiri(
        "m2",
        "r2",
        "claude-opus-5-5",
        simdi,
        &kullanim(20, 2, 0, 0, 0),
    );
    let (bas, son) = s2.split_at(s2.len() / 2);
    std::fs::write(&yol, format!("{s1}\n{bas}")).unwrap();
    let mut t = MaliyetTarayici::yeni(kok.ayar(None)).unwrap();
    let r = t.tur(OffsetDateTime::now_utc()).unwrap();
    assert_eq!(r.yeni_istek, 1);
    assert!(r.bitti, "yalnız yarım satır kaldıysa iş bekleyen sayılmaz");
    ekle(&yol, &format!("{son}\n"));
    let r = t.tur(OffsetDateTime::now_utc()).unwrap();
    assert_eq!(r.yeni_istek, 1);
    assert_eq!(p(&ozet(&t), "claude").token_30, 33);
}

#[test]
fn kucuk_butceyle_bolunmus_dizinleme_ayni_sonucu_verir() {
    let kok = Kok::yeni("butce");
    let proje = kok.proje();
    let simdi = OffsetDateTime::now_utc() - Duration::from_secs(300);
    for dosya in 0..4 {
        let satirlar: Vec<String> = (0..1500)
            .map(|i| {
                claude_satiri(
                    &format!("m{dosya}-{i}"),
                    &format!("r{dosya}-{i}"),
                    "claude-sonnet-5-5",
                    simdi,
                    &kullanim(100 + i, 10, 0, 0, 1000),
                )
            })
            .collect();
        yaz(&proje.join(format!("oturum-{dosya}.jsonl")), &satirlar);
    }
    let mut tek = MaliyetTarayici::yeni(kok.ayar(None)).unwrap();
    tamamla(&mut tek);
    let beklenen = p(&ozet(&tek), "claude").clone();
    assert_eq!(beklenen.istek_30, 6000);

    let mut ayar = kok.ayar(None);
    ayar.butce = TurButcesi {
        azami_bayt: 64 * 1024,
        azami_sure: Duration::from_secs(60),
    };
    let mut parcali = MaliyetTarayici::yeni(ayar).unwrap();
    let ilk = parcali.tur(OffsetDateTime::now_utc()).unwrap();
    assert!(!ilk.bitti && ilk.bekleyen_bayt > 0);
    assert!(!p(&ozet(&parcali), "claude").ilk_dizinleme_tamam);
    let turlar = tamamla(&mut parcali);
    assert!(turlar > 5, "{turlar}");
    let o = p(&ozet(&parcali), "claude").clone();
    assert!(o.ilk_dizinleme_tamam);
    assert_eq!(o.istek_30, beklenen.istek_30);
    assert_eq!(o.token_30, beklenen.token_30);
    assert_eq!(o.gun30_usd, beklenen.gun30_usd);
}

#[test]
fn kalici_durum_yeniden_acilista_cift_saymaz() {
    let kok = Kok::yeni("kalici");
    let durum = kok.0.join("durum").join("maliyet.sqlite");
    let proje = kok.proje();
    let z = OffsetDateTime::now_utc() - Duration::from_secs(900);
    let s1 = claude_satiri(
        "m1",
        "r1",
        "claude-opus-5-5",
        z,
        &kullanim(100, 10, 0, 0, 0),
    );
    yaz(&proje.join("a.jsonl"), std::slice::from_ref(&s1));
    {
        let mut t = MaliyetTarayici::yeni(kok.ayar(Some(durum.clone()))).unwrap();
        assert_eq!(t.tur(OffsetDateTime::now_utc()).unwrap().yeni_istek, 1);
    }
    // Yeniden açılış: değişmemiş dosya okunmaz; devam ettirilen oturum kopyası sayılmaz.
    let s2 = claude_satiri("m2", "r2", "claude-opus-5-5", z, &kullanim(1, 1, 0, 0, 0));
    yaz(&proje.join("b.jsonl"), &[s1, s2]);
    let mut t = MaliyetTarayici::yeni(kok.ayar(Some(durum))).unwrap();
    let r = t.tur(OffsetDateTime::now_utc()).unwrap();
    assert_eq!((r.islenen_dosya, r.yeni_istek, r.tekrar_atlanan), (1, 1, 1));
    let c = p(&ozet(&t), "claude").clone();
    assert_eq!((c.istek_30, c.token_30), (2, 112));
    assert!(c.ilk_dizinleme_tamam);
    // Son istek kalıcı durumdan yüklendi; aynı zamanlı daha sonra okunan istek onun yerine geçti.
    assert_eq!(c.son_istek_token, Some(2));
}

#[test]
fn eski_dosya_acilmaz_kesilen_dosya_cift_saymaz() {
    let kok = Kok::yeni("eski");
    let proje = kok.proje();
    let z = OffsetDateTime::now_utc() - Duration::from_secs(600);
    let eski = proje.join("eski.jsonl");
    yaz(
        &eski,
        &[claude_satiri(
            "e1",
            "r",
            "claude-opus-5-5",
            z,
            &kullanim(7, 0, 0, 0, 0),
        )],
    );
    let f = std::fs::File::options().write(true).open(&eski).unwrap();
    f.set_modified(std::time::SystemTime::now() - Duration::from_secs(40 * 86_400))
        .unwrap();
    drop(f);
    let yol = proje.join("kesilen.jsonl");
    let s1 = claude_satiri("k1", "r1", "claude-opus-5-5", z, &kullanim(100, 0, 0, 0, 0));
    let s2 = claude_satiri("k2", "r2", "claude-opus-5-5", z, &kullanim(200, 0, 0, 0, 0));
    yaz(&yol, &[s1.clone(), s2]);
    let mut t = MaliyetTarayici::yeni(kok.ayar(None)).unwrap();
    let r = t.tur(OffsetDateTime::now_utc()).unwrap();
    assert_eq!((r.aday_dosya, r.yeni_istek), (1, 2));
    // Dosya daha kısa içerikle yeniden yazıldı (sıkıştırma): baştan okunur, aynı ileti sayılmaz.
    let s3 = claude_satiri("k3", "r3", "claude-opus-5-5", z, &kullanim(5, 0, 0, 0, 0));
    yaz(&yol, &[s1, s3]);
    let r = t.tur(OffsetDateTime::now_utc()).unwrap();
    assert_eq!((r.yeni_istek, r.tekrar_atlanan), (1, 1));
    assert_eq!(p(&ozet(&t), "claude").token_30, 305);
}

#[test]
fn bugun_yerel_gune_gore_hesaplanir() {
    let kok = Kok::yeni("yerel");
    let proje = kok.proje();
    let bugun_utc = OffsetDateTime::now_utc().date();
    let gun = bugun_utc.previous_day().unwrap().previous_day().unwrap();
    let saat = |s: u8, d: u8| gun.with_hms(s, d, 0).unwrap().assume_utc();
    yaz(
        &proje.join("a.jsonl"),
        &[
            // +03:00'te 23:30 (gün D) ve 00:30 (gün D+1).
            claude_satiri(
                "y1",
                "r1",
                "claude-opus-5-5",
                saat(20, 30),
                &kullanim(1_000, 0, 0, 0, 0),
            ),
            claude_satiri(
                "y2",
                "r2",
                "claude-opus-5-5",
                saat(21, 30),
                &kullanim(2_000, 0, 0, 0, 0),
            ),
        ],
    );
    let mut t = MaliyetTarayici::yeni(kok.ayar(None)).unwrap();
    t.tur(OffsetDateTime::now_utc()).unwrap();
    let ertesi_ogle = gun
        .next_day()
        .unwrap()
        .with_hms(12, 0, 0)
        .unwrap()
        .assume_utc();
    let ist = t
        .ozet(ertesi_ogle, UtcOffset::from_hms(3, 0, 0).unwrap())
        .unwrap();
    let c = p(&ist, "claude");
    assert_eq!(c.token_bugun, 2_000);
    assert!(yakin(c.bugun_usd, 0.008));
    assert_eq!(c.gunluk[29].token, 1_000);
    assert_eq!(c.gunluk[30].token, 2_000);
    assert_eq!(ist.yerel_saat_farki_dk, 180);
    let utc = t.ozet(ertesi_ogle, UtcOffset::UTC).unwrap();
    assert_eq!(p(&utc, "claude").token_bugun, 0);
    assert_eq!(p(&utc, "claude").gunluk[29].token, 3_000);
}

#[test]
fn katmanlar_ve_fiyat_degisikligi() {
    let kok = Kok::yeni("katman");
    let proje = kok.proje();
    let z = OffsetDateTime::now_utc() - Duration::from_secs(300);
    let hizli = kullanim(1_000_000, 0, 0, 0, 0)
        .replace("\"speed\":\"standard\"", "\"speed\":\"fast\"")
        .replace("\"inference_geo\":\"global\"", "\"inference_geo\":\"us\"");
    yaz(
        &proje.join("a.jsonl"),
        &[
            // Opus 5.5 hızlı + ABD: 4 $ × 2 × 1,1.
            claude_satiri("h1", "r1", "claude-opus-5-5", z, &hizli),
            // Haiku 5.5, istem 100K'yı aşıyor: yüksek katman 0,50 $.
            claude_satiri(
                "h2",
                "r2",
                "claude-haiku-5-5",
                z,
                &kullanim(1_000_000, 0, 0, 0, 0),
            ),
            // Sonnet 5.5 hızlı modu fiyat tablosunda yok: bilinmiyor.
            claude_satiri(
                "h3",
                "r3",
                "claude-sonnet-5-5",
                z,
                &kullanim(1_000, 0, 0, 0, 0)
                    .replace("\"speed\":\"standard\"", "\"speed\":\"fast\""),
            ),
        ],
    );
    let mut t = MaliyetTarayici::yeni(kok.ayar(None)).unwrap();
    t.tur(OffsetDateTime::now_utc()).unwrap();
    let c = p(&ozet(&t), "claude").clone();
    assert!(yakin(c.gun30_usd, 8.8 + 0.5), "{}", c.gun30_usd);
    assert_eq!(c.fiyati_bilinmeyen_token, 1_000);

    let mut tablo = FiyatTablosu::varsayilan();
    tablo.birlestir(
        FiyatTablosu::json_den(
            r#"{"erisim_tarihi":"2026-12-03","modeller":[{"kimlik":"claude-haiku-5-5","gorunen":"Haiku 5.5","fiyat":{"giris":1,"cikti":1}}]}"#,
        )
        .unwrap(),
    );
    t.fiyatlari_degistir(tablo);
    let c = p(&ozet(&t), "claude").clone();
    // Uzun bağlam katmanı geçersiz kılmada tanımlanmadı: standart fiyat (1 $) uygulanır.
    assert!(yakin(c.gun30_usd, 8.8 + 1.0), "{}", c.gun30_usd);
}
