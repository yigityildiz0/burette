//! Yeni kaynakların sentetik fikstürlerle uçtan uca testi: Claude Code oturumları (`claude_dis`),
//! Codex durum veritabanı (WAL) ve Antigravity konuşma dökümleri. Fikstürlerde gizli belirteçler
//! vardır; hiçbiri çıktıda görünmemelidir.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use kadran_ajan::{
    AjanAnlik, AjanDurumu, AjanOkuyucu, Etkinlik, HataTuru, KaynakDurumu, Platform, Yapilandirma,
    kimlik_karma, oturum_karma,
};
use kadran_model::UtcZaman;
use rusqlite::Connection;
use serde_json::json;

/// Çıktıya asla sızmaması gereken metinler.
const GIZLI: [&str; 14] = [
    "GIZLI_ISTEM",
    "GIZLI_BASLIK",
    "GIZLI_YANIT",
    "GIZLI_ACIKLAMA",
    "GIZLI_SONUC",
    "GIZLI_OTURUM_ADI",
    "GIZLI_CWD",
    "GIZLI_DUSUNCE",
    "GIZLI_CSRF",
    "GIZLI_ONIZLEME",
    "GIZLI_ILK_ILETI",
    "--gizli-bayrak",
    "Kullanici",
    "toolu_",
];

