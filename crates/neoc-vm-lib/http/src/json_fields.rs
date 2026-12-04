use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;

use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

pub(super) fn parse(bytes: &[u8], fields: &[String]) -> serde_json::Result<Map<String, Value>> {
    let fields = Fields(fields.iter().map(String::as_str).collect());
    let mut parser = serde_json::Deserializer::from_slice(bytes);
    let selected = fields.deserialize(&mut parser)?;
    parser.end()?;
    Ok(selected)
}

#[derive(Deserialize)]
struct Key<'a>(#[serde(borrow)] Cow<'a, str>);

struct Fields<'a>(HashSet<&'a str>);

impl<'de> DeserializeSeed<'de> for Fields<'_> {
    type Value = Map<String, Value>;

    fn deserialize<D: Deserializer<'de>>(self, parser: D) -> Result<Self::Value, D::Error> {
        parser.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Fields<'_> {
    type Value = Map<String, Value>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Self::Value, A::Error> {
        let mut selected = Map::new();
        while let Some(Key(key)) = entries.next_key()? {
            if self.0.contains(key.as_ref()) {
                // Inserting again preserves serde_json's last value for a duplicate key.
                selected.insert(key.into_owned(), entries.next_value()?);
            } else {
                entries.next_value::<Discard>()?;
            }
        }
        Ok(selected)
    }
}

// Use the normal JSON parser for skipped values too. IgnoredAny takes a separate
// serde_json path that accepts some invalid strings and over-limit numbers or depth.
struct Discard;

impl<'de> Deserialize<'de> for Discard {
    fn deserialize<D: Deserializer<'de>>(parser: D) -> Result<Self, D::Error> {
        parser.deserialize_any(Self)
    }
}

impl<'de> Visitor<'de> for Discard {
    type Value = Self;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a valid JSON value")
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_f64<E>(self, _: f64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_str<E>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Self, A::Error> {
        while items.next_element::<Self>()?.is_some() {}
        Ok(self)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Self, A::Error> {
        while entries.next_entry::<Key<'_>, Self>()?.is_some() {}
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn discarded_values_keep_the_full_parser_validation() {
        let fields = ["id".into()];
        for bad in [
            r#"{"id":1,"discard":1e400}"#.to_owned(),
            r#"{"id":1,"discard":"\ud800"}"#.to_owned(),
            r#"{"id":1,"discard":{}} trailing"#.to_owned(),
            format!("{{\"id\":1,\"discard\":{}null{}}}", "[".repeat(128), "]".repeat(128)),
        ] {
            assert!(serde_json::from_str::<serde_json::Value>(&bad).is_err());
            assert!(parse(bad.as_bytes(), &fields).is_err());
        }
        assert!(parse(b"{\"id\":1,\"discard\":\"\xff\"}", &fields).is_err());
        let parsed = parse(br#"{"i\u0064":7,"discard":[true,null,2.2,"text",{"key":-1}]}"#, &fields).unwrap();
        assert_eq!(parsed, serde_json::from_str(r#"{"id":7}"#).unwrap());
    }
}
