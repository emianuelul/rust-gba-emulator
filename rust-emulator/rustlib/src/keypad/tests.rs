#![cfg(test)]

mod input_tests {
    use crate::{
        input::registers::{KEYCNT_ADDR, KEYINPUT_ADDR},
        GBAEngine,
    };

    fn engine() -> GBAEngine {
        GBAEngine::new(vec![0u8; 0x200], vec![])
    }

    // After construction every key is released, so KEYINPUT's low 10 bits are all
    // set (active-low: 1 = not pressed).
    #[test]
    fn keyinput_initialised_all_released() {
        let e = engine();
        assert_eq!(
            e.memory.peek16(KEYINPUT_ADDR) & 0x03FF,
            0x03FF,
            "all keys released at start"
        );
    }

    // Pressing a key (released=false) clears its KEYINPUT bit; releasing sets it
    // again. Covers every valid key index 0-9 and the GBATEK bit assignment.
    #[test]
    fn update_key_toggles_each_valid_key() {
        for key in 0u8..10 {
            let mut e = engine();
            let bit = 1u16 << key;

            e.update_key(key, false); // press
            assert_eq!(
                e.memory.peek16(KEYINPUT_ADDR) & bit,
                0,
                "key {key} pressed clears its bit"
            );

            e.update_key(key, true); // release
            assert_eq!(
                e.memory.peek16(KEYINPUT_ADDR) & bit,
                bit,
                "key {key} released sets its bit"
            );
        }
    }

    // KEYCNT is written by the game (keypad IRQ config), so key presses must not touch it.
    #[test]
    fn update_key_leaves_keycnt_untouched() {
        let mut e = engine();
        let before = e.memory.peek16(KEYCNT_ADDR);
        e.update_key(0, false); // press A
        assert_eq!(
            e.memory.peek16(KEYCNT_ADDR),
            before,
            "KEYCNT unchanged on press"
        );
        e.update_key(0, true); // release A
        assert_eq!(
            e.memory.peek16(KEYCNT_ADDR),
            before,
            "KEYCNT unchanged on release"
        );
    }

    // Pressing one key leaves the others untouched.
    #[test]
    fn update_key_is_independent_per_key() {
        let mut e = engine();
        e.update_key(4, false); // press Right (bit 4)
        let v = e.memory.peek16(KEYINPUT_ADDR) & 0x03FF;
        assert_eq!(v, 0x03FF & !(1 << 4), "only Right cleared");
    }

    // FINDING: an out-of-range key index reaches an `unreachable!()` in
    // update_key, so a host key event with code >= 10 panics instead of being
    // logged/ignored. This test pins that behavior (see the report).
    #[test]
    #[should_panic]
    fn update_key_out_of_range_panics() {
        let mut e = engine();
        e.update_key(10, false);
    }
}
