use super::*;

#[test]
fn test_raw_value_deserialize_bool() {
    let raw = RawValue::from_borrowed("true");
    let result: bool = serde::Deserialize::deserialize(raw).unwrap();
    assert!(result);
}

#[test]
fn test_raw_value_deserialize_i8() {
    let raw = RawValue::from_borrowed("42");
    let result: i8 = serde::Deserialize::deserialize(raw).unwrap();
    assert_eq!(result, 42);
}

#[test]
fn test_raw_value_deserialize_string() {
    let raw = RawValue::from_borrowed("hello");
    let result: String = serde::Deserialize::deserialize(raw).unwrap();
    assert_eq!(result, "hello");
}

#[test]
fn test_raw_value_deserialize_i16() {
    let raw = RawValue::from_borrowed("1234");
    let result: i16 = serde::Deserialize::deserialize(raw).unwrap();
    assert_eq!(result, 1234);
}

#[test]
fn test_raw_value_deserialize_i32() {
    let raw = RawValue::from_borrowed("123456");
    let result: i32 = serde::Deserialize::deserialize(raw).unwrap();
    assert_eq!(result, 123456);
}

#[test]
fn test_raw_value_deserialize_i64() {
    let raw = RawValue::from_borrowed("123456789");
    let result: i64 = serde::Deserialize::deserialize(raw).unwrap();
    assert_eq!(result, 123456789);
}

#[test]
fn test_raw_value_deserialize_u8() {
    let raw = RawValue::from_borrowed("255");
    let result: u8 = serde::Deserialize::deserialize(raw).unwrap();
    assert_eq!(result, 255);
}

#[test]
fn test_raw_value_deserialize_u16() {
    let raw = RawValue::from_borrowed("65535");
    let result: u16 = serde::Deserialize::deserialize(raw).unwrap();
    assert_eq!(result, 65535);
}

#[test]
fn test_raw_value_deserialize_u32() {
    let raw = RawValue::from_borrowed("4294967295");
    let result: u32 = serde::Deserialize::deserialize(raw).unwrap();
    assert_eq!(result, 4294967295);
}

#[test]
fn test_raw_value_deserialize_u64() {
    let raw = RawValue::from_borrowed("18446744073709551615");
    let result: u64 = serde::Deserialize::deserialize(raw).unwrap();
    assert_eq!(result, 18446744073709551615);
}

#[test]
fn test_raw_value_deserialize_str() {
    let raw = RawValue::from_borrowed("test");
    let result: &str = serde::Deserialize::deserialize(raw).unwrap();
    assert_eq!(result, "test");
}

#[test]
fn test_raw_value_deserialize_option() {
    let raw = RawValue::from_borrowed("123");
    let result: Option<i32> = serde::Deserialize::deserialize(raw).unwrap();
    assert_eq!(result, Some(123));
}

#[test]
fn test_raw_value_deserialize_all_integer_types() {
    use serde::Deserialize;

    let raw = RawValue::from_borrowed("42");
    assert!(matches!(i128::deserialize(raw), Err(Error::Custom(_))));
    assert!(matches!(u128::deserialize(raw), Err(Error::Custom(_))));
}

#[test]
fn test_raw_value_deserialize_float_types() {
    use serde::Deserialize;

    let raw = RawValue::from_borrowed("1.5");
    assert_eq!(f32::deserialize(raw), Err(Error::NotImplemented));
    assert_eq!(f64::deserialize(raw), Err(Error::NotImplemented));
}

#[test]
fn test_raw_value_deserialize_char() {
    use serde::Deserialize;

    let raw = RawValue::from_borrowed("A");
    assert_eq!(char::deserialize(raw), Err(Error::NotImplemented));
}

#[test]
fn test_raw_value_deserialize_bytes() {
    use serde::Deserialize;

    let raw = RawValue::from_borrowed("hello");
    assert_eq!(Vec::<u8>::deserialize(raw), Err(Error::NotImplemented));
    assert_eq!(<&[u8]>::deserialize(raw), Err(Error::NotImplemented));
}

