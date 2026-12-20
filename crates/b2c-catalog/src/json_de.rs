//! A `serde` deserializer over `b2c-model`'s parsed JSON ([`Json`]), with
//! which the built-in catalog is read from the JSON the build script makes of
//! its TOML files (`build.rs`). It gives the schema's `Deserialize` impls the
//! values the TOML deserializer gives them for the same file: a string, an
//! integer, a float, a boolean, an array or a table; a table with one key is
//! also an enum's variant with its content, as in TOML. TOML has no null, so
//! the build script writes none.
//!
//! The WebAssembly core thus carries no TOML parser (ADR-0003's size budget);
//! the catalog tests still read the TOML files with the `toml` crate and
//! check that both give the same catalog.

use std::fmt;

use b2c_model::Json;
use serde::de::{self, DeserializeSeed, Deserializer, IntoDeserializer, Visitor};
use serde::forward_to_deserialize_any;

/// Why a value does not fit the schema.
#[derive(Debug)]
pub(crate) struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl de::Error for Error {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

/// Deserializes `T` from a parsed JSON value.
pub(crate) fn from_json<'de, T: de::Deserialize<'de>>(value: &'de Json) -> Result<T, Error> {
    T::deserialize(Value(value))
}

/// A JSON value as a deserializer.
#[derive(Clone, Copy)]
struct Value<'de>(&'de Json);

impl<'de> Deserializer<'de> for Value<'de> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.0 {
            Json::Null => visitor.visit_unit(),
            Json::Bool(flag) => visitor.visit_bool(*flag),
            Json::Number(number) => {
                if let Some(integer) = number.as_i64() {
                    visitor.visit_i64(integer)
                } else if let Some(integer) = number.as_u64() {
                    visitor.visit_u64(integer)
                } else {
                    visitor.visit_f64(number.as_f64().unwrap_or(f64::NAN))
                }
            }
            Json::String(text) => visitor.visit_borrowed_str(text),
            Json::Array(items) => visitor.visit_seq(Seq(items.iter())),
            Json::Object(entries) => visitor.visit_map(Map {
                entries: entries.iter(),
                value: None,
            }),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.0 {
            Json::Null => visitor.visit_none(),
            _ => visitor.visit_some(self),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        match self.0 {
            Json::String(text) => visitor.visit_enum(text.as_ref().into_deserializer()),
            Json::Object(entries) => match entries.as_ref() {
                [(variant, content)] => visitor.visit_enum(Enum { variant, content }),
                _ => Err(de::Error::invalid_length(entries.len(), &"a table with one key")),
            },
            _ => Err(de::Error::invalid_type(
                unexpected(self.0),
                &"a string or a table",
            )),
        }
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit
        unit_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

/// What a value is, for `invalid_type` messages.
fn unexpected(value: &Json) -> de::Unexpected<'_> {
    match value {
        Json::Null => de::Unexpected::Unit,
        Json::Bool(flag) => de::Unexpected::Bool(*flag),
        Json::Number(_) => de::Unexpected::Other("a number"),
        Json::String(text) => de::Unexpected::Str(text),
        Json::Array(_) => de::Unexpected::Seq,
        Json::Object(_) => de::Unexpected::Map,
    }
}

struct Seq<'de>(std::slice::Iter<'de, Json>);

impl<'de> de::SeqAccess<'de> for Seq<'de> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, Error> {
        self.0
            .next()
            .map(|item| seed.deserialize(Value(item)))
            .transpose()
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.0.len())
    }
}

struct Map<'de> {
    entries: std::slice::Iter<'de, (Box<str>, Json)>,
    value: Option<&'de Json>,
}

impl<'de> de::MapAccess<'de> for Map<'de> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Error> {
        let Some((key, value)) = self.entries.next() else {
            return Ok(None);
        };
        self.value = Some(value);
        seed.deserialize(de::value::BorrowedStrDeserializer::new(key))
            .map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        match self.value.take() {
            Some(value) => seed.deserialize(Value(value)),
            None => Err(de::Error::custom("a value without its key")),
        }
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.entries.len())
    }
}

struct Enum<'de> {
    variant: &'de str,
    content: &'de Json,
}

impl<'de> de::EnumAccess<'de> for Enum<'de> {
    type Error = Error;
    type Variant = Value<'de>;

    fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, Value<'de>), Error> {
        let variant = seed.deserialize(de::value::BorrowedStrDeserializer::new(self.variant))?;
        Ok((variant, Value(self.content)))
    }
}

impl<'de> de::VariantAccess<'de> for Value<'de> {
    type Error = Error;

    fn unit_variant(self) -> Result<(), Error> {
        de::Deserialize::deserialize(self)
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Error> {
        seed.deserialize(self)
    }

    fn tuple_variant<V: Visitor<'de>>(self, _len: usize, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_seq(visitor)
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.deserialize_map(visitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{CatalogFile, FieldDefault, Requires, Shape};

    fn read<T: de::DeserializeOwned>(json: &str) -> Result<T, Error> {
        from_json(&b2c_model::parse_json(json).map_err(|_| Error(String::from("not JSON")))?)
    }

    /// The schema's rules hold as with TOML: unknown keys and wrong types
    /// are refused, a unit variant is its string, an untagged value takes
    /// its first fitting form and integers fit only their range.
    #[test]
    fn the_schema_reads_as_from_toml() {
        assert!(read::<CatalogFile>(r#"{"block": [], "extra": 1}"#).is_err());
        assert!(read::<CatalogFile>(r#"{"block": {}}"#).is_err());
        assert_eq!(read::<CatalogFile>("{}").ok(), toml::from_str("").ok());
        assert_eq!(read::<Shape>(r#""reporter""#).ok(), Some(Shape::Reporter));
        assert!(read::<Shape>(r#""sideways""#).is_err());
        assert_eq!(read::<FieldDefault>("true").ok(), Some(FieldDefault::Bool(true)));
        assert_eq!(
            read::<FieldDefault>(r#""x""#).ok(),
            Some(FieldDefault::Text("x".into()))
        );
        assert!(read::<FieldDefault>("1").is_err());
        assert_eq!(
            read::<Requires>(r#"{"standard": "c++20", "fallback": true}"#).ok(),
            toml::from_str("standard = \"c++20\"\nfallback = true").ok()
        );
        assert_eq!(read::<u32>("4294967295").ok(), Some(u32::MAX));
        assert!(read::<u32>("4294967296").is_err());
        assert!(read::<u32>("-1").is_err());
        assert_eq!(read::<i64>("-1").ok(), Some(-1));
        assert_eq!(read::<f64>("1.5").ok(), Some(1.5));
        assert_eq!(read::<Option<u32>>("2").ok(), Some(Some(2)));
        assert_eq!(
            read::<Vec<toml::Value>>(r#"[{"num": "0"}, 1, true]"#).ok(),
            Some(vec![
                toml::Value::Table(
                    [("num".to_owned(), toml::Value::String("0".into()))]
                        .into_iter()
                        .collect()
                ),
                toml::Value::Integer(1),
                toml::Value::Boolean(true),
            ])
        );
    }
}
