pub trait Field {
    fn from_bits(v: u32) -> Self;
    fn to_bits(self) -> u32;
}

impl Field for bool {
    fn from_bits(v: u32) -> Self {
        v == 1
    }
    fn to_bits(self) -> u32 {
        self as u32
    }
}

impl Field for u8 {
    fn from_bits(v: u32) -> Self {
        v as u8
    }
    fn to_bits(self) -> u32 {
        self as u32
    }
}

impl Field for u16 {
    fn from_bits(v: u32) -> Self {
        v as u16
    }
    fn to_bits(self) -> u32 {
        self as u32
    }
}

impl Field for u32 {
    fn from_bits(v: u32) -> Self {
        v
    }
    fn to_bits(self) -> u32 {
        self
    }
}

#[macro_export]
macro_rules! register {
    ($name:ident : $raw:ty {$($field_name:ident : $field_type:ty => $tuple:expr),* $(,)?}) => {
        #[derive(Copy, Clone, Default)]
        pub struct $name {
            $(pub $field_name: $field_type),*
        }

        impl From<$raw> for $name {
            fn from(raw: $raw) -> $name {
                let raw = raw as u32;
                $name {
                    $($field_name: $crate::util::register_macro::Field::from_bits($crate::util::utility_fns::get_field_bits(raw, ($tuple.0, $tuple.1)))),*
                }
            }
        }

        impl From<$name> for $raw {
            fn from(r: $name) -> $raw {
                let mut raw: u32 = 0;
                $(raw |= $crate::util::register_macro::Field::to_bits(r.$field_name) << $tuple.0;)*
                    raw as $raw
            }
        }
    };
}

#[cfg(test)]
mod tests {
    // The `register!` macro is #[macro_export], referenced at crate root.

    // Field::from_bits/to_bits for bool treats 1 as true, everything else false.
    #[test]
    fn field_bool_round_trip() {
        use super::Field;
        assert!(<bool as Field>::from_bits(1));
        assert!(!<bool as Field>::from_bits(0));
        assert_eq!(Field::to_bits(true), 1u32);
        assert_eq!(Field::to_bits(false), 0u32);
    }

    // Field for integers narrows/widens without reinterpreting bits.
    #[test]
    fn field_integer_round_trip() {
        use super::Field;
        assert_eq!(<u8 as Field>::from_bits(0x1FF), 0xFF); // truncates to 8 bits
        assert_eq!(<u16 as Field>::from_bits(0x1_FFFF), 0xFFFF);
        assert_eq!(<u32 as Field>::from_bits(0xDEAD_BEEF), 0xDEAD_BEEF);
        assert_eq!(Field::to_bits(0xABu8), 0xAB);
        assert_eq!(Field::to_bits(0x1234u16), 0x1234);
    }

    // A register defined with (start, len) tuples extracts each field from the
    // documented bit position and reassembles the same raw value. This guards the
    // (start, len) ordering convention the whole project relies on.
    #[test]
    fn register_macro_field_positions_and_round_trip() {
        crate::register!(
            TestReg: u32 {
                low: u8 => (0, 4),
                mid: bool => (7, 1),
                wide: u16 => (8, 12),
                top: bool => (31, 1),
            }
        );

        // low=0x5 (bits0-3), mid=1 (bit7), wide=0xABC (bits8-19), top=1 (bit31).
        let raw: u32 = 0x5 | (1 << 7) | (0xABC << 8) | (1 << 31);
        let r: TestReg = raw.into();

        assert_eq!(r.low, 0x5, "low field reads bits 0-3");
        assert!(r.mid, "mid field reads bit 7");
        assert_eq!(r.wide, 0xABC, "wide field reads bits 8-19");
        assert!(r.top, "top field reads bit 31");

        let back: u32 = r.into();
        assert_eq!(back, raw, "round trip reproduces the raw value");
    }

    // A field whose value exceeds its width only contributes its own bits on the
    // way in; the From impl does not mask on the way out, so this documents the
    // extraction (masking) behavior for the convention check.
    #[test]
    fn register_macro_masks_on_read() {
        crate::register!(
            TwoBit: u32 {
                f: u8 => (4, 2),
            }
        );
        // bits 4-5 are 0b11, bit 6 set but outside the field.
        let r: TwoBit = (0b111 << 4).into();
        assert_eq!(r.f, 0b11, "only the 2-bit field is extracted");
    }
}
