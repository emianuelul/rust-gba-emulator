pub fn align16(addr: u32) -> u32 {
    addr & !1u32
}

pub fn align32(addr: u32) -> u32 {
    addr & !3u32
}

pub fn touches_addr(check: u32, addr: u32, width: u8) -> bool {
    addr < check + 2 && check < addr + width as u32
}

pub fn is_imc(addr: u32) -> bool {
    (addr & 0xFF000000) == 0x04000000 && (0x800..=0x803).contains(&(addr & 0xFFFF))
}

pub fn mul_get_m(value: u32, signed: bool) -> u32 {
    let count = if signed {
        value.leading_ones().max(value.leading_zeros())
    } else {
        value.leading_zeros()
    };

    match count {
        24..=32 => 1,
        16..24 => 2,
        8..16 => 3,
        _ => 4,
    }
}

pub fn get_bit(data: u32, pos: usize) -> u8 {
    ((data >> pos) & 1) as u8
}

pub fn get_field_bits(raw: u32, (start, len): (usize, usize)) -> u32 {
    let mut field_value: u32 = 0;
    for i in (0..len).rev() {
        let offset = start + i;
        let bit = get_bit(raw, offset);
        field_value = (field_value << 1) | (bit as u32);
    }
    field_value
}

#[cfg(test)]
mod tests {
    use super::*;

    // align16 clears only bit 0 (halfword alignment per ARM data abort rules).
    #[test]
    fn align16_clears_low_bit() {
        assert_eq!(align16(0x0000_0000), 0);
        assert_eq!(align16(0x0000_0001), 0);
        assert_eq!(align16(0x0800_0003), 0x0800_0002);
        assert_eq!(align16(0xFFFF_FFFF), 0xFFFF_FFFE);
    }

    // align32 clears the low two bits (word alignment).
    #[test]
    fn align32_clears_low_two_bits() {
        assert_eq!(align32(0x0000_0000), 0);
        assert_eq!(align32(0x0000_0003), 0);
        assert_eq!(align32(0x0800_0007), 0x0800_0004);
        assert_eq!(align32(0xFFFF_FFFF), 0xFFFF_FFFC);
    }

    // touches_addr: a 2-byte probe at `check` overlaps [addr, addr+width).
    #[test]
    fn touches_addr_overlap_cases() {
        // probe [100,102) vs target [100,101): overlap.
        assert!(touches_addr(100, 100, 1));
        // target ends exactly at probe start: [99,100) vs [100,102): no overlap.
        assert!(!touches_addr(100, 99, 1));
        // target starts one before probe and is 2 wide: [99,101) overlaps [100,102).
        assert!(touches_addr(100, 99, 2));
        // target fully past the probe: no overlap.
        assert!(!touches_addr(100, 102, 4));
        // probe sits inside a wide target.
        assert!(touches_addr(100, 98, 4));
    }

    // is_imc matches only the 4-byte internal-memory-control block at 0x04000800.
    #[test]
    fn is_imc_only_matches_imc_block() {
        assert!(is_imc(0x0400_0800));
        assert!(is_imc(0x0400_0803));
        assert!(!is_imc(0x0400_0804));
        assert!(!is_imc(0x0400_07FF));
        assert!(!is_imc(0x0500_0800));
    }

    // get_bit returns the single bit at a position.
    #[test]
    fn get_bit_reads_single_bit() {
        assert_eq!(get_bit(0b1010, 0), 0);
        assert_eq!(get_bit(0b1010, 1), 1);
        assert_eq!(get_bit(0x8000_0000, 31), 1);
        assert_eq!(get_bit(0, 31), 0);
    }

    // get_field_bits extracts `len` bits starting at `start`.
    #[test]
    fn get_field_bits_extracts_range() {
        // bits 4..8 of 0xAB = 0b1010_1011 -> 0b1010 = 0xA.
        assert_eq!(get_field_bits(0xAB, (4, 4)), 0xA);
        // low nibble.
        assert_eq!(get_field_bits(0xAB, (0, 4)), 0xB);
        // single bit 31.
        assert_eq!(get_field_bits(0x8000_0000, (31, 1)), 1);
        // full 16-bit field.
        assert_eq!(get_field_bits(0x1234_5678, (0, 16)), 0x5678);
    }

    // mul_get_m: ARM multiply uses m internal cycles where m depends on how many
    // 8-bit groups of Rs are non-trivial (GBATEK: 1 if bits 31..8 are all zero/one,
    // 2 if 31..16, 3 if 31..24, else 4). Unsigned counts leading zeros only.
    #[test]
    fn mul_get_m_unsigned_group_counts() {
        assert_eq!(mul_get_m(0x0000_0001, false), 1); // 24 leading zeros
        assert_eq!(mul_get_m(0x0000_00FF, false), 1); // 24 leading zeros
        assert_eq!(mul_get_m(0x0000_0100, false), 2); // 23 leading zeros
        assert_eq!(mul_get_m(0x0001_0000, false), 3); // 15 leading zeros
        assert_eq!(mul_get_m(0x0100_0000, false), 4); // 7 leading zeros
        assert_eq!(mul_get_m(0x0000_0000, false), 1); // 32 leading zeros
    }

    // Signed operands use the larger of leading ones / leading zeros, so small
    // negative values are cheap like small positives.
    #[test]
    fn mul_get_m_signed_group_counts() {
        assert_eq!(mul_get_m(0xFFFF_FFFF, true), 1); // 32 leading ones
        assert_eq!(mul_get_m(0xFFFF_FF00, true), 1); // 24 leading ones
        assert_eq!(mul_get_m(0xFFFF_0000, true), 2); // 16 leading ones
        assert_eq!(mul_get_m(0x7FFF_FFFF, true), 4); // 1 leading zero
    }
}
