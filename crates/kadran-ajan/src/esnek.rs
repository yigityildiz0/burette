//! Alan beyaz listesiyle okuma için hoşgörülü serde yardımcıları.
//!
//! Platform dosyalarında aynı alan bazen nesne, bazen metin ya da dizi olabilir (ör. Claude
//! `message.content` metin ya da blok dizisi, `toolUseResult` nesne ya da metin). `serde_json::Value`
//! ya da `#[serde(untagged)]` tüm alt ağacı belleğe kopyalardı (dev araç çıktıları); bu türler
//! yalnız bildirilen alanları alır, gerisini [`IgnoredAny`] ile kopyalamadan atlar.

use std::fmt;
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{self, Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

/// Değer nesneyse `T` olarak okunur; metin, sayı, dizi ya da `null` ise `None` (hata değil).
#[derive(Debug, Default)]
pub struct EsnekNesne<T>(pub Option<T>);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for EsnekNesne<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Z<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Z<T> {
            type Value = EsnekNesne<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("herhangi bir JSON değeri")
            }
            fn visit_map<A: MapAccess<'de>>(self, m: A) -> Result<Self::Value, A::Error> {
                // `T`'nin alanları da hoşgörülü türlerdir; yine de hata olursa ayrıştırıcı durumu
                // tutarsız kalmasın diye yutulmaz (yalnız o satır atlanır).
                T::deserialize(MapAccessDeserializer::new(m)).map(|t| EsnekNesne(Some(t)))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<Self::Value, A::Error> {
                while s.next_element::<IgnoredAny>()?.is_some() {}
                Ok(EsnekNesne(None))
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
                Ok(EsnekNesne(None))
            }
            fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self::Value, E> {
                Ok(EsnekNesne(None))
            }
            fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self::Value, E> {
                Ok(EsnekNesne(None))
            }
            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(EsnekNesne(None))
            }
            fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
                Ok(EsnekNesne(None))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(EsnekNesne(None))
            }
            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(EsnekNesne(None))
            }
            fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
                d.deserialize_any(self)
            }
        }
        d.deserialize_any(Z(PhantomData))
    }
}

/// Değer diziyse nesne öğeleri `T` olarak okunur (nesne olmayan öğe atlanır); metin ya da başka
/// türse boş dizi.
#[derive(Debug)]
pub struct EsnekDizi<T>(pub Vec<T>);

impl<T> Default for EsnekDizi<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for EsnekDizi<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Z<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Z<T> {
            type Value = EsnekDizi<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("herhangi bir JSON değeri")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<Self::Value, A::Error> {
                let mut v = Vec::new();
                while let Some(EsnekNesne(o)) = s.next_element::<EsnekNesne<T>>()? {
                    if let Some(o) = o {
                        v.push(o);
                    }
                    if v.len() > 4096 {
                        // Aşırı uzun blok dizisinin kalanı yalnız atlanır.
                        while s.next_element::<IgnoredAny>()?.is_some() {}
                        break;
                    }
                }
                Ok(EsnekDizi(v))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
                while m.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(EsnekDizi(Vec::new()))
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
                Ok(EsnekDizi(Vec::new()))
            }
            fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self::Value, E> {
                Ok(EsnekDizi(Vec::new()))
            }
            fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self::Value, E> {
                Ok(EsnekDizi(Vec::new()))
            }
            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(EsnekDizi(Vec::new()))
            }
            fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
                Ok(EsnekDizi(Vec::new()))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(EsnekDizi(Vec::new()))
            }
            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(EsnekDizi(Vec::new()))
            }
            fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
                d.deserialize_any(self)
            }
        }
        d.deserialize_any(Z(PhantomData))
    }
}

/// Kısa metin (en çok [`EsnekMetin::AZAMI`] karakter, fazlası kesilir); metin değilse `None`.
/// Yalnız bellekte sınıflama için (hata kodu, araç adı) kullanılır.
#[derive(Debug, Default, Clone)]
pub struct EsnekMetin(pub Option<String>);

impl EsnekMetin {
    pub const AZAMI: usize = 512;