fn gecici_kok(ad: &str) -> PathBuf {
    let kok = std::env::temp_dir().join(format!("kadran-kaynak-{ad}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&kok);
    std::fs::create_dir_all(&kok).unwrap();
    kok
}

fn satir_ekle(yol: &Path, deger: serde_json::Value) {
    std::fs::create_dir_all(yol.parent().unwrap()).unwrap();
    let mut d = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(yol)
        .unwrap();
    writeln!(d, "{deger}").unwrap();
}

fn gizlilik_denetle(anlik: &AjanAnlik, ham_kimlikler: &[&str]) {
    let metin = serde_json::to_string(anlik).unwrap();
    for g in GIZLI.iter().chain(ham_kimlikler) {
        assert!(!metin.contains(g), "çıktıda gizli metin var: {g}\n{metin}");
    }
}

fn mtime_ayarla(yol: &Path, once_sn: u64) {
    let f = std::fs::OpenOptions::new().write(true).open(yol).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(once_sn))
        .unwrap();
}

// ---------------------------------------------------------------- Claude Code

const S1: &str = "11111111-aaaa-4bbb-8ccc-000000000001";
const S2: &str = "22222222-aaaa-4bbb-8ccc-000000000002";
const S3: &str = "33333333-aaaa-4bbb-8ccc-000000000003";
const S_ESKI: &str = "44444444-aaaa-4bbb-8ccc-000000000004";
const A1: &str = "a1b2c3d4e5f6a7b8c";
const W1: &str = "w1b2c3d4e5f6a7b8c";

fn oturum_kaydi(dizin: &Path, dosya: &str, pid: u32, oturum: &str, proc_start: &str, durum: &str) {
    let simdi_ms = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    std::fs::create_dir_all(dizin).unwrap();
    std::fs::write(
        dizin.join(dosya),
        json!({"pid": pid, "sessionId": oturum, "cwd": "C:\\Kullanici\\GIZLI_CWD",
               "startedAt": simdi_ms - 600_000, "procStart": proc_start, "version": "2.1.0",
               "kind": "interactive", "entrypoint": "claude-desktop", "name": "GIZLI_OTURUM_ADI",
               "updatedAt": simdi_ms - 5_000, "status": durum, "statusUpdatedAt": simdi_ms - 5_000})
        .to_string(),
    )
    .unwrap();
}

#[test]
fn claude_oturumlari_alt_ajanlar_kuyruk_ve_gizlilik() {
    let kok = gecici_kok("claude");
    let claude = kok.join(".claude");
    let proje = claude.join("projects").join("C--Kullanici-GIZLI_CWD");
    let simdi = UtcZaman::simdi();
    let t = |sn: i64| simdi.ekle_sn(sn).to_iso_z().replace('Z', ".250Z");

    // Canlı oturum kayıtları: S1 meşgul, S3 boşta (aynı süreç, doğru `procStart`); S2'nin süreci
    // yok; yanlış `procStart` (PID yeniden kullanımı) canlı sayılmaz.
    let pid = std::process::id();
    let olus = kadran_ajan::surec::kendi_olusturma_zamani()
        .map(|z| z.to_string())
        .unwrap_or_default();
    let oturumlar = claude.join("sessions");
    oturum_kaydi(&oturumlar, "1.json", pid, S1, &olus, "busy");
    oturum_kaydi(&oturumlar, "2.json", 0x7fff_fff1, S2, "1", "busy");
    oturum_kaydi(&oturumlar, "3.json", pid, S3, &olus, "idle");
    oturum_kaydi(&oturumlar, "4.json", pid, S_ESKI, "12345", "busy");

    // S1: ana döküm.
    let s1 = proje.join(format!("{S1}.jsonl"));
    satir_ekle(
        &s1,
        json!({"type": "custom-title", "customTitle": "GIZLI_BASLIK", "sessionId": S1}),
    );
    satir_ekle(
        &s1,
        json!({"type": "last-prompt", "lastPrompt": "GIZLI_ISTEM", "sessionId": S1}),
    );
    satir_ekle(
        &s1,
        json!({"type": "user", "timestamp": t(-50), "isSidechain": false, "cwd": "C:\\Kullanici\\GIZLI_CWD",
        "message": {"role": "user", "content": "GIZLI_ISTEM bunu yap"}}),
    );
    satir_ekle(
        &s1,
        json!({"type": "assistant", "timestamp": t(-40), "effort": "xhigh",
        "message": {"model": "claude-opus-5-5", "stop_reason": "tool_use", "content": [
            {"type": "thinking", "thinking": "GIZLI_DUSUNCE"},
            {"type": "tool_use", "id": "toolu_ajan1", "name": "Agent", "input": {"prompt": "GIZLI_ISTEM", "description": "GIZLI_ACIKLAMA"}}]}}),
    );
    satir_ekle(
        &s1,
        json!({"type": "user", "timestamp": t(-39), "toolUseResult": {"status": "async_launched", "agentId": A1, "prompt": "GIZLI_ISTEM", "outputFile": "C:\\Kullanici\\x"},
        "message": {"content": [{"type": "tool_result", "tool_use_id": "toolu_ajan1", "content": "GIZLI_YANIT"}]}}),
    );
    satir_ekle(
        &s1,
        json!({"type": "assistant", "timestamp": t(-10), "effort": "xhigh",
        "message": {"model": "claude-opus-5-5", "stop_reason": "tool_use", "content": [
            {"type": "tool_use", "id": "toolu_bash1", "name": "Bash", "input": {"command": "cargo test --gizli-bayrak"}}]}}),
    );
    satir_ekle(
        &s1,
        json!({"type": "data-flow-records", "records": ["GIZLI_YANIT"]}),
    );

    // S1 alt ajanı (Agent aracı): meta takma ad `sonnet`, döküm gerçek model.
    let alt = proje.join(S1).join("subagents");
    let a1 = alt.join(format!("agent-{A1}.jsonl"));
    std::fs::create_dir_all(&alt).unwrap();
    std::fs::write(
        alt.join(format!("agent-{A1}.meta.json")),
        json!({"agentType": "general-purpose", "isBuiltIn": true, "description": "GIZLI_ACIKLAMA",
               "spawnDepth": 1, "requestShape": "background", "model": "sonnet",
               "pickedEffortModel": "claude-opus-5-5", "toolUseId": "toolu_ajan1"})
        .to_string(),
    )
    .unwrap();
    satir_ekle(
        &a1,
        json!({"type": "user", "timestamp": t(-38), "isSidechain": true, "agentId": A1,
        "message": {"content": "GIZLI_ISTEM"}}),
    );
    satir_ekle(
        &a1,
        json!({"type": "assistant", "timestamp": t(-5), "isSidechain": true, "agentId": A1, "effort": "medium",
        "message": {"model": "claude-sonnet-5-5", "stop_reason": "tool_use", "content": [
            {"type": "tool_use", "id": "toolu_grep", "name": "Grep", "input": {"pattern": "GIZLI_ISTEM"}}]}}),
    );

    // İş akışı alt ajanı: günlükte `result` var → bitti.
    let wf = alt.join("workflows").join("wf_x1");
    let w1 = wf.join(format!("agent-{W1}.jsonl"));
    std::fs::create_dir_all(&wf).unwrap();
    std::fs::write(
        wf.join(format!("agent-{W1}.meta.json")),
        json!({"agentType": "workflow-subagent", "spawnDepth": 1, "model": "opus", "description": "GIZLI_ACIKLAMA"}).to_string(),
    )
    .unwrap();
    satir_ekle(
        &w1,
        json!({"type": "user", "timestamp": t(-30), "isSidechain": true, "message": {"content": "GIZLI_ISTEM"}}),
    );
    satir_ekle(
        &w1,
        json!({"type": "assistant", "timestamp": t(-20), "isSidechain": true,
        "message": {"model": "claude-opus-5-5", "stop_reason": "tool_use", "content": [{"type": "tool_use", "id": "toolu_w", "name": "Read", "input": {}}]}}),
    );
    let gunluk = wf.join("journal.jsonl");
    satir_ekle(
        &gunluk,
        json!({"type": "started", "key": "k", "agentId": W1, "label": "GIZLI_BASLIK", "phase": "p"}),
    );

    // S2: süreci yok, son satır 10 dk önce → listelenmez.
    let s2 = proje.join(format!("{S2}.jsonl"));
    satir_ekle(
        &s2,
        json!({"type": "assistant", "timestamp": t(-600),
        "message": {"model": "claude-opus-5-5", "stop_reason": "tool_use", "content": []}}),
    );

    // S3: canlı ama boşta; 3 MB'lık döküm: yalnız kuyruk okunur (baştaki 5 araç sayılmaz).
    let s3 = proje.join(format!("{S3}.jsonl"));
    for i in 0..5 {
        satir_ekle(
            &s3,
            json!({"type": "assistant", "timestamp": t(-900 + i),
            "message": {"model": "claude-haiku-4-5", "stop_reason": "tool_use", "content": [{"type": "tool_use", "id": format!("toolu_eski{i}"), "name": "Read"}]}}),
        );
    }
    {
        let mut d =
            std::io::BufWriter::new(std::fs::OpenOptions::new().append(true).open(&s3).unwrap());
        let dolgu = json!({"type": "attachment", "timestamp": t(-300), "attachment": {"content": "y".repeat(2000)}}).to_string();
        for _ in 0..1500 {
            writeln!(d, "{dolgu}").unwrap();
        }
    }
    satir_ekle(
        &s3,
        json!({"type": "assistant", "timestamp": t(-60),
        "message": {"model": "claude-sonnet-5-5", "stop_reason": "end_turn", "content": [{"type": "tool_use", "id": "toolu_son", "name": "Read"}]}}),
    );
    assert!(std::fs::metadata(&s3).unwrap().len() > 2 * 1024 * 1024);

    // Pencere dışındaki eski döküm aday olmaz.
    let eski = proje.join("55555555-aaaa-4bbb-8ccc-000000000005.jsonl");
    satir_ekle(
        &eski,
        json!({"type": "assistant", "timestamp": t(-4 * 3600),
        "message": {"model": "claude-opus-5-5", "stop_reason": "tool_use", "content": []}}),
    );
    mtime_ayarla(&eski, 4 * 3600);

    let mut okuyucu = AjanOkuyucu::yeni(Yapilandirma {
        claude_koku: Some(claude.clone()),
        ..Default::default()
    });
    let mut anlik = okuyucu.tara(simdi);
    for _ in 0..4 {
        if !okuyucu.claude_bekleyen_var() {
            break;
        }
        anlik = okuyucu.tara(simdi);
    }
    let hamlar = [S1, S2, S3, A1, W1];
    gizlilik_denetle(&anlik, &hamlar);
    assert_eq!(anlik.kaynaklar["claude_dis"].durum, KaynakDurumu::Izleniyor);

    let kimlik = |yerel: &str| kimlik_karma(Platform::ClaudeDis, yerel);
    let bul = |yerel: &str| anlik.ajanlar.iter().find(|a| a.kimlik == kimlik(yerel));
    let oturum1 = oturum_karma(Platform::ClaudeDis, S1);

    let ana = bul(S1).expect("S1 görünmeli");
    assert_eq!(ana.platform, Platform::ClaudeDis);
    assert_eq!(ana.ad, "Claude Code");
    assert_eq!(ana.durum, AjanDurumu::Calisiyor);
    assert_eq!(ana.etkinlik, Some(Etkinlik::Test));
    assert_eq!(ana.efor.as_deref(), Some("xhigh"));
    assert_eq!(ana.model_bilgi.as_ref().unwrap().gorunen, "Claude Opus 5.5");
    assert_eq!(ana.sayilar.alt_ajan, 1);
    assert!(!ana.alt_ajan);
    assert_eq!(ana.oturum.as_deref(), Some(oturum1.as_str()));

    let a = bul(&format!("{S1}/{A1}")).expect("alt ajan görünmeli");
    assert_eq!(a.ebeveyn.as_deref(), Some(kimlik(S1).as_str()));
    assert!(a.alt_ajan);
    assert_eq!(a.derinlik, 1);
    assert_eq!(a.rol.as_deref(), Some("general-purpose"));
    assert_eq!(a.durum, AjanDurumu::Calisiyor);
    assert_eq!(a.etkinlik, Some(Etkinlik::Arama));
    // `pickedEffortModel` ajanın modeli değildir; döküm `sonnet` diyor.
    assert_eq!(a.model.as_deref(), Some("claude-sonnet-5-5"));
    assert_eq!(a.model_bilgi.as_ref().unwrap().gorunen, "Claude Sonnet 5.5");
    assert_eq!(
        a.oturum.as_deref(),
        Some(oturum1.as_str()),
        "alt ajan ana oturumla aynı oturum"
    );
    // Alt ajanını bekleyen meşgul ana oturum, alt ajanın etkinliğiyle taze kalır (askıya düşmez).
    assert!(ana.son_etkinlik >= a.son_etkinlik);

    let w = bul(&format!("{S1}/{W1}")).expect("iş akışı ajanı");
    assert_eq!(w.rol.as_deref(), Some("workflow-subagent"));
    assert_eq!(w.durum, AjanDurumu::Calisiyor);

    assert!(bul(S2).is_none(), "süreci olmayan eski oturum düşmeli");
    let s3a = bul(S3).expect("canlı boşta oturum");
    assert_eq!(s3a.durum, AjanDurumu::Bekliyor);
    assert_eq!(s3a.sayilar.arac, 1, "yalnız son 2 MB okunmalı");
    assert!(bul("55555555-aaaa-4bbb-8ccc-000000000005").is_none());
    assert!(
        bul(S_ESKI).is_none(),
        "yanlış procStart canlı sayılmaz, dökümü de yok"
    );

    // İş akışı günlüğüne `result` düşer → ajan biter; 60 sn sonra listeden düşer.
    satir_ekle(
        &gunluk,
        json!({"type": "result", "key": "k", "agentId": W1, "result": "GIZLI_SONUC", "sessionId": S1, "toolsUsed": 3}),
    );
    // Ana oturum turu kapatır.
    satir_ekle(
        &s1,
        json!({"type": "assistant", "timestamp": t(1),
        "message": {"model": "claude-opus-5-5", "stop_reason": "end_turn", "content": [{"type": "text", "text": "GIZLI_YANIT"}]}}),
    );
    let anlik = okuyucu.tara(simdi.ekle_sn(2));
    gizlilik_denetle(&anlik, &hamlar);
    let bul = |yerel: &str| anlik.ajanlar.iter().find(|a| a.kimlik == kimlik(yerel));
    // Oturum kaydı hâlâ `busy` ama durum zamanı dökümdeki tur sonundan eski: döküm geçerli.
    assert_eq!(bul(S1).unwrap().durum, AjanDurumu::Bekliyor);
    let w = bul(&format!("{S1}/{W1}"));
    assert!(
        w.is_none() || w.unwrap().durum == AjanDurumu::Bitti,
        "{w:?}"
    );

    // Arka plan ajanı `finished` olur.
    std::fs::write(
        alt.join(format!("agent-{A1}.meta.json")),
        json!({"agentType": "general-purpose", "spawnDepth": 1, "model": "sonnet", "finished": true, "toolUseId": "toolu_ajan1"}).to_string(),
    )
    .unwrap();
    let anlik = okuyucu.tara(simdi.ekle_sn(3));
    let a = anlik
        .ajanlar
        .iter()
        .find(|a| a.kimlik == kimlik(&format!("{S1}/{A1}")));
    assert!(
        a.is_none() || a.unwrap().durum == AjanDurumu::Bitti,
        "{a:?}"
    );

    let _ = std::fs::remove_dir_all(&kok);
}

#[test]
fn claude_durgun_dokum_seyrek_yoklanir_buyuyunce_sicaklasir() {
    let kok = gecici_kok("claude-yoklama");
    let claude = kok.join(".claude");
    let yol = claude
        .join("projects")
        .join("p")
        .join("66666666-aaaa-4bbb-8ccc-000000000006.jsonl");
    let simdi = UtcZaman::simdi();
    let satir = |sn: i64, ad: &str| {
        json!({"type": "assistant", "timestamp": simdi.ekle_sn(sn).to_iso_z(),
            "message": {"model": "claude-opus-5-5", "stop_reason": "tool_use",
            "content": [{"type": "tool_use", "id": "toolu_x", "name": ad}]}})
    };
    satir_ekle(&yol, satir(-5, "Read"));
    let mut okuyucu = AjanOkuyucu::yeni(Yapilandirma {
        claude_koku: Some(claude.clone()),
        ..Default::default()
    });
    let etkinlik = |a: &AjanAnlik| a.ajanlar[0].etkinlik;
    assert_eq!(etkinlik(&okuyucu.tara(simdi)), Some(Etkinlik::Okuma));
    // 40 sn büyüme yok: durgun (6 sn'de bir yoklanır).
    assert_eq!(
        etkinlik(&okuyucu.tara(simdi.ekle_sn(40))),
        Some(Etkinlik::Okuma)
    );
    satir_ekle(&yol, satir(41, "Grep"));
    // Son yoklamadan 2 sn sonra: dosya açılmaz, yeni satır henüz görünmez.
    assert_eq!(
        etkinlik(&okuyucu.tara(simdi.ekle_sn(42))),
        Some(Etkinlik::Okuma)
    );
    // Aralık dolunca okunur; büyüme görüldüğü için yeniden her tur yoklanır.
    assert_eq!(
        etkinlik(&okuyucu.tara(simdi.ekle_sn(47))),
        Some(Etkinlik::Arama)
    );
    satir_ekle(&yol, satir(48, "Edit"));
    assert_eq!(
        etkinlik(&okuyucu.tara(simdi.ekle_sn(49))),
        Some(Etkinlik::Yazma)
    );
    let _ = std::fs::remove_dir_all(&kok);
}

#[test]
fn claude_tur_butcesi_ilk_okumayi_turlara_yayar() {
    let kok = gecici_kok("claude-butce");
    let claude = kok.join(".claude");
    let proje = claude.join("projects").join("p");
    let simdi = UtcZaman::simdi();
    let ts = simdi.ekle_sn(-30).to_iso_z();
    let dolgu = json!({"type": "attachment", "timestamp": ts, "x": "z".repeat(4000)}).to_string();
    for i in 0..12 {
        let yol = proje.join(format!("{i:08}-aaaa-4bbb-8ccc-00000000000{}.jsonl", i % 10));
        std::fs::create_dir_all(&proje).unwrap();
        let mut d = std::io::BufWriter::new(std::fs::File::create(&yol).unwrap());
        for _ in 0..700 {
            writeln!(d, "{dolgu}").unwrap();
        }
        writeln!(
            d,
            "{}",
            json!({"type": "assistant", "timestamp": ts, "message": {"model": "claude-opus-5-5", "stop_reason": "tool_use", "content": []}})
        )
        .unwrap();
    }
    let mut okuyucu = AjanOkuyucu::yeni(Yapilandirma {
        claude_koku: Some(claude.clone()),
        ..Default::default()
    });
    let mut turlar = 0;
    let gorulen = loop {
        let anlik = okuyucu.tara(simdi);
        turlar += 1;
        assert!(okuyucu.claude_okunan_bayt() <= kadran_ajan::claude::TUR_BUTCESI);
        if !okuyucu.claude_bekleyen_var() || turlar > 10 {
            break anlik.ajanlar.len();
        }
    };
    assert!(turlar >= 2, "12 × 2 MB ilk okuma tek tura sığmamalı");
    assert_eq!(gorulen, 12);
    let _ = std::fs::remove_dir_all(&kok);
}

// ---------------------------------------------------------------- Codex durum veritabanı

fn codex_db_olustur(kok: &Path) -> (Connection, Connection) {
    let durum = Connection::open(kok.join("state_5.sqlite")).unwrap();
    durum.pragma_update(None, "journal_mode", "wal").unwrap();
    durum.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    durum
        .execute_batch(
            "CREATE TABLE threads (id TEXT PRIMARY KEY, rollout_path TEXT, created_at INTEGER, updated_at INTEGER,
             source TEXT, model_provider TEXT, cwd TEXT, title TEXT, first_user_message TEXT, agent_nickname TEXT,
             agent_role TEXT, model TEXT, reasoning_effort TEXT, agent_path TEXT, created_at_ms INTEGER,
             updated_at_ms INTEGER, thread_source TEXT, preview TEXT, archived INTEGER, originator TEXT, name TEXT);",
        )
        .unwrap();
    let gecmis = Connection::open(kok.join("thread_history_1.sqlite")).unwrap();
    gecmis.pragma_update(None, "journal_mode", "wal").unwrap();
    gecmis
        .execute_batch(
            "CREATE TABLE thread_turns (thread_id TEXT, turn_id TEXT, rollout_ordinal INTEGER, status TEXT,
             error_json TEXT, started_at INTEGER, completed_at INTEGER, duration_ms INTEGER);",
        )
        .unwrap();
    (durum, gecmis)
}

