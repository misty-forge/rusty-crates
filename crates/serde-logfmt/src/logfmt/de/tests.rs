use super::{super::raw::RawValue, *};
use rstest::rstest;
use std::collections::HashMap;

#[test]
fn test_struct_no_escape() {
    #[derive(Deserialize, PartialEq, Debug)]
    struct Test {
        int: u32,
        str1: String,
        str2: String,
    }

    let j = r#"int=42 str1=a str2="b c""#;
    let expected = Test {
        int: 42,
        str1: "a".to_string(),
        str2: "b c".to_string(),
    };
    assert_eq!(expected, from_str(j).unwrap());
}

#[test]
fn test_struct_escape() {
    #[derive(Deserialize, PartialEq, Debug)]
    struct Test {
        int: u32,
        str1: String,
        str2: String,
    }

    let j = r#"int=0 str1="b=c" str2="a\nb""#;
    let expected = Test {
        int: 0,
        str1: "b=c".to_string(),
        str2: "a\nb".to_string(),
    };
    assert_eq!(expected, from_str(j).unwrap());
}

#[test]
fn test_hex_escape() {
    #[derive(Deserialize, PartialEq, Debug)]
    struct Test {
        int: u32,
        str1: String,
        str2: String,
    }

    let j = r#"int=0 str1="\u001b[3m" str2="a""#;
    let expected = Test {
        int: 0,
        str1: "\x1b[3m".to_string(),
        str2: "a".to_string(),
    };
    assert_eq!(expected, from_str(j).unwrap());
}

#[test]
fn test_raw() {
    #[derive(Deserialize)]
    struct Test<'a> {
        int: i32,
        str1: String,
        #[serde(borrow)]
        str2: &'a RawValue,
    }

    let j = r#"int=-42 str1=a str2="b \nc""#;
    let parsed: Test = from_str(j).unwrap();
    assert_eq!(parsed.int, -42);
    assert_eq!(parsed.str1, "a");
    assert_eq!(parsed.str2.get(), r#""b \nc""#);
}

