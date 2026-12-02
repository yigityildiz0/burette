//! Model adı eşleme: günlükteki ham adı fiyat tablosu anahtarına çevirir.
//!
//! Sürüm/tarih son ekleri ve sağlayıcı önekleri atılır (`claude-opus-5-5-20261101`,
//! `us.anthropic.claude-sonnet-5-5-v1:0`, `claude-opus-5-5[1m]`, `openai/gpt-6.2-sol`). Fiyat
//! aranırken tabloda tam karşılık yoksa yalnız fiyatı değiştirmeyen bilinen son ekler budanır
//! (`gpt-5.5-codex` → `gpt-5.5`); bilinmeyen ad bilinmeyen kalır, fiyat uydurulmaz.

/// Fiyat aranırken budanabilen son ekler (tabloda tam karşılık yoksa).
const BUDANABILIR_EKLER: &[&str] = &["codex", "latest", "preview", "chat", "max"];

/// Ham model adını kararlı anahtara çevirir. Boş ve gerçek olmayan adlarda (`<synthetic>`) `None`.
pub fn model_anahtari(ham: &str) -> Option<String> {
    let mut s = ham.trim().to_ascii_lowercase();
    if s.is_empty() || s.starts_with('<') {
        return None;
    }
    if let Some(i) = s.rfind('/') {
        s.drain(..=i);
    }
    if let Some(i) = s.find("anthropic.") {
        s.drain(..i + "anthropic.".len());
    }
    for ayirac in ['[', '@', ':'] {
        if let Some(i) = s.find(ayirac) {
            s.truncate(i);
        }
    }
    loop {
        let once = s.len();
        tarih_ve_surum_eki_sil(&mut s);
        if s.len() == once {
            break;
        }
    }
    let s = s.trim_matches(|c: char| c == '-' || c == '.' || c.is_whitespace());
    if s.is_empty() || !s.bytes().any(|b| b.is_ascii_alphabetic()) {
        None
    } else {
        Some(s.to_string())
    }
}

/// Sondaki `-YYYYMMDD`, `-YYYY-MM-DD` ya da `-vN` ekini siler.
fn tarih_ve_surum_eki_sil(s: &mut String) {
    let b = s.as_bytes();
    let n = b.len();
    // -YYYY-MM-DD
    if n > 11
        && b[n - 11] == b'-'
        && b[n - 6] == b'-'
        && b[n - 3] == b'-'
        && rakam_mi(&b[n - 10..n - 6])
        && rakam_mi(&b[n - 5..n - 3])
        && rakam_mi(&b[n - 2..])
    {
        s.truncate(n - 11);
        return;
    }
    // -YYYYMMDD
    if n > 9 && b[n - 9] == b'-' && rakam_mi(&b[n - 8..]) {
        s.truncate(n - 9);
        return;
    }
    // -vN
    if let Some(i) = s.rfind("-v")
        && i + 2 < n
        && rakam_mi(&b[i + 2..])
    {
        s.truncate(i);
    }
}

fn rakam_mi(b: &[u8]) -> bool {
    !b.is_empty() && b.iter().all(u8::is_ascii_digit)
}

/// Fiyat tablosunda sırayla denenecek anahtarlar: önce kendisi, sonra Claude'da noktalı sürüm
/// tireye çevrilmiş hâli, sonra budanabilir son ekler atılmış hâlleri.
pub(crate) fn aday_anahtarlar(anahtar: &str) -> Vec<String> {
    let mut adaylar = vec![anahtar.to_string()];
    let mut temel = anahtar.to_string();
    if temel.starts_with("claude") && temel.contains('.') {
        temel = temel.replace('.', "-");
        adaylar.push(temel.clone());
    }
    while let Some((bas, son)) = temel.rsplit_once('-') {
        if !BUDANABILIR_EKLER.contains(&son) {
            break;
        }
        temel = bas.to_string();
        adaylar.push(temel.clone());
    }
    adaylar
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tarih_surum_ve_onekler_atilir() {
        let a = |s: &str| model_anahtari(s);
        assert_eq!(
            a("claude-opus-5-5-20261101").as_deref(),
            Some("claude-opus-5-5")
        );
        assert_eq!(
            a(" Claude-Sonnet-5-5 ").as_deref(),
            Some("claude-sonnet-5-5")
        );
        assert_eq!(
            a("us.anthropic.claude-sonnet-5-5-v1:0").as_deref(),
            Some("claude-sonnet-5-5")
        );
        assert_eq!(
            a("claude-opus-4-5@20251101").as_deref(),
            Some("claude-opus-4-5")
        );
        assert_eq!(a("claude-opus-5-5[1m]").as_deref(), Some("claude-opus-5-5"));
        assert_eq!(a("openai/gpt-6.2-sol").as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(a("gpt-6.2-sol-2026-10-01").as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(a("gpt-5").as_deref(), Some("gpt-5"));
        assert_eq!(a("gpt-5.5-codex").as_deref(), Some("gpt-5.5-codex"));
        assert_eq!(a("<synthetic>"), None);
        assert_eq!(a("   "), None);
        assert_eq!(a("20261101"), None);
    }

    #[test]
    fn aday_anahtarlar_son_ekleri_budar() {
        assert_eq!(
            aday_anahtarlar("gpt-5.1-codex-max"),
            vec!["gpt-5.1-codex-max", "gpt-5.1-codex", "gpt-5.1"]
        );
        assert_eq!(
            aday_anahtarlar("claude-opus-5.5"),
            vec!["claude-opus-5.5", "claude-opus-5-5"]
        );
        assert_eq!(aday_anahtarlar("gpt-5-mini"), vec!["gpt-5-mini"]);
    }
}
