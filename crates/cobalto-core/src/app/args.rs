//! Lettura tipizzata degli argomenti dei comandi: ogni comando dichiara una `struct` con ciò che accetta, e un nome mancante
//! o un tipo sbagliato vengono rifiutati qui, con un messaggio chiaro, invece di diventare un valore predefinito in silenzio.

use anyhow::{anyhow, Result};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

/// `null` vale come «non indicato». I campi in più sono ammessi (per esempio `device_id`, controllato a parte).
pub(super) fn args<T: DeserializeOwned>(a: &Value) -> Result<T> {
    let given: Map<String, Value> = match a {
        Value::Object(m) => m.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), v.clone())).collect(),
        Value::Null => Map::new(),
        _ => return Err(anyhow!("Parametri non validi: atteso un oggetto.")),
    };
    serde_json::from_value(Value::Object(given)).map_err(|e| {
        let text = e.to_string();
        match text.strip_prefix("missing field `").and_then(|r| r.split('`').next()) {
            Some(name) => anyhow!("Parametro mancante: {name}"),
            None => anyhow!("Parametri non validi: {text}"),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use serde_json::json;

    #[derive(Deserialize)]
    struct A {
        id: String,
        #[serde(default)]
        confirmed: bool,
        limit: Option<u64>,
    }

    #[test]
    fn missing_null_and_wrong_values() {
        let a: A = args(&json!({ "id": "x", "limit": null, "confirmed": null, "device_id": "altro" })).unwrap();
        assert_eq!((a.id.as_str(), a.confirmed, a.limit), ("x", false, None));
        let err = |v: Value| args::<A>(&v).err().unwrap().to_string();
        assert_eq!(err(json!({})), "Parametro mancante: id");
        assert_eq!(err(json!({ "id": null })), "Parametro mancante: id");
        assert!(err(json!({ "id": "x", "confirmed": "sì" })).contains("non validi"));
        assert!(err(json!({ "id": "x", "limit": -1 })).contains("non validi"));
        assert!(err(json!([1])).contains("oggetto"));
    }
}
