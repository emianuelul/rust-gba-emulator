#[cfg(test)]
mod tests {
    use crate::{cpu::Cpu, memory_area::GBAMemory};

    #[test]
    fn nested_irq_round_trip() {
        const TO_IRQ: u32 = 0xE321_F092; // MSR CPSR_c, #0x92
        const TO_SYS: u32 = 0xE321_F01F; // MSR CPSR_c, #0x1F
        const RET: u32 = 0xE25E_F004; // SUBS pc, lr, #4

        let mut cpu = Cpu::new();
        let mut mem = GBAMemory::new(vec![0; 0x200]);

        macro_rules! run {
        ($($op:expr),*) => {{ $( cpu.cpu_decode_execute(&mut mem, $op); )* }};
    }

        // set up both stacks
        run!(TO_IRQ);
        cpu.set_register_value(13, 0x0300_7FA0);
        run!(TO_SYS);
        cpu.set_register_value(13, 0x0300_7F00);
        cpu.set_register_value(14, 0xAAAA_AAAA);
        cpu.registers.pc = 0x0800_0100;
        let start_cpsr = cpu.cpsr;

        // outer IRQ
        cpu.enter_irq_mode();
        run!(
            0xE14F_0000, // MRS r0, SPSR
            0xE92D_4001, // STMFD sp!, {r0, lr}
            TO_SYS,
            0xE92D_4000 // STMFD sp!, {lr}
        );

        // pretend the handler made a call, then gets interrupted
        cpu.set_register_value(14, 0xBBBB_BBBB);
        cpu.registers.pc = 0x0300_0200;
        let nested_cpsr = cpu.cpsr;

        cpu.enter_irq_mode();
        run!(RET);

        assert_eq!(cpu.registers.pc, 0x0300_0200, "inner return PC");
        assert_eq!(cpu.cpsr, nested_cpsr, "inner return CPSR");
        assert_eq!(
            cpu.get_register_value(14),
            0xBBBB_BBBB,
            "LR_sys after inner"
        );

        // unwind the outer handler
        run!(
            0xE8BD_4000, // LDMFD sp!, {lr}
            TO_IRQ,
            0xE8BD_4001, // LDMFD sp!, {r0, lr}
            0xE16F_F000, // MSR SPSR_fsxc, r0
            RET
        );

        assert_eq!(cpu.registers.pc, 0x0800_0100, "outer return PC");
        assert_eq!(cpu.cpsr, start_cpsr, "outer return CPSR");
        assert_eq!(cpu.get_register_value(13), 0x0300_7F00, "SP_sys");
        assert_eq!(cpu.get_register_value(14), 0xAAAA_AAAA, "LR_sys");

        run!(TO_IRQ);
        assert_eq!(cpu.get_register_value(13), 0x0300_7FA0, "SP_irq");
    }
}