#[allow(clippy::too_many_arguments)]
fn konu_ekle(
    c: &Connection,
    id: &str,
    rollout: Option<&str>,
    kaynak: &str,
    kaynak_turu: &str,
    model: &str,
    efor: &str,
    rol: Option<&str>,
    guncelleme_ms: i64,
    arsiv: bool,
) {
    c.execute(
        "INSERT OR REPLACE INTO threads (id, rollout_path, created_at, updated_at, source, cwd, title,
         first_user_message, agent_nickname, agent_role, model, reasoning_effort, agent_path, created_at_ms,
         updated_at_ms, thread_source, preview, archived, originator, name)
         VALUES (?1, ?2, 0, 0, ?3, 'C:\\Kullanici\\GIZLI_CWD', 'GIZLI_BASLIK', 'GIZLI_ILK_ILETI', ?4, ?5, ?6, ?7,
         'C:\\Kullanici', ?8, ?9, ?10, 'GIZLI_ONIZLEME', ?11, 'Codex Desktop', 'GIZLI_OTURUM_ADI')",
        rusqlite::params![
            id,
            rollout,
            kaynak,
            rol.map(|_| "Euclid"),
            rol,
            model,
            efor,
            guncelleme_ms - 60_000,
            guncelleme_ms,
            kaynak_turu,
            arsiv as i64,
        ],
    )
    .unwrap();
}

