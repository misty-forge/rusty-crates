#![doc = include_str!("../README.md")]

use std::fmt;

use enumset::{EnumSet, EnumSetType};
use serde::de::{self, IntoDeserializer};

/// Deserializes a set from an enum sequence or a comma-separated string.
///
/// The deserializer must support `deserialize_any`. In strings, whitespace is
/// trimmed from each value before passing it to the enum's deserializer.
pub fn deserialize<'de, D, T: EnumSetType + de::Deserialize<'de>>(
    deserializer: D,
) -> Result<EnumSet<T>, D::Error>
where
    D: de::Deserializer<'de>,
{
    deserializer.deserialize_any(EnumSetDeserializer::default())
}

struct EnumSetDeserializer<T: EnumSetType>(EnumSet<T>);

impl<T: EnumSetType> Default for EnumSetDeserializer<T> {
    fn default() -> Self {
        Self(EnumSet::new())
    }
}

impl<'de, T: EnumSetType + de::Deserialize<'de>> de::Visitor<'de> for EnumSetDeserializer<T> {
    type Value = EnumSet<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a list of enum values or a comma-separated list of enum values")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: de::SeqAccess<'de>,
    {
        let mut set = self.0;
        while let Some(value) = seq.next_element()? {
            set.insert(value);
        }
        Ok(set)
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        let mut set = self.0;
        for item in value.split(',') {
            let item = item.trim();
            let enum_value: T = T::deserialize(item.into_deserializer())?;
            set.insert(enum_value);
        }
        Ok(set)
    }
}
