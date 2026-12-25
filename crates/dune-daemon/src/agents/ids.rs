//! Random ids for stored rows: a prefix and 16 hex digits.

/// `prefix` followed by 16 random hex digits (`p_…` projects, `e_…` profiles, `s_…` sessions).
pub(crate) fn new_id(prefix: &str) -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 8];

    getrandom::fill(&mut bytes)?;

    Ok(bytes.iter().fold(prefix.to_owned(), |mut id, byte| {
        id.push_str(&format!("{byte:02x}"));
        id
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_its_prefix_and_sixteen_hex_digits() {
        let id = new_id("s_").unwrap();
        let hex = id.strip_prefix("s_").unwrap();

        assert_eq!(hex.len(), 16);
        assert!(
            hex.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        assert_ne!(new_id("s_").unwrap(), id);
    }
}