fn tur_ekle(c: &Connection, id: &str, durum: &str, hata: Option<&str>, bas: i64, bit: Option<i64>) {
    c.execute(
        "INSERT INTO thread_turns (thread_id, turn_id, rollout_ordinal, status, error_json, started_at, completed_at)
         VALUES (?1, 't', 1, ?2, ?3, ?4, ?5)",
        rusqlite::params![id, durum, hata, bas, bit],
    )
    .unwrap();
}

#[test]
fn codex_durum_veritabani_wal_agac_ve_tur_durumu() {
    let kok = gecici_kok("codex-db");
    let codex = kok.join(".codex");
    let gun = codex.join("sessions").join("2026").join("12").join("01");
    std::fs::create_dir_all(&gun).unwrap();
    std::fs::write(codex.join("auth.json"), b"{\"tokens\":\"GIZLI_CSRF\"}").unwrap();
    let simdi = UtcZaman::simdi();
    let ms = simdi.as_offset().unix_timestamp() * 1000;
    let sn = ms / 1000;
    let (durum, gecmis) = codex_db_olustur(&codex);

    let t1 = "019b-kok-thread";
    let rollout = gun.join(format!("rollout-2026-12-01T10-00-00-{t1}.jsonl"));
    satir_ekle(
        &rollout,
        json!({"timestamp": simdi.ekle_sn(-20).to_iso_z(), "type": "session_meta",
        "payload": {"id": t1, "cwd": "C:\\Kullanici\\GIZLI_CWD", "base_instructions": {"text": "GIZLI_ISTEM"}}}),
    );
    satir_ekle(
        &rollout,
        json!({"timestamp": simdi.ekle_sn(-19).to_iso_z(), "type": "event_msg", "payload": {"type": "task_started"}}),
    );
    satir_ekle(
        &rollout,
        json!({"timestamp": simdi.ekle_sn(-18).to_iso_z(), "type": "event_msg",
        "payload": {"type": "exec_command_begin", "command": ["cargo", "build", "--gizli-bayrak"]}}),
    );
    // Uzun yol öneki (`\\?\`) normalleştirilir.
    let uzun = format!(r"\\?\{}", rollout.display());
    konu_ekle(
        &durum,
        t1,
        Some(&uzun),
        "vscode",
        "user",
        "gpt-6.2-sol",
        "ultra",
        None,
        ms,
        false,
    );

    let t2 = "019b-alt-thread";
    let dogum = json!({"subagent": {"thread_spawn": {"parent_thread_id": t1, "depth": 1,
        "agent_path": "C:\\Kullanici", "agent_nickname": "Euclid", "agent_role": "worker"}}})
    .to_string();
    konu_ekle(
        &durum,
        t2,
        None,
        &dogum,
        "subagent",
        "gpt-6.1-terra",
        "high",
        Some("worker"),
        ms - 1000,
        false,
    );
    tur_ekle(&gecmis, t2, "inProgress", None, sn - 30, None);

    let t3 = "019b-hata-thread";
    konu_ekle(
        &durum,
        t3,
        None,
        "exec",
        "user",
        "gpt-7-nova",
        "xhigh",
        None,
        ms - 2000,
        false,
    );
    tur_ekle(&gecmis, t3, "completed", None, sn - 100, Some(sn - 90));
    tur_ekle(
        &gecmis,
        t3,
        "failed",
        Some(r#"{"message":"GIZLI_YANIT","codexErrorInfo":"usageLimitExceeded"}"#),
        sn - 10,
        Some(sn - 5),
    );

    konu_ekle(
        &durum,
        "019b-arsiv",
        None,
        "exec",
        "user",
        "gpt-6-luna",
        "low",
        None,
        ms,
        true,
    );
    konu_ekle(
        &durum,
        "019b-eski",
        None,
        "exec",
        "user",
        "gpt-6-luna",
        "low",
        None,
        ms - 3 * 3_600_000,
        false,
    );
    // Veritabanındaki yol `auth.json`'a işaret etse de açılmaz.
    let t6 = "019b-yol-thread";
    konu_ekle(
        &durum,
        t6,
        Some(&codex.join("auth.json").display().to_string()),
        "exec",
        "user",
        "gpt-6-astra",
        "medium",
        None,
        ms - 3000,
        false,
    );
    tur_ekle(&gecmis, t6, "completed", None, sn - 8, Some(sn - 4));

    // Başka bir bağlantı okuma işlemi açık tutuyor (WAL; okuyucu kilitlenmez, yazan engellenmez).
    let tutucu = Connection::open(codex.join("state_5.sqlite")).unwrap();
    tutucu
        .execute_batch("BEGIN; SELECT count(*) FROM threads;")
        .unwrap();

    let mut okuyucu = AjanOkuyucu::yeni(Yapilandirma {
        codex_oturum_koku: Some(codex.join("sessions")),
        ..Default::default()
    });
    let anlik = okuyucu.tara(simdi);
    gizlilik_denetle(&anlik, &[t1, t2, t3, t6, "019b-arsiv"]);
    assert_eq!(anlik.kaynaklar["codex"].durum, KaynakDurumu::Izleniyor);
    let k = |id: &str| kimlik_karma(Platform::Codex, id);
    let bul = |id: &str| anlik.ajanlar.iter().find(|a| a.kimlik == k(id));

    let kok_ajan = bul(t1).expect("kök konu");
    assert_eq!(kok_ajan.ad, "Codex masaüstü");
    assert_eq!(kok_ajan.durum, AjanDurumu::Calisiyor);
    assert_eq!(kok_ajan.etkinlik, Some(Etkinlik::Derleme));
    assert_eq!(kok_ajan.efor.as_deref(), Some("ultra"));
    let b = kok_ajan.model_bilgi.as_ref().unwrap();
    assert_eq!(b.gorunen, "GPT-6.2 Sol");
    assert_eq!(b.saglayici.as_deref(), Some("openai"));
    assert_eq!(b.efor.as_deref(), Some("ultra"));

    let alt = bul(t2).expect("alt konu");
    assert_eq!(
        alt.platform,
        Platform::Codex,
        "Codex alt ajanı Codex ajanı olarak görünür"
    );
    assert_eq!(alt.ebeveyn.as_deref(), Some(k(t1).as_str()));
    assert_eq!(alt.derinlik, 1);
    assert!(alt.alt_ajan);
    assert_eq!(alt.rol.as_deref(), Some("worker"));
    assert_eq!(alt.ad, "Euclid");
    assert_eq!(alt.durum, AjanDurumu::Calisiyor);
    assert_eq!(alt.model_bilgi.as_ref().unwrap().gorunen, "GPT-6.1 Terra");
    let oturum = oturum_karma(Platform::Codex, t1);
    assert_eq!(alt.oturum.as_deref(), Some(oturum.as_str()));
    assert_eq!(kok_ajan.oturum.as_deref(), Some(oturum.as_str()));

    let h = bul(t3).expect("hatalı konu");
    assert_eq!(h.durum, AjanDurumu::Hata);
    assert_eq!(h.hata_turu, Some(HataTuru::HizSiniri));
    assert_eq!(h.model_bilgi.as_ref().unwrap().gorunen, "GPT-7 Nova");

    assert!(bul("019b-arsiv").is_none());
    assert!(bul("019b-eski").is_none());
    let y = bul(t6).expect("yolu reddedilen konu yine görünür");
    assert_eq!(y.durum, AjanDurumu::Bitti);
    assert_eq!(y.sayilar.arac, 0, "auth.json okunmadı");

    // Yazan hâlâ yazabiliyor; alt konunun turu biter ve güncelleme zamanı ilerler.
    tutucu.execute_batch("COMMIT;").unwrap();
    gecmis
        .execute(
            "UPDATE thread_turns SET status = 'completed', completed_at = ?1 WHERE thread_id = ?2",
            rusqlite::params![sn + 1, t2],
        )
        .unwrap();
    durum
        .execute(
            "UPDATE threads SET updated_at_ms = ?1 WHERE id = ?2",
            rusqlite::params![ms + 1000, t2],
        )
        .unwrap();
    let anlik = okuyucu.tara(simdi.ekle_sn(2));
    let alt = anlik.ajanlar.iter().find(|a| a.kimlik == k(t2)).unwrap();
    assert_eq!(alt.durum, AjanDurumu::Bitti);

    drop(tutucu);
    drop(durum);
    drop(gecmis);
    let _ = std::fs::remove_dir_all(&kok);
}

// ---------------------------------------------------------------- Antigravity dökümleri

#[test]
fn antigravity_dokumu_model_efor_canlilik_ve_hub_okunmaz() {
    let kok = gecici_kok("agy-dokum");
    let agy = kok.join(".gemini").join("antigravity-cli");
    std::fs::create_dir_all(agy.join("daemon")).unwrap();
    std::fs::write(
        agy.join("daemon").join("hub_51234.json"),
        json!({"pid": 1, "httpsPort": 51234, "csrfToken": "GIZLI_CSRF"}).to_string(),
    )
    .unwrap();
    let simdi = UtcZaman::simdi();
    let db_yolu = agy.join("conversation_summaries.db");
    let db = Connection::open(&db_yolu).unwrap();
    db.pragma_update(None, "journal_mode", "wal").unwrap();
    db.execute_batch(
        "CREATE TABLE conversation_summaries (conversation_id TEXT PRIMARY KEY, title TEXT, preview TEXT,
         step_count INTEGER, last_modified_time TEXT, status TEXT, agent_name TEXT, parent_conversation_id TEXT,
         nesting_depth INTEGER, not_fully_idle INTEGER, killed INTEGER, last_user_input_time TEXT, workspace_uris TEXT);",
    )
    .unwrap();
    let agy_zaman = |z: UtcZaman| z.to_iso_z().replace('T', " ").replace('Z', ".5+00:00");
    let ekle = |id: &str, ebeveyn: &str, derinlik: i64, ad: &str, son: UtcZaman| {
        db.execute(
            "INSERT OR REPLACE INTO conversation_summaries VALUES (?1, 'GIZLI_BASLIK', 'GIZLI_ONIZLEME', 4, ?2,
             'CASCADE_RUN_STATUS_IDLE', ?3, ?4, ?5, 0, 0, ?2, 'file:///C:/Kullanici')",
            rusqlite::params![id, agy_zaman(son), ad, ebeveyn, derinlik],
        )
        .unwrap();
    };
    let c1 = "c1c1c1c1-0000-4000-8000-000000000001";
    let c2 = "c2c2c2c2-0000-4000-8000-000000000002";
    let c3 = "c3c3c3c3-0000-4000-8000-000000000003";
    ekle(c1, "", 0, "", simdi.ekle_sn(-40));
    ekle(c3, c1, 1, "research", simdi.ekle_sn(-35));

    let dokum = |id: &str| {
        agy.join("brain")
            .join(id)
            .join(".system_generated")
            .join("logs")
            .join("transcript.jsonl")
    };
    let z = |sn: i64| simdi.ekle_sn(sn).to_iso_z();
    satir_ekle(
        &dokum(c1),
        json!({"step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "status": "DONE", "created_at": z(-30), "content": "GIZLI_ISTEM"}),
    );
    satir_ekle(
        &dokum(c1),
        json!({"step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": z(-20),
        "model": "gemini-4-neon-xhigh", "thinking": "GIZLI_DUSUNCE",
        "tool_calls": [{"name": "read_file", "args": {"Path": "C:\\Kullanici\\GIZLI_CWD\\a.rs"}}]}),
    );
    satir_ekle(
        &dokum(c1),
        json!({"step_index": 2, "source": "MODEL", "type": "GENERIC", "status": "RUNNING", "created_at": z(-19), "content": "GIZLI_YANIT"}),
    );
    // c2 yalnız dökümde, tur kapanmış.
    satir_ekle(
        &dokum(c2),
        json!({"step_index": 0, "type": "USER_INPUT", "status": "DONE", "created_at": z(-25), "content": "GIZLI_ISTEM"}),
    );
    satir_ekle(
        &dokum(c2),
        json!({"step_index": 1, "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": z(-24),
        "model": "gemini-5-zircon-high", "content": "GIZLI_YANIT"}),
    );
    // c3 (alt konuşma) dökümünde Claude modeli.
    satir_ekle(
        &dokum(c3),
        json!({"step_index": 0, "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": z(-33),
        "model": "claude-opus-5-5-high", "tool_calls": [{"name": "search_web", "args": {"query": "GIZLI_ISTEM"}}]}),
    );

    let mut okuyucu = AjanOkuyucu::yeni(Yapilandirma {
        agy_ozet_db: vec![db_yolu.clone()],
        ..Default::default()
    });
    let anlik = okuyucu.tara(simdi);
    gizlilik_denetle(&anlik, &[c1, c2, c3]);
    let k = |id: &str| kimlik_karma(Platform::Antigravity, id);
    let bul = |a: &AjanAnlik, id: &str| a.ajanlar.iter().find(|x| x.kimlik == k(id)).cloned();

    let a1 = bul(&anlik, c1).expect("c1");
    assert_eq!(a1.durum, AjanDurumu::Calisiyor, "döküm az önce yazıldı");
    assert_eq!(a1.etkinlik, Some(Etkinlik::Okuma));
    assert_eq!(a1.efor.as_deref(), Some("xhigh"));
    let b = a1.model_bilgi.as_ref().unwrap();
    assert_eq!(b.gorunen, "Gemini 4 Neon");
    assert_eq!(b.saglayici.as_deref(), Some("google"));
    assert_eq!(
        a1.sayilar.adim,
        Some(4),
        "veritabanındaki adım sayısı korunur"
    );

    let a2 = bul(&anlik, c2).expect("yalnız dökümdeki c2");
    assert_eq!(a2.durum, AjanDurumu::Bitti);
    assert_eq!(a2.model_bilgi.as_ref().unwrap().gorunen, "Gemini 5 Zircon");

    let a3 = bul(&anlik, c3).expect("c3");
    assert_eq!(a3.ebeveyn.as_deref(), Some(k(c1).as_str()));
    assert!(a3.alt_ajan);
    assert_eq!(a3.rol.as_deref(), Some("research"));
    assert_eq!(a3.etkinlik, Some(Etkinlik::Web));
    assert_eq!(a3.efor.as_deref(), Some("high"));
    assert_eq!(a3.model_bilgi.as_ref().unwrap().gorunen, "Claude Opus 5.5");
    assert_eq!(
        a3.oturum, a1.oturum,
        "alt konuşma kök konuşmanın oturumunda"
    );

    // 90 sn büyüme yok; veritabanı daha eski → döküm durumu sürer (askı kuralı yayında).
    let anlik = okuyucu.tara(simdi.ekle_sn(90));
    assert_eq!(bul(&anlik, c1).unwrap().durum, AjanDurumu::Calisiyor);
    // Veritabanı son adımdan sonra boşta yazıldı → bitti.
    ekle(c1, "", 0, "", simdi.ekle_sn(95));
    let anlik = okuyucu.tara(simdi.ekle_sn(96));
    assert_eq!(bul(&anlik, c1).unwrap().durum, AjanDurumu::Bitti);
    // Döküm yeniden büyür (yeni istem) → çalışıyor.
    satir_ekle(
        &dokum(c1),
        json!({"step_index": 3, "type": "USER_INPUT", "status": "DONE", "created_at": z(97), "content": "GIZLI_ISTEM"}),
    );
    let anlik = okuyucu.tara(simdi.ekle_sn(98));
    gizlilik_denetle(&anlik, &[c1, c2, c3]);
    assert_eq!(bul(&anlik, c1).unwrap().durum, AjanDurumu::Calisiyor);

    drop(db);
    let _ = std::fs::remove_dir_all(&kok);
}
