#![forbid(unsafe_code)]

//! Protocol-neutral value types for the independent HOREN implementation.
//! These wrappers do not define consensus serialization, network constants,
//! monetary limits, cryptographic algorithms, or protocol defaults.

/// Opaque 128-bit identifier for a HOREN network. No ID is selected here.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct NetworkId([u8; 16]);

impl NetworkId {
    pub const fn new(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

/// Fixed-width digest container; this type does not select a hash function.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Hash32([u8; 32]);

impl Hash32 {
    pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// Abstract atomic units. Denomination, precision, supply cap and issuance
/// remain unspecified. Arithmetic never wraps or underflows.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub struct Amount(u128);

impl Amount {
    pub const fn from_units(units: u128) -> Self {
        Self(units)
    }

    pub const fn units(self) -> u128 {
        self.0
    }

    pub const fn checked_add(self, rhs: Self) -> Option<Self> {
        match self.0.checked_add(rhs.0) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    pub const fn checked_sub(self, rhs: Self) -> Option<Self> {
        match self.0.checked_sub(rhs.0) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }
}

/// Non-negative block height.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub struct BlockHeight(u64);

impl BlockHeight {
    pub const fn new(height: u64) -> Self {
        Self(height)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn checked_next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(height) => Some(Self(height)),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Amount, BlockHeight, Hash32, NetworkId};

    #[test]
    fn opaque_identifiers_preserve_bytes() {
        assert_eq!(NetworkId::new([7; 16]).as_bytes(), &[7; 16]);
        assert_eq!(Hash32::new([9; 32]).as_bytes(), &[9; 32]);
    }

    #[test]
    fn amount_arithmetic_is_checked() {
        let a = Amount::from_units(40);
        let b = Amount::from_units(2);

        assert_eq!(a.checked_add(b), Some(Amount::from_units(42)));
        assert_eq!(a.checked_sub(b), Some(Amount::from_units(38)));
        assert_eq!(b.checked_sub(a), None);
        assert_eq!(
            Amount::from_units(u128::MAX).checked_add(Amount::from_units(1)),
            None
        );
    }

    #[test]
    fn block_height_cannot_wrap() {
        assert_eq!(
            BlockHeight::new(41).checked_next(),
            Some(BlockHeight::new(42))
        );
        assert_eq!(BlockHeight::new(u64::MAX).checked_next(), None);
    }
}