#[test]
fn test_single_word() {
    let result = from_str::<HashMap<String, String>>(r#"word"#);
    assert_eq!(result, Err(Error::ExpectedKeyValueDelimiter));
    assert_eq!(
        result.unwrap_err().to_string(),
        "expected key-value delimiter"
    );
}

#[test]
fn test_raw_enum() {
    #[derive(Deserialize, PartialEq, Debug)]
    enum TestEnum {
        A,
        B,
        C,
    }

    let val: TestEnum = from_str("B").unwrap();
    assert_eq!(val, TestEnum::B);
}

#[test]
fn test_raw_struct_with_enum() {
    #[derive(Deserialize, PartialEq, Debug)]
    enum TestEnum {
        A,
        B,
        C,
    }

    #[derive(Deserialize, PartialEq, Debug)]
    struct TestStruct {
        v: TestEnum,
    }

    let val: TestStruct = from_str("v=B").unwrap();
    assert_eq!(val, TestStruct { v: TestEnum::B });
}

#[test]
fn test_empty_value() {
    #[derive(Deserialize, PartialEq, Debug)]
    struct Test {
        int: u32,
        str1: String,
        str2: String,
        str3: String,
    }

    let j = r#"int=0 str1="" str2= str3="#;
    let expected = Test {
        int: 0,
        str1: "".to_string(),
        str2: "".to_string(),
        str3: "".to_string(),
    };
    assert_eq!(expected, from_str(j).unwrap());
}

#[test]
fn test_deserializer_from_slice_invalid_utf8() {
    let input = &[0xFF, 0xFE]; // Invalid UTF-8 bytes
    let deserializer = Deserializer::from_slice(input);
    assert!(deserializer.is_err());
}

#[test]
fn test_deserializer_new() {
    let input = "key=value";
    let _deserializer = Deserializer::new(input);
    // Just test that constructor works
}

#[test]
fn test_key_with_unicode() {
    // Test parsing a key with non-ASCII characters to trigger unicode validation
    let input = "café=value";
    let result: Result<std::collections::HashMap<String, String>> = from_str(input);
    assert!(result.is_ok());
    let map = result.unwrap();
    assert_eq!(map.get("café"), Some(&"value".to_string()));
}

#[test]
fn test_unquoted_value_with_unicode() {
    // Test parsing an unquoted value with non-ASCII characters to trigger unicode validation on line 576
    let input = "key=café";
    let result: Result<std::collections::HashMap<String, String>> = from_str(input);
    assert!(result.is_ok());
    let map = result.unwrap();
    assert_eq!(map.get("key"), Some(&"café".to_string()));
}

#[test]
fn test_surrogate_pairs() {
    assert_eq!(
        from_str::<String>(r#""\uD800\uDC00""#).unwrap(),
        "\u{10000}"
    );
    assert_eq!(
        from_str::<String>(r#""\uD800\u0041""#),
        Err(Error::LoneLeadingSurrogateInHexEscape)
    );
}

#[test]
fn test_integer_bounds() {
    assert_eq!(from_str::<i8>("-128"), Ok(i8::MIN));
    assert_eq!(from_str::<i64>("-9223372036854775808"), Ok(i64::MIN));
    assert_eq!(from_str::<i8>("128"), Err(Error::ExpectedInteger));
    assert_eq!(from_str::<i8>("-129"), Err(Error::ExpectedInteger));
    assert_eq!(from_str::<u8>("255"), Ok(u8::MAX));
    assert_eq!(from_str::<u8>("256"), Err(Error::ExpectedInteger));
}

#[test]
fn test_parse_str_to_buf_appends_to_binary_buffer() {
    let mut buffer = vec![0xff];
    Deserializer::new(r#""a\nb""#)
        .parse_str_to_buf(&mut buffer)
        .unwrap();
    assert_eq!(buffer, b"\xffa\nb");
}

#[test]
fn test_quoted_key() {
    let input = r#""user name"=alice "items[0]"=1 ""=empty plain=x"#;
    let map: HashMap<String, String> = from_str(input).unwrap();
    assert_eq!(map.len(), 4);
    assert_eq!(map.get("user name"), Some(&"alice".to_string()));
    assert_eq!(map.get("items[0]"), Some(&"1".to_string()));
    assert_eq!(map.get(""), Some(&"empty".to_string()));
    assert_eq!(map.get("plain"), Some(&"x".to_string()));
}

#[test]
fn test_quoted_key_borrowed() {
    let input = r#""a b"="c d""#;
    let map: HashMap<&str, &str> = from_str(input).unwrap();
    assert_eq!(map.get("a b"), Some(&"c d"));
}

#[test]
fn test_quoted_key_escape() {
    let input = r#""a\"b\\cé\n"=v"#;
    let map: HashMap<String, String> = from_str(input).unwrap();
    assert_eq!(map.get("a\"b\\cé\n"), Some(&"v".to_string()));
}

#[test]
fn test_quoted_key_escape_not_borrowed() {
    let result = from_str::<HashMap<&str, &str>>(r#""a\"b"=v"#);
    assert!(result.is_err());
}

#[test]
fn test_quoted_key_errors() {
    assert_eq!(
        from_str::<HashMap<String, String>>(r#""a b" =v"#),
        Err(Error::ExpectedKeyValueDelimiter)
    );
    assert_eq!(
        from_str::<HashMap<String, String>>(r#""a b""#),
        Err(Error::ExpectedKeyValueDelimiter)
    );
    assert_eq!(
        from_str::<HashMap<String, String>>(r#""a b=v"#),
        Err(Error::Eof)
    );
    assert_eq!(
        from_str::<HashMap<String, String>>(r#""a\qb"=v"#),
        Err(Error::InvalidEscape)
    );
}

#[test]
fn test_bare_key_stays_strict() {
    for input in ["{a=1", "a[0]=1", "a,b=1", "'a'=1", "a\"b=1"] {
        assert!(
            from_str::<HashMap<String, String>>(input).is_err(),
            "expected {input:?} to be rejected"
        );
    }
}

#[test]
fn test_quoted_key_raw_value() {
    #[derive(Deserialize)]
    struct Test<'a> {
        #[serde(borrow, rename = "a b")]
        v: &'a RawValue,
    }

    let parsed: Test = from_str(r#""a b"="x y""#).unwrap();
    assert_eq!(parsed.v.get(), r#""x y""#);
}

#[rstest]
#[case::f32(from_str::<HashMap<&str, f32>>("a=1.5").map(drop))]
#[case::f64(from_str::<HashMap<&str, f64>>("a=1.5").map(drop))]
#[case::char(from_str::<HashMap<&str, char>>("a=x").map(drop))]
#[case::bytes(from_str::<HashMap<&str, &[u8]>>("a=x").map(drop))]
fn test_unsupported_type_is_an_error(#[case] result: Result<()>) {
    assert_eq!(result, Err(Error::NotImplemented));
}

#[test]
fn test_null_fields_advance_to_the_next_key() {
    #[derive(Debug, Deserialize, PartialEq)]
    struct Record<'a> {
        optional: Option<&'a str>,
        unit: (),
        next: u32,
    }

    assert_eq!(
        from_str::<Record<'_>>("optional=null unit=null next=42").unwrap(),
        Record {
            optional: None,
            unit: (),
            next: 42
        }
    );
    assert_eq!(
        from_str::<Record<'_>>("optional=nullable unit=null next=42").unwrap(),
        Record {
            optional: Some("nullable"),
            unit: (),
            next: 42
        }
    );
    assert_eq!(
        Option::<&str>::deserialize(RawValue::from_string("null".into()).unwrap().as_ref()),
        Ok(None)
    );
}

#[rstest]
#[case(b"42 rest", "trailing characters")]
#[case(b"word", "expected integer")]
fn test_from_slice_errors(#[case] input: &[u8], #[case] expected: &str) {
    let error = from_slice::<u8>(input).unwrap_err();
    assert_eq!(error.to_string(), expected);
}

#[test]
fn test_from_slice_invalid_utf8() {
    let error = from_slice::<String>(b"x\xff").unwrap_err();
    let Error::InvalidUtf8(utf8_error) = error else {
        panic!("expected an invalid UTF-8 error, got {error:?}");
    };
    assert_eq!(utf8_error.valid_up_to(), 1);
    assert_eq!(utf8_error.error_len(), Some(1));
    assert_eq!(error.to_string(), format!("invalid utf-8: {utf8_error}"));
}

#[rstest]
#[case(b"\"open", "unexpected end of input")]
#[case(b"\"\\q\"", "invalid escape sequence")]
#[case(b"\"\\u123", "unexpected end of input")]
#[case(b"\"\\uD800\"", "unexpected end of hex escape")]
#[case(b"\"\\u00Q0\"", "invalid escape sequence")]
#[case(b"\"a\x01b\"", "unexpected control character")]
fn test_malformed_quoted_values(#[case] input: &[u8], #[case] expected: &str) {
    assert_eq!(
        from_slice::<String>(input).unwrap_err().to_string(),
        expected
    );
}
