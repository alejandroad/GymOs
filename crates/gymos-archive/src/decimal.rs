/*!
 * Decimal numbers as text, held as a whole count of their smallest step:
 * with two places, `"102.5"` is 10,250. Never a float.
 */

/** Why a decimal was refused. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecimalError {
    /** A sign, an exponent, a leading zero, too many decimals, and so on. */
    Form,
    /** More than any quantity here can hold. */
    TooLarge,
}

/** Reads a decimal with at most `places` decimals. */
pub(crate) fn read(text: &str, places: usize) -> Result<u32, DecimalError> {
    let (whole, fraction) = match text.split_once('.') {
        Some((_, "")) => return Err(DecimalError::Form),
        Some((whole, fraction)) => (whole, fraction),
        None => (text, ""),
    };
    let is_digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let has_leading_zero = whole.len() > 1 && whole.starts_with('0');
    if whole.is_empty() || has_leading_zero || !is_digits(whole) || !is_digits(fraction) {
        return Err(DecimalError::Form);
    }
    let Some(padding) = places.checked_sub(fraction.len()) else {
        return Err(DecimalError::Form);
    };
    whole
        .bytes()
        .chain(fraction.bytes())
        .chain(core::iter::repeat_n(b'0', padding))
        .try_fold(0_u32, |steps, digit| {
            steps.checked_mul(10)?.checked_add(u32::from(digit - b'0'))
        })
        .ok_or(DecimalError::TooLarge)
}

/** Writes `steps` as a decimal with `places` places, less trailing zeros. */
pub(crate) fn write(steps: u32, places: usize) -> String {
    /* At least one digit must be left in front of the point. */
    let digits = format!("{steps:0width$}", width = places + 1);
    let (whole, fraction) = digits
        .split_at_checked(digits.len() - places)
        .unwrap_or((&digits, ""));
    match fraction.trim_end_matches('0') {
        "" => whole.to_owned(),
        fraction => format!("{whole}.{fraction}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_text_round_trips() {
        for (steps, places, text) in [
            (0, 2, "0"),
            (5, 2, "0.05"),
            (50, 2, "0.5"),
            (100, 2, "1"),
            (10_250, 2, "102.5"),
            (10_000, 2, "100"),
            (1, 3, "0.001"),
            (36_576, 3, "36.576"),
            (1_000_000_000, 3, "1000000"),
            (u32::MAX, 3, "4294967.295"),
        ] {
            assert_eq!(write(steps, places), text);
            assert_eq!(read(text, places), Ok(steps));
        }
    }

    #[test]
    fn trailing_zeros_are_read() {
        assert_eq!(read("102.50", 2), Ok(10_250));
        assert_eq!(read("0.00", 2), Ok(0));
    }

    #[test]
    fn anything_else_is_refused() {
        for text in [
            "", ".", ".5", "5.", "05", "00", "-1", "+5", "1e3", "1E3", "1.005", "1,5", "1.2.3",
            " 1", "1 ", "NaN", "inf", "0x1", "1_0", "１", "1.５", "٣", "1.-5", "1.+5",
        ] {
            assert_eq!(read(text, 2), Err(DecimalError::Form), "{text:?}");
        }
        assert_eq!(read("42949672.96", 2), Err(DecimalError::TooLarge));
        assert_eq!(read(&"9".repeat(10_000), 2), Err(DecimalError::TooLarge));
    }
}
