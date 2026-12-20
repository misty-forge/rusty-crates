use std::error::Error;

pub(crate) mod tools;

pub(crate) fn validate_crate_name(name: &str) -> Result<(), Box<dyn Error>> {
    let mut bytes = name.bytes();
    if !bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
        || !bytes.all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
    {
        return Err("Expected a lowercase crate name".into());
    }
    Ok(())
}
