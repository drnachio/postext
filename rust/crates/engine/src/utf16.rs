//! Lengths in UTF-16 units, the ones of the places in a source.

/// The length of a text in UTF-16 units, read from the first bytes of its
/// characters without decoding them.
pub(crate) trait Utf16 {
    fn utf16_len(&self) -> usize;
}

impl Utf16 for str {
    fn utf16_len(&self) -> usize {
        // Every character has one byte that is no continuation. Those of four
        // bytes are two units.
        let units = |b: &u8| u8::from(b & 0xc0 != 0x80) + u8::from(*b >= 0xf0);
        // At most two units a byte: a byte holds the sum of 127 of them.
        self.as_bytes().chunks(127).map(|part| usize::from(part.iter().map(units).sum::<u8>())).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::Utf16;

    #[test]
    fn the_length_is_that_of_the_encoded_text() {
        let long = "aé—漢😀\u{301}".repeat(200);
        for text in ["", "a", "é", "漢字", "😀", &"😀".repeat(100), &"x".repeat(1000), &long, &long[1..]] {
            assert_eq!(text.utf16_len(), text.encode_utf16().count(), "{text}");
        }
    }
}
