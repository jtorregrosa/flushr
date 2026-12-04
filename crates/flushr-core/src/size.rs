//! Byte sizes and their human-readable form.
//!
//! Settings → *Size units* chooses between IEC (powers of 1024) and SI (powers of 1000).
//! Sizes always show three significant digits so columns stay narrow and comparable.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Unit system used to display sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Units {
    /// Powers of 1024: KiB, MiB, GiB, TiB, PiB, EiB.
    #[default]
    Iec,
    /// Powers of 1000: kB, MB, GB, TB, PB, EB.
    Si,
}

impl Units {
    const fn base(self) -> u64 {
        match self {
            Self::Iec => 1024,
            Self::Si => 1000,
        }
    }

    const fn suffixes(self) -> [&'static str; 7] {
        match self {
            Self::Iec => ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"],
            Self::Si => ["B", "kB", "MB", "GB", "TB", "PB", "EB"],
        }
    }
}

/// A number of bytes.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct ByteSize(pub u64);

impl ByteSize {
    /// Zero bytes.
    pub const ZERO: Self = Self(0);

    /// Number of bytes.
    pub const fn bytes(self) -> u64 {
        self.0
    }

    /// Adds without overflowing; saturates at `u64::MAX`.
    #[must_use]
    pub const fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    /// Returns a value that formats with the given unit system.
    pub const fn display(self, units: Units) -> DisplaySize {
        DisplaySize { size: self, units }
    }
}

impl std::iter::Sum for ByteSize {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::ZERO, Self::saturating_add)
    }
}

/// Formatter returned by [`ByteSize::display`].
#[derive(Debug, Clone, Copy)]
pub struct DisplaySize {
    size: ByteSize,
    units: Units,
}

impl fmt::Display for DisplaySize {
    #[allow(clippy::cast_precision_loss)] // Display only: three significant digits.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bytes = self.size.0;
        let base = self.units.base();
        let suffixes = self.units.suffixes();
        if bytes < base {
            return write!(f, "{bytes} B");
        }
        let mut value = bytes as f64;
        let mut index = 0;
        while value >= base as f64 && index < suffixes.len() - 1 {
            value /= base as f64;
            index += 1;
        }
        // Rounding may carry into the next unit (e.g. 1023.9 KiB -> "1.00 MiB").
        let decimals = decimals_for(value);
        let rounded = round_to(value, decimals);
        if rounded >= base as f64 && index < suffixes.len() - 1 {
            value = rounded / base as f64;
            index += 1;
        }
        let decimals = decimals_for(value);
        write!(f, "{value:.decimals$} {}", suffixes[index])
    }
}

fn decimals_for(value: f64) -> usize {
    match value {
        v if v < 10.0 => 2,
        v if v < 100.0 => 1,
        _ => 0,
    }
}

fn round_to(value: f64, decimals: usize) -> f64 {
    let factor = 10_f64.powi(i32::try_from(decimals).unwrap_or(0));
    (value * factor).round() / factor
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn iec(bytes: u64) -> String {
        ByteSize(bytes).display(Units::Iec).to_string()
    }

    fn si(bytes: u64) -> String {
        ByteSize(bytes).display(Units::Si).to_string()
    }

    #[test]
    fn small_values_are_plain_bytes() {
        assert_eq!(iec(0), "0 B");
        assert_eq!(iec(1023), "1023 B");
        assert_eq!(si(999), "999 B");
    }

    #[test]
    fn three_significant_digits() {
        assert_eq!(iec(1024), "1.00 KiB");
        assert_eq!(iec(1_331_439_862), "1.24 GiB");
        assert_eq!(si(1_240_000_000), "1.24 GB");
        assert_eq!(si(31_200_000), "31.2 MB");
        assert_eq!(si(312_000_000), "312 MB");
    }

    #[test]
    fn rounding_carries_into_next_unit() {
        assert_eq!(iec(1024 * 1024 - 1), "1.00 MiB");
        assert_eq!(si(999_999), "1.00 MB");
    }

    #[test]
    fn sum_saturates() {
        let total: ByteSize = [ByteSize(u64::MAX), ByteSize(1)].into_iter().sum();
        assert_eq!(total, ByteSize(u64::MAX));
    }

    proptest! {
        #[test]
        fn never_more_than_four_digits(bytes: u64, si_units: bool) {
            let units = if si_units { Units::Si } else { Units::Iec };
            let text = ByteSize(bytes).display(units).to_string();
            let digits = text.chars().filter(char::is_ascii_digit).count();
            prop_assert!(digits <= 4, "{text}");
        }
    }
}
