//! Token sayaçları, platform ve fiyat katmanı bayrakları.

use serde::{Deserialize, Serialize};

/// Günlük kaynağı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    /// Claude Code (`~/.claude/projects/**.jsonl`).
    Claude,
    /// OpenAI Codex (`~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`).
    Codex,
}

impl Platform {
    pub const HEPSI: [Platform; 2] = [Platform::Claude, Platform::Codex];

    /// Kalıcı durumdaki tamsayı kodu.
    pub(crate) fn kod(self) -> i64 {
        match self {
            Self::Claude => 0,
            Self::Codex => 1,
        }
    }

    pub(crate) fn koddan(kod: i64) -> Option<Self> {
        match kod {
            0 => Some(Self::Claude),
            1 => Some(Self::Codex),
            _ => None,
        }
    }

    pub(crate) fn indeks(self) -> usize {
        self.kod() as usize
    }

    /// JSON anahtarı (`claude`, `codex`).
    pub fn ad(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }
}

/// Fiyat katmanı bayrakları (kova anahtarının parçası).
pub(crate) mod katman {
    /// İstem uzun bağlam eşiğini aştı (ör. Haiku 5.5 > 100K, OpenAI > 272K).
    pub const UZUN: u8 = 1;
    /// Hızlı mod (`usage.speed == "fast"`).
    pub const HIZLI: u8 = 2;
    /// Yalnız ABD çıkarımı (`usage.inference_geo == "us"`).
    pub const ABD: u8 = 4;
}

/// Bir kovadaki (ya da tek istekteki) token sayıları. Alanlar birbirini kapsamaz:
/// `giris` önbelleksiz giriştir; `akil` (akıl yürütme) `cikti`nın alt kümesidir, toplama girmez.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Sayac {
    pub giris: u64,
    pub cikti: u64,
    pub yazma_5dk: u64,
    pub yazma_1sa: u64,
    pub okuma: u64,
    pub akil: u64,
    pub istek: u64,
    pub arama: u64,
}

impl Sayac {
    /// Toplam token: önbelleksiz giriş + önbellek yazma + önbellek okuma + çıktı.
    pub fn token(&self) -> u64 {
        self.giris
            .saturating_add(self.cikti)
            .saturating_add(self.yazma_5dk)
            .saturating_add(self.yazma_1sa)
            .saturating_add(self.okuma)
    }

    pub fn ekle(&mut self, o: &Sayac) {
        self.giris = self.giris.saturating_add(o.giris);
        self.cikti = self.cikti.saturating_add(o.cikti);
        self.yazma_5dk = self.yazma_5dk.saturating_add(o.yazma_5dk);
        self.yazma_1sa = self.yazma_1sa.saturating_add(o.yazma_1sa);
        self.okuma = self.okuma.saturating_add(o.okuma);
        self.akil = self.akil.saturating_add(o.akil);
        self.istek = self.istek.saturating_add(o.istek);
        self.arama = self.arama.saturating_add(o.arama);
    }

    pub fn bos_mu(&self) -> bool {
        self.token() == 0 && self.arama == 0
    }
}

/// FNV-1a 64 bit: sürümler arası kararlı (yol ve ileti anahtarı karması için). Parçalar arasına
/// ayraç girer (`"ab"+"c"` ile `"a"+"bc"` farklıdır).
pub(crate) fn karma(parcalar: &[&[u8]]) -> u64 {
    const TABAN: u64 = 0xcbf2_9ce4_8422_2325;
    const CARPAN: u64 = 0x0000_0100_0000_01b3;
    let mut h = TABAN;
    for p in parcalar {
        for b in *p {
            h ^= u64::from(*b);
            h = h.wrapping_mul(CARPAN);
        }
        h ^= 0xff;
        h = h.wrapping_mul(CARPAN);
    }
    h
}

/// RFC 3339 zaman damgasını Unix saniyesine çevirir.
pub(crate) fn zaman_sn(metin: &str) -> Option<i64> {
    time::OffsetDateTime::parse(metin, &time::format_description::well_known::Rfc3339)
        .ok()
        .map(|z| z.unix_timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn karma_ayracli_ve_kararli() {
        assert_ne!(karma(&[b"ab", b"c"]), karma(&[b"a", b"bc"]));
        assert_eq!(karma(&[b"x"]), karma(&[b"x"]));
        // Sürümler arası kararlılık: değer değişirse kalıcı durum geçersizleşir.
        assert_eq!(karma(&[]), 0xcbf2_9ce4_8422_2325);
    }

    #[test]
    fn zaman_ayrisir() {
        assert_eq!(zaman_sn("1970-01-01T00:01:00Z"), Some(60));
        assert_eq!(
            zaman_sn("2026-12-01T10:00:00.123+03:00"),
            Some(1_796_108_400)
        );
        assert_eq!(zaman_sn("bozuk"), None);
    }
}
