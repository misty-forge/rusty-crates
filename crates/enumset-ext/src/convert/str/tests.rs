use super::*;

#[test]
#[cfg(feature = "clap")]
fn test_clap_parser_default() {
    let _ = ClapParser::<()>::default();
}

#[derive(Debug, enumset::EnumSetType)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Deserialize),
    serde(rename_all = "lowercase")
)]
enum Mode {
    Read,
    Write,
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Read => "read",
            Self::Write => "write",
        })
    }
}

impl FromStr for Mode {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "read" => Ok(Self::Read),
            "write" => Ok(Self::Write),
            _ => Err("invalid mode"),
        }
    }
}

#[test]
fn parses_and_formats_comma_separated_values() {
    let set = " write, read, write "
        .parse::<EnumSet<Mode>>()
        .expect("parse enum set");
    assert_eq!(*set, Mode::Read | Mode::Write);
    assert_eq!(set.to_string(), "read,write");
    assert!("read,".parse::<EnumSet<Mode>>().is_err());
}

#[cfg(feature = "serde")]
#[test]
fn deserializes_the_wrapper() {
    for input in [r#"["read","write"]"#, r#"" read, write ""#] {
        let set = serde_json::from_str::<EnumSet<Mode>>(input).expect("deserialize enum set");
        assert_eq!(*set, Mode::Read | Mode::Write);
    }
}

#[cfg(feature = "clap")]
#[test]
fn clap_parser_reports_error_when_enum_parsing_is_stricter() {
    use clap::builder::TypedValueParser;

    let parser = EnumSet::<Mode>::clap_parser();
    let arg = clap::Arg::new("modes").ignore_case(true);
    let cmd = clap::Command::new("test").arg(arg.clone());
    let set = parser
        .parse_ref(&cmd, Some(&arg), std::ffi::OsStr::new("read, write"))
        .expect("parse both modes");
    assert_eq!(*set, Mode::Read | Mode::Write);

    for value in ["missing", "READ"] {
        let error = parser
            .parse_ref(&cmd, Some(&arg), std::ffi::OsStr::new(value))
            .expect_err("enum parsing should reject this value");
        assert_eq!(error.kind(), clap::error::ErrorKind::InvalidValue);
    }
}
