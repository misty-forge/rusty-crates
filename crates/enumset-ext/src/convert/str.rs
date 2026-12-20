use std::{
    fmt,
    ops::{Deref, DerefMut},
    str::FromStr,
};

use enumset::EnumSetType;

/// An enum set with comma-separated parsing and formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumSet<T: EnumSetType>(enumset::EnumSet<T>);

impl<T> Default for EnumSet<T>
where
    T: EnumSetType,
{
    fn default() -> Self {
        Self::empty()
    }
}

impl<T: EnumSetType> EnumSet<T> {
    /// Returns a set with every value of the enum.
    pub const fn all() -> Self {
        Self(enumset::EnumSet::all())
    }

    /// Returns an empty set.
    pub const fn empty() -> Self {
        Self(enumset::EnumSet::empty())
    }

    /// Returns a clap parser for comma-separated values.
    #[cfg(feature = "clap")]
    pub const fn clap_parser() -> ClapParser<T> {
        ClapParser::new()
    }

    fn parse_values<E>(
        input: &str,
        mut parse: impl FnMut(&str) -> Result<T, E>,
    ) -> Result<Self, E> {
        let mut set = enumset::EnumSet::new();
        for value in input.split(',') {
            set.insert(parse(value.trim())?);
        }
        Ok(Self(set))
    }
}

impl<T: EnumSetType> Deref for EnumSet<T> {
    type Target = enumset::EnumSet<T>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl<T: EnumSetType> DerefMut for EnumSet<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl<T: EnumSetType> From<enumset::EnumSet<T>> for EnumSet<T> {
    fn from(set: enumset::EnumSet<T>) -> Self {
        Self(set)
    }
}

impl<T: EnumSetType + fmt::Display> fmt::Display for EnumSet<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut first = true;
        for item in self.0.iter() {
            if first {
                first = false;
            } else {
                write!(f, ",")?;
            }
            write!(f, "{}", item)?;
        }
        Ok(())
    }
}

impl<T: EnumSetType + FromStr> FromStr for EnumSet<T> {
    type Err = <T as FromStr>::Err;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_values(s, T::from_str)
    }
}

#[cfg(feature = "serde")]
impl<'de, T: EnumSetType + serde::de::Deserialize<'de>> serde::de::Deserialize<'de> for EnumSet<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::de::Deserializer<'de>,
    {
        Ok(Self(enumset_serde::deserialize(deserializer)?))
    }
}

/// A clap value parser for comma-separated enum sets.
#[cfg(feature = "clap")]
#[derive(Debug, Clone)]
pub struct ClapParser<T>(std::marker::PhantomData<fn(T) -> T>);

#[cfg(feature = "clap")]
impl<T> ClapParser<T> {
    /// Creates a parser.
    pub const fn new() -> Self {
        Self(std::marker::PhantomData)
    }
}

#[cfg(feature = "clap")]
impl<T> Default for ClapParser<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "clap")]
impl<T> clap::builder::TypedValueParser for ClapParser<T>
where
    T: EnumSetType + fmt::Display + Sync + Send + FromStr + 'static,
    enumset::EnumSet<T>: Send + Sync,
{
    type Value = EnumSet<T>;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        arg: Option<&clap::Arg>,
        value: &std::ffi::OsStr,
    ) -> Result<Self::Value, clap::Error> {
        clap::builder::StringValueParser::new()
            .parse_ref(cmd, arg, value)
            .and_then(|s| {
                EnumSet::parse_values(&s, |value| {
                    T::from_str(value).map_err(|_| {
                        clap::builder::PossibleValuesParser::new(
                            self.possible_values().into_iter().flatten(),
                        )
                        .parse_ref(cmd, arg, std::ffi::OsStr::new(value))
                        .err()
                        .unwrap_or_else(|| {
                            clap::Error::raw(
                                clap::error::ErrorKind::InvalidValue,
                                format!("invalid value {value:?}"),
                            )
                            .with_cmd(cmd)
                        })
                    })
                })
            })
    }

    fn possible_values(
        &self,
    ) -> Option<Box<dyn Iterator<Item = clap::builder::PossibleValue> + '_>> {
        Some(Box::new(EnumSet::all().iter().map(|v: T| {
            clap::builder::PossibleValue::new(v.to_string())
        })))
    }
}

#[cfg(test)]
mod tests;
