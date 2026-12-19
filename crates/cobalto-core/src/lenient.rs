//! Deserializzatori "tolleranti" per i dati che arrivano da PowerShell/CIM.
//!
//! PowerShell serializza in JSON in modo poco prevedibile: un numero può diventare
//! stringa, un array di un solo elemento diventa un oggetto, un valore mancante diventa
//! `null`. Un singolo campo inatteso non deve far fallire l'intera sezione di inventario,
//! quindi ogni campo "sporco" usa uno di questi moduli con `#[serde(default, with = "...")]`.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// Stringa: accetta null / numeri / bool e li converte in testo.
pub mod ls {
    use super::*;
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
        let v = Value::deserialize(d)?;
        Ok(match v {
            Value::Null => String::new(),
            Value::String(s) => s.trim().to_string(),
            other => other.to_string(),
        })
    }
    pub fn serialize<S: Serializer>(v: &str, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(v)
    }
}

pub fn value_to_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse::<f64>().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

/// Option<f64> da numero o stringa numerica.
pub mod lf {
    use super::*;
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
        let v = Value::deserialize(d)?;
        Ok(value_to_f64(&v).filter(|x| x.is_finite()))
    }
    pub fn serialize<S: Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(x) => s.serialize_f64(*x),
            None => s.serialize_none(),
        }
    }
}

/// Option<u64> da numero o stringa numerica (i negativi diventano None).
pub mod lu {
    use super::*;
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
        let v = Value::deserialize(d)?;
        Ok(value_to_f64(&v).filter(|x| x.is_finite() && *x >= 0.0).map(|x| x as u64))
    }
    pub fn serialize<S: Serializer>(v: &Option<u64>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(x) => s.serialize_u64(*x),
            None => s.serialize_none(),
        }
    }
}

/// Option<i64> (usato per timestamp in ms).
pub mod li {
    use super::*;
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
        let v = Value::deserialize(d)?;
        Ok(value_to_f64(&v).filter(|x| x.is_finite()).map(|x| x as i64))
    }
    pub fn serialize<S: Serializer>(v: &Option<i64>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(x) => s.serialize_i64(*x),
            None => s.serialize_none(),
        }
    }
}

/// Option<bool>: accetta bool, 0/1, "True"/"False".
pub mod lb {
    use super::*;
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
        let v = Value::deserialize(d)?;
        Ok(match v {
            Value::Bool(b) => Some(b),
            Value::Number(n) => n.as_f64().map(|x| x != 0.0),
            Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "si" | "sì" => Some(true),
                "false" | "0" | "no" => Some(false),
                _ => None,
            },
            _ => None,
        })
    }
    pub fn serialize<S: Serializer>(v: &Option<bool>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(x) => s.serialize_bool(*x),
            None => s.serialize_none(),
        }
    }
}

/// Vec<T>: accetta null (vuoto), un oggetto singolo (vettore di uno) oppure un array.
/// Gli elementi non interpretabili vengono scartati invece di far fallire tutto.
pub mod lv {
    use super::*;
    pub fn deserialize<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: DeserializeOwned,
    {
        let v = Value::deserialize(d)?;
        Ok(match v {
            Value::Null => Vec::new(),
            Value::Array(a) => a.into_iter().filter_map(|x| serde_json::from_value(x).ok()).collect(),
            other => serde_json::from_value(other).map(|x| vec![x]).unwrap_or_default(),
        })
    }
    pub fn serialize<S, T>(v: &[T], s: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
        T: Serialize,
    {
        v.serialize(s)
    }
}

/// Interpreta un intero JSON arbitrario come Option<f64> (helper per parsing manuale).
pub fn get_f64(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(value_to_f64)
}

pub fn get_str(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| match x {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize, Default, Debug)]
    #[serde(default)]
    struct T {
        #[serde(with = "ls")]
        name: String,
        #[serde(with = "lf")]
        x: Option<f64>,
        #[serde(with = "lb")]
        flag: Option<bool>,
        #[serde(with = "lv")]
        items: Vec<u32>,
    }

    #[test]
    fn tolerates_null_string_number_and_single_object() {
        let t: T = serde_json::from_str(r#"{"name":null,"x":"12,5","flag":"True","items":7}"#).unwrap();
        assert_eq!(t.name, "");
        assert_eq!(t.x, Some(12.5));
        assert_eq!(t.flag, Some(true));
        assert_eq!(t.items, vec![7]);
        let t: T = serde_json::from_str(r#"{"name":42,"items":[1,"x",3]}"#).unwrap();
        assert_eq!(t.name, "42");
        assert_eq!(t.items, vec![1, 3]);
        let t: T = serde_json::from_str("{}").unwrap();
        assert!(t.x.is_none() && t.items.is_empty());
    }
}