    pub fn as_deref(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl<'de> Deserialize<'de> for EsnekMetin {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Z;
        impl<'de> Visitor<'de> for Z {
            type Value = EsnekMetin;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("herhangi bir JSON değeri")
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<Self::Value, E> {
                Ok(EsnekMetin(Some(
                    s.chars().take(EsnekMetin::AZAMI).collect(),
                )))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
                while m.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(EsnekMetin(None))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<Self::Value, A::Error> {
                while s.next_element::<IgnoredAny>()?.is_some() {}
                Ok(EsnekMetin(None))
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
                Ok(EsnekMetin(None))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
                Ok(EsnekMetin(Some(v.to_string())))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
                Ok(EsnekMetin(Some(v.to_string())))
            }
            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(EsnekMetin(None))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(EsnekMetin(None))
            }
            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(EsnekMetin(None))
            }
            fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
                d.deserialize_any(self)
            }
        }
        d.deserialize_any(Z)
    }
}

/// Bool ya da `"true"`/`1` gibi değer; başka türde `None`.
#[derive(Debug, Default, Clone, Copy)]
pub struct EsnekBool(pub Option<bool>);

impl<'de> Deserialize<'de> for EsnekBool {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let m = EsnekMetinVeBool::deserialize(d)?;
        Ok(EsnekBool(m.0))
    }
}

struct EsnekMetinVeBool(Option<bool>);

impl<'de> Deserialize<'de> for EsnekMetinVeBool {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Z;
        impl<'de> Visitor<'de> for Z {
            type Value = EsnekMetinVeBool;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("herhangi bir JSON değeri")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Self::Value, E> {
                Ok(EsnekMetinVeBool(Some(v)))
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<Self::Value, E> {
                Ok(EsnekMetinVeBool(match s.trim() {
                    "true" | "1" => Some(true),
                    "false" | "0" => Some(false),
                    _ => None,
                }))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
                Ok(EsnekMetinVeBool(Some(v != 0)))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
                Ok(EsnekMetinVeBool(Some(v != 0)))
            }
            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(EsnekMetinVeBool(None))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
                while m.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(EsnekMetinVeBool(None))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<Self::Value, A::Error> {
                while s.next_element::<IgnoredAny>()?.is_some() {}
                Ok(EsnekMetinVeBool(None))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(EsnekMetinVeBool(None))
            }
            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(EsnekMetinVeBool(None))
            }
            fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
                d.deserialize_any(self)
            }
        }
        d.deserialize_any(Z)
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Debug, Default, Deserialize)]
    #[serde(default)]
    struct Blok {
        #[serde(rename = "type")]
        tur: EsnekMetin,
        is_error: EsnekBool,
    }

    #[derive(Debug, Default, Deserialize)]
    #[serde(default)]
    struct Kap {
        icerik: EsnekDizi<Blok>,
        nesne: EsnekNesne<Blok>,
    }

    #[test]
    fn metin_dizi_nesne_karisik_satiri_dusurmez() {
        let k: Kap = serde_json::from_str(r#"{"icerik":"düz metin","nesne":"metin"}"#).unwrap();
        assert!(k.icerik.0.is_empty() && k.nesne.0.is_none());
        let k: Kap = serde_json::from_str(
            r#"{"icerik":[{"type":"tool_result","is_error":true,"content":[{"text":"GIZLI"}]},"x",3,{"type":5}],
               "nesne":{"type":"a","is_error":"true","fazla":{"derin":[1,2]}}}"#,
        )
        .unwrap();
        assert_eq!(k.icerik.0.len(), 2);
        assert_eq!(k.icerik.0[0].tur.as_deref(), Some("tool_result"));
        assert_eq!(k.icerik.0[0].is_error.0, Some(true));
        assert_eq!(k.icerik.0[1].tur.as_deref(), Some("5"));
        assert_eq!(k.nesne.0.unwrap().is_error.0, Some(true));
        let k: Kap = serde_json::from_str(r#"{"icerik":null,"nesne":null}"#).unwrap();
        assert!(k.icerik.0.is_empty() && k.nesne.0.is_none());
    }

    #[test]
    fn uzun_metin_kesilir() {
        let s = format!("\"{}\"", "a".repeat(10_000));
        let m: EsnekMetin = serde_json::from_str(&s).unwrap();
        assert_eq!(m.0.unwrap().len(), EsnekMetin::AZAMI);
    }
}