#[test]
fn test_raw_value_deserialize_unit() {
    use serde::Deserialize;

    let raw = RawValue::from_borrowed("null");
    assert_eq!(<()>::deserialize(raw), Ok(()));
}

#[test]
fn test_raw_value_deserialize_newtype_struct() {
    use serde::Deserialize;

    #[derive(Deserialize, PartialEq, Debug)]
    struct NewType(i32);

    let raw = RawValue::from_borrowed("42");
    assert_eq!(NewType::deserialize(raw).unwrap(), NewType(42));
}

#[test]
fn test_raw_value_deserialize_seq() {
    use serde::Deserialize;

    let raw = RawValue::from_borrowed("1,2,3");
    assert_eq!(Vec::<i32>::deserialize(raw), Err(Error::NotImplemented));
    assert_eq!(<(i32, i32)>::deserialize(raw), Err(Error::NotImplemented));
}

#[test]
fn test_raw_value_deserialize_map() {
    use serde::Deserialize;
    use std::collections::HashMap;

    let raw = RawValue::from_borrowed("key=value");

    // Test map deserializer
    let result: Result<HashMap<String, String>, _> = Deserialize::deserialize(raw);
    assert!(result.is_ok());
}

#[test]
fn test_raw_value_deserialize_struct() {
    use serde::Deserialize;

    #[derive(Deserialize, PartialEq, Debug)]
    struct TestStruct {
        field: i32,
    }

    let raw = RawValue::from_borrowed("field=42");
    assert_eq!(
        TestStruct::deserialize(raw).unwrap(),
        TestStruct { field: 42 }
    );
}

#[test]
fn test_raw_value_deserialize_enum() {
    use serde::Deserialize;

    #[derive(Deserialize, PartialEq, Debug)]
    enum TestEnum {
        A,
        B,
    }

    let raw = RawValue::from_borrowed("A");
    assert_eq!(TestEnum::deserialize(raw).unwrap(), TestEnum::A);
}

#[test]
fn test_raw_value_deserialize() {
    let raw = RawValue::from_borrowed("123");

    struct TestVisitor;
    impl<'de> serde::de::Visitor<'de> for TestVisitor {
        type Value = String;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an identifier")
        }

        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            Ok(v.to_string())
        }
    }

    let result = raw.deserialize_identifier(TestVisitor);
    assert!(result.is_ok());

    let result = raw.deserialize_ignored_any(TestVisitor);
    assert!(result.is_ok());

    let result = raw.deserialize_any(TestVisitor);
    assert!(result.is_ok());

    let result = raw.deserialize_byte_buf(TestVisitor);
    assert_eq!(result, Err(Error::NotImplemented));

    let result = raw.deserialize_unit_struct("a", TestVisitor);
    assert!(result.is_err());

    let result = raw.deserialize_tuple_struct("a", 2, TestVisitor);
    assert_eq!(result.unwrap_err().to_string(), "not implemented");

    // Trigger expecting method by causing an error and formatting it
    let result = raw.deserialize_i32(TestVisitor);
    assert!(result.is_err());
    let _ = result.unwrap_err().to_string();
}

#[test]
fn test_owned_raw_value_preserves_source_text() {
    let text = r#""a\tb""#;
    let raw: Box<RawValue> = crate::logfmt::from_str(text).unwrap();
    assert_eq!(raw.get(), text);
    assert_eq!(raw.to_string(), text);
    assert_eq!(format!("{raw:?}"), format!("RawValue({text})"));

    let cloned: Box<str> = raw.clone().into();
    assert_eq!(&*cloned, text);
    assert_eq!(raw.get(), text);
    assert_eq!(Box::<RawValue>::default().get(), "null");
}

#[test]
fn test_owned_raw_value_rejects_unterminated_quote() {
    assert_eq!(
        RawValue::from_string("\"open".into()).unwrap_err(),
        Error::Eof
    );
}
