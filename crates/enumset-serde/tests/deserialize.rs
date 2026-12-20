//! Exercises both input representations through Serde.

use enumset::{EnumSet, EnumSetType};
use serde::Deserialize;

#[derive(Debug, Deserialize, EnumSetType)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Read,
    Write,
}

#[derive(Debug, Deserialize)]
struct Config {
    #[serde(deserialize_with = "enumset_serde::deserialize")]
    modes: EnumSet<Mode>,
}

#[test]
fn accepts_a_sequence_or_a_comma_separated_string() {
    for input in [
        r#"{"modes":["read","write"]}"#,
        r#"{"modes":" read, write, read "}"#,
    ] {
        let config: Config = serde_json::from_str(input).expect("deserialize enum set");
        assert_eq!(config.modes, Mode::Read | Mode::Write);
    }
    let config: Config = serde_json::from_str(r#"{"modes":[]}"#).expect("deserialize an empty set");
    assert!(config.modes.is_empty());
}

#[test]
fn rejects_an_unknown_enum_value_in_either_representation() {
    for input in [
        r#"{"modes":["read","missing"]}"#,
        r#"{"modes":"read, missing"}"#,
    ] {
        let error = serde_json::from_str::<Config>(input).expect_err("unknown enum value");
        assert!(error.to_string().contains("unknown variant `missing`"));
    }
}
