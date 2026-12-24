use crate::memory::*;
use crate::util::constants::*;
use crate::util::logging::targets;
use crate::util::utility_fns::mul_get_m;
use bitmatch::bitmatch;
use tracing::{debug_span, error};

use super::Cpu;

// THUMB Decode, Execute
impl Cpu {
    #[bitmatch]
    pub fn thumb_decode_execute(&mut self, memory: &mut GBAMemory, instruction: u32) -> u32 {
        let _thumb_span = debug_span!(
            target: targets::THUMB,
            "thumb",
            pc = %format_args!("{:#010X}", self.registers.pc),
            instr = %format_args!("{instruction:#06X}")
        )
        .entered();

        let mut clk: u32 = 0;

        #[bitmatch]
        match instruction {
            // ADD, SUB
            "00011_oo_nnn_sss_ddd" => {
                let opcode = o as u8;
                let operand = n as u8;
                let rs = s as usize;
                let rd = d as usize;

                clk += self.ro_execute_add_sub(opcode, rd, rs, operand);
            }

            // move shifted register
            "000_oo_nnnnn_sss_ddd" => {
                let opcode = o as u8;
                let offset = n as u8;
                let rs = s as usize;
                let rd = d as usize;

                clk += self.ro_execute_move_shifted(opcode, rd, rs, offset);
            }

            // mov, cmp, add, sub
            "001_oo_ddd_nnnnnnnn" => {
                let opcode = o as u8;
                let rd = d as usize;
                let imm = n as u8;

                clk += self.ro_execute_mcas_op(opcode, rd, imm);
            }

            // alu
            "010000_oooo_sss_ddd" => {
                clk += self.ro_execute_alu_op(o as u8, s as usize, d as usize);
            }

            // hi register ops
            "010001_oo_a_b_ccc_ddd" => {
                clk += self.ro_execute_hi_reg(
                    memory, o as u8, a as usize, b as usize, c as usize, d as usize,
                );
            }

            // ldr (load imm from literal pool)
            "01001_ddd_nnnnnnnn" => {
                clk += self.ls_execute_pcr(memory, d as usize, n << 2);
            }

            // load/store with register offset
            "0101_oo_0_fff_bbb_ddd" => {
                clk += self.ls_execute_ro(memory, o as u8, f as usize, b as usize, d as usize);
            }

            // load/store sign extended byte/halfword
            "0101_oo_1_fff_bbb_ddd" => {
                clk += self.ls_execute_sh(memory, o as u8, f as usize, b as usize, d as usize);
            }

            // load/store with imm offset
            "011_oo_nnnnn_bbb_ddd" => {
                clk += self.ls_execute_io(memory, o as u8, n & 0b00011111, b as usize, d as usize);
            }

            // load/store halfword
            "1000_o_nnnnn_bbb_ddd" => {
                clk += self.ls_execute_h(
                    memory,
                    o as u8,
                    (n & 0b00011111) << 1,
                    b as usize,
                    d as usize,
                );
            }

            // load/store sp relative
            "1001_o_ddd_nnnnnnnn" => {
                clk += self.ls_execute_spr(memory, o as u8, d as usize, ((n as u8) as u32) << 2);
            }

            // get relative addr
            "1010_o_ddd_nnnnnnnn" => {
                clk += self.ma_execute_ra(o as u8, d as usize, n << 2);
            }

            // add offset to sp
            "10110000_o_nnnnnnn" => {
                clk += self.ma_execute_spo(o as u8, n << 2);
            }

            // push pop registers
            "1011_o_10_b_rrrrrrrr" => {
                let rlist_bitmask = r as u8;
                let mut rlist: Vec<usize> = Vec::new();
                for i in 0..8 {
                    let bit = (rlist_bitmask >> i) & 1;
                    if bit == 1 {
                        rlist.push(i as usize);
                    }
                }

                clk += self.mls_exec_pp(memory, o as u8, b as u8, &mut rlist);
            }

            // Multiple Load Store
            "1100_o_bbb_rrrrrrrr" => {
                let rlist_bitmask = r as u8;
                let mut rlist: Vec<usize> = Vec::new();
                for i in 0..8 {
                    let bit = (rlist_bitmask >> i) & 1;
                    if bit == 1 {
                        rlist.push(i as usize);
                    }
                }

                clk += self.mls_exec_mls(memory, o as u8, b as usize, &mut rlist);
            }

            // THUMB SWI
            "11011111_nnnnnnnn" => {
                let comment = n;
                clk += self.execute_swi(memory, comment);

                let entry_clk =
                    memory.get_access_clk(0x08, 4, false) + memory.get_access_clk(0x0C, 4, true); // "jumps" to bios memory vector,
                let return_clk = self.get_refill_clk(memory, self.registers.pc);

                clk += entry_clk + return_clk;
            }

            // conditional branch
            "1101_cccc_oooooooo" => {
                let cond = self.check_condition(c as u8);
                let offset = (((o as i8) as i32) << 1) as u32;

                tracing::debug!(
                    target: targets::THUMB,
                    "Conditional Branch cond:{:#03X} offset:{:+}",
                    c,
                    offset
                );
                clk += self.jc_execute_cb(memory, cond, offset);
            }

            // unconditional branch
            "11100_nnnnnnnnnnn" => {
                let offset = (((((n << 5) as i16) >> 5) as i32) << 1) as u32;
                let dest = self.registers.pc.wrapping_add(2).wrapping_add(offset) & !1;

                tracing::debug!(target: targets::THUMB, "B <PC + offset:{:+} = {:#010X}>", offset, dest);
                self.registers.pc = dest;

                clk += self.get_refill_clk(memory, dest);
            }

            // Long Branch 1st half: LR = PC + 4 + (nn << 12)
            "11110_nnnnnnnnnnn" => {
                let imm = ((((n << 5) as i16 as i32) >> 5) << 12) as u32;
                let data = self.registers.pc.wrapping_add(2).wrapping_add(imm);
                tracing::debug!(
                    target: targets::THUMB,
                    "Long Branch LR = <PC + offset:{:+} = {:#010X}>",
                    imm,
                    data
                );
                self.set_register_value(LR, data);
            }

            // Long Branch 2ns half: PC = LR + (nn << 1), and LR = PC + 2 OR 1
            "11111_nnnnnnnnnnn" => {
                let imm = n << 1;
                let pc_data = self.get_register_value(LR).wrapping_add(imm) & !1;
                let lr_data = self.registers.pc | 1;

                tracing::debug!(
                    target: targets::THUMB,
                    "BL nn:{} | PC = LR + {}; LR = {}",
                    imm,
                    pc_data,
                    lr_data
                );

                self.registers.pc = pc_data;
                self.set_register_value(LR, lr_data);

                clk += self.get_refill_clk(memory, pc_data);
            }

            _ => {
                error!(target: targets::THUMB, "Invalid THUMB instruction: {:#018b}", instruction)
            }
        }

        clk
    }
}

// THUMB Register Op Logic
impl Cpu {
    fn ro_execute_move_shifted(&mut self, opcode: u8, rd: usize, rs: usize, offset: u8) -> u32 {
        let rs_value = self.get_register_value(rs);

        let data: u32 = match opcode {
            // lsl
            0b00 => {
                tracing::debug!("THUMB: LSL Rd{} Rs{} #{}", rd, rs, offset);
                let value = if offset == 0 {
                    rs_value
                } else if offset >= 32 {
                    0
                } else {
                    rs_value << offset
                };

                let n_bit: u8 = ((value >> 31) & 1) as u8;
                let z_bit: u8 = (value == 0) as u8;
                let c_bit: u8 = if offset == 0 || offset > 32 {
                    0
                } else {
                    ((rs_value >> (32 - offset)) & 1) as u8
                };

                self.set_cpsr_bit(N_FLAG, n_bit);
                self.set_cpsr_bit(Z_FLAG, z_bit);
                if offset != 0 {
                    self.set_cpsr_bit(C_FLAG, c_bit);
                }

                value
            }

            // lsr
            0b01 => {
                tracing::debug!("THUMB: LSR Rd{} Rs{} #{}", rd, rs, offset);
                let value = if offset == 0 || offset >= 32 {
                    0
                } else {
                    rs_value >> offset
                };
                let n_bit: u8 = ((value >> 31) & 1) as u8;
                let z_bit: u8 = (value == 0) as u8;
                let c_bit: u8 = if offset == 0 || offset == 32 {
                    ((rs_value >> 31) & 1) as u8
                } else if offset > 32 {
                    0
                } else {
                    ((rs_value >> (offset - 1)) & 1) as u8
                };

                self.set_cpsr_bit(N_FLAG, n_bit);
                self.set_cpsr_bit(Z_FLAG, z_bit);
                self.set_cpsr_bit(C_FLAG, c_bit);

                value
            }

            // asr
            0b10 => {
                tracing::debug!("THUMB: ASR Rd{} Rs{} #{}", rd, rs, offset);
                let value = if offset == 0 || offset >= 32 {
                    let sign = (rs_value >> 31) & 1;
                    if sign == 1 {
                        u32::MAX
                    } else {
                        0
                    }
                } else {
                    (rs_value as i32 >> offset) as u32
                };

                let n_bit: u8 = ((value >> 31) & 1) as u8;
                let z_bit: u8 = (value == 0) as u8;
                let c_bit: u8 = if offset == 0 || offset == 32 {
                    ((rs_value >> 31) & 1) as u8
                } else {
                    ((rs_value >> (offset - 1)) & 1) as u8
                };

                self.set_cpsr_bit(N_FLAG, n_bit);
                self.set_cpsr_bit(Z_FLAG, z_bit);
                self.set_cpsr_bit(C_FLAG, c_bit);

                value
            }

            _ => {
                unreachable!()
            }
        };

        self.set_register_value(rd, data);

        0
    }

    fn ro_execute_add_sub(&mut self, opcode: u8, rd: usize, rs: usize, operand: u8) -> u32 {
        match opcode {
            // ADD (operand is register value)
            0b00 => {
                tracing::debug!("THUMB: ADD Rd{} Rs{} Op{}", rd, rs, operand);
                let old_rs_value = self.get_register_value(rs);
                let old_operand_value = self.get_register_value(operand as usize);

                let data = old_rs_value.overflowing_add(old_operand_value);
                self.set_register_value(rd, data.0);

                let n_bit = ((data.0 >> 31) & 1) as u8;
                let z_bit = (data.0 == 0) as u8;
                let c_bit = data.1 as u8;
                let v_bit =
                    i32::overflowing_add(old_rs_value as i32, old_operand_value as i32).1 as u8;

                self.set_cpsr_bit(N_FLAG, n_bit);
                self.set_cpsr_bit(Z_FLAG, z_bit);
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);
            }

            // SUB (operand is register value)
            0b01 => {
                tracing::debug!("THUMB: SUB Rd{} Rs{} Op{}", rd, rs, operand);
                let old_rs_value = self.get_register_value(rs);
                let old_operand_value = self.get_register_value(operand as usize);

                let data = old_rs_value.overflowing_sub(old_operand_value);
                self.set_register_value(rd, data.0);

                let n_bit = ((data.0 >> 31) & 1) as u8;
                let z_bit = (data.0 == 0) as u8;
                let c_bit = !data.1 as u8;
                let v_bit =
                    i32::overflowing_sub(old_rs_value as i32, old_operand_value as i32).1 as u8;

                self.set_cpsr_bit(N_FLAG, n_bit);
                self.set_cpsr_bit(Z_FLAG, z_bit);
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);
            }

            // ADD (operand is imm)
            0b10 => {
                let old_rs_value = self.get_register_value(rs);

                if operand == 0 {
                    // MOV
                    tracing::debug!("THUMB: MOV Rd{} Rs{}", rd, rs);
                    let data = self.get_register_value(rs);
                    self.set_register_value(rd, data);

                    let n_bit = ((data >> 31) & 1) as u8;
                    let z_bit = (data == 0) as u8;
                    let c_bit = 0;
                    let v_bit = 0;

                    self.set_cpsr_bit(N_FLAG, n_bit);
                    self.set_cpsr_bit(Z_FLAG, z_bit);
                    self.set_cpsr_bit(C_FLAG, c_bit);
                    self.set_cpsr_bit(V_FLAG, v_bit);
                } else {
                    // ADD
                    tracing::debug!("THUMB: ADD Rd{} Rs{} imm{}", rd, rs, operand);
                    let data = old_rs_value.overflowing_add(operand as u32);
                    self.set_register_value(rd, data.0);

                    let n_bit = ((data.0 >> 31) & 1) as u8;
                    let z_bit = (data.0 == 0) as u8;
                    let c_bit = data.1 as u8;
                    let v_bit = i32::overflowing_add(old_rs_value as i32, operand as i32).1 as u8;

                    self.set_cpsr_bit(N_FLAG, n_bit);
                    self.set_cpsr_bit(Z_FLAG, z_bit);
                    self.set_cpsr_bit(C_FLAG, c_bit);
                    self.set_cpsr_bit(V_FLAG, v_bit);
                }
            }

            // SUB (operand is imm)
            0b11 => {
                tracing::debug!("THUMB: SUB Rd{} Rs{} imm{}", rd, rs, operand);
                let old_rs_value = self.get_register_value(rs);

                let data = old_rs_value.overflowing_sub(operand as u32);
                self.set_register_value(rd, data.0);

                let n_bit = ((data.0 >> 31) & 1) as u8;
                let z_bit = (data.0 == 0) as u8;
                let c_bit = !data.1 as u8;
                let v_bit = i32::overflowing_sub(old_rs_value as i32, operand as i32).1 as u8;

                self.set_cpsr_bit(N_FLAG, n_bit);
                self.set_cpsr_bit(Z_FLAG, z_bit);
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);
            }

            _ => {
                unreachable!()
            }
        }

        0
    }

    fn ro_execute_mcas_op(&mut self, opcode: u8, rd: usize, imm: u8) -> u32 {
        match opcode {
            // mov
            0b00 => {
                tracing::debug!("THUMB: MOV Rd{} imm{}", rd, imm);
                self.set_register_value(rd, imm as u32);

                let n_bit = (((imm as u32) >> 31) & 1) as u8;
                let z_bit = (imm == 0) as u8;

                self.set_cpsr_bit(N_FLAG, n_bit);
                self.set_cpsr_bit(Z_FLAG, z_bit);
            }

            // cmp
            0b01 => {
                tracing::debug!("THUMB: CMP Rd{} imm{}", rd, imm);
                let data = self.get_register_value(rd).overflowing_sub(imm as u32);

                let n_bit = ((data.0 >> 31) & 1) as u8;
                let z_bit = (data.0 == 0) as u8;
                let c_bit = !data.1 as u8;
                let v_bit =
                    i32::overflowing_sub(self.get_register_value(rd) as i32, imm as i32).1 as u8;

                self.set_cpsr_bit(N_FLAG, n_bit);
                self.set_cpsr_bit(Z_FLAG, z_bit);
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);
            }

            // add
            0b10 => {
                tracing::debug!("THUMB: ADD Rd{} imm{}", rd, imm);
                let old_rd_value = self.get_register_value(rd);

                let data = self.get_register_value(rd).overflowing_add(imm as u32);
                self.set_register_value(rd, data.0);

                let n_bit = ((data.0 >> 31) & 1) as u8;
                let z_bit = (data.0 == 0) as u8;
                let c_bit = data.1 as u8;
                let v_bit = i32::overflowing_add(old_rd_value as i32, imm as i32).1 as u8;

                self.set_cpsr_bit(N_FLAG, n_bit);
                self.set_cpsr_bit(Z_FLAG, z_bit);
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);
            }

            // sub
            0b11 => {
                tracing::debug!("THUMB: SUB Rd{} imm{}", rd, imm);
                let old_rd_value = self.get_register_value(rd);
                let data = self.get_register_value(rd).overflowing_sub(imm as u32);
                self.set_register_value(rd, data.0);

                let n_bit = ((data.0 >> 31) & 1) as u8;
                let z_bit = (data.0 == 0) as u8;
                let c_bit = !data.1 as u8;
                let v_bit = i32::overflowing_sub(old_rd_value as i32, imm as i32).1 as u8;

                self.set_cpsr_bit(N_FLAG, n_bit);
                self.set_cpsr_bit(Z_FLAG, z_bit);
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);
            }

            _ => {
                unreachable!()
            }
        }

        0
    }

    fn ro_set_nz_flags(&mut self, data: u32) {
        let n_bit = ((data >> 31) & 1) as u8;
        let z_bit = (data == 0) as u8;

        self.set_cpsr_bit(N_FLAG, n_bit);
        self.set_cpsr_bit(Z_FLAG, z_bit);
    }

    fn ro_execute_alu_op(&mut self, opcode: u8, rs: usize, rd: usize) -> u32 {
        let rs_value = self.get_register_value(rs);
        let rd_value = self.get_register_value(rd);
        let mut clk: u32 = 0;

        match opcode {
            // and
            0x0 => {
                tracing::debug!("THUMB: AND Rd{} Rs{}", rd, rs);
                let data = rd_value & rs_value;
                self.ro_set_nz_flags(data);
                self.set_register_value(rd, data);
            }

            // eor
            0x1 => {
                tracing::debug!("THUMB: EOR Rd{} Rs{}", rd, rs);
                let data = rd_value ^ rs_value;
                self.ro_set_nz_flags(data);
                self.set_register_value(rd, data);
            }

            // lsl
            0x2 => {
                tracing::debug!("THUMB: LSL Rd{} Rs{}", rd, rs);
                let n = rs_value & 0xFF;
                let data = match n {
                    0 => rd_value,
                    1..=31 => {
                        self.set_cpsr_bit(C_FLAG, ((rd_value >> (32 - n)) & 1) as u8);
                        rd_value << n
                    }
                    32 => {
                        self.set_cpsr_bit(C_FLAG, (rd_value & 1) as u8);
                        0
                    }
                    _ => {
                        self.set_cpsr_bit(C_FLAG, 0);
                        0
                    }
                };
                self.ro_set_nz_flags(data);
                self.set_register_value(rd, data);

                clk += 1;
            }

            // lsr
            0x3 => {
                tracing::debug!("THUMB: LSR Rd{} Rs{}", rd, rs);
                let n = rs_value & 0xFF;
                let data = match n {
                    0 => rd_value,
                    1..=31 => {
                        self.set_cpsr_bit(C_FLAG, ((rd_value >> (n - 1)) & 1) as u8);
                        rd_value >> n
                    }
                    32 => {
                        self.set_cpsr_bit(C_FLAG, (rd_value >> 31) as u8);
                        0
                    }
                    _ => {
                        self.set_cpsr_bit(C_FLAG, 0);
                        0
                    }
                };
                self.ro_set_nz_flags(data);
                self.set_register_value(rd, data);

                clk += 1;
            }

            // asr
            0x4 => {
                tracing::debug!("THUMB: ASR Rd{} Rs{}", rd, rs);
                let n = rs_value & 0xFF;
                let data = match n {
                    0 => rd_value,
                    1..=31 => {
                        self.set_cpsr_bit(C_FLAG, ((rd_value >> (n - 1)) & 1) as u8);
                        ((rd_value as i32) >> n) as u32
                    }
                    _ => {
                        self.set_cpsr_bit(C_FLAG, (rd_value >> 31) as u8);
                        ((rd_value as i32) >> 31) as u32
                    }
                };
                self.ro_set_nz_flags(data);
                self.set_register_value(rd, data);

                clk += 1;
            }

            // adc
            0x5 => {
                tracing::debug!("THUMB: ADC Rd{} Rs{}", rd, rs);
                let (sum1, c1) = rd_value.overflowing_add(rs_value);
                let (sum2, c2) = sum1.overflowing_add(self.get_cpsr_bit(C_FLAG) as u32);
                let c_bit = (c1 || c2) as u8;

                let v_bit = if (rd_value >> 31 == rs_value >> 31) && (sum2 >> 31 != rd_value >> 31)
                {
                    1
                } else {
                    0
                };

                self.ro_set_nz_flags(sum2);
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);

                self.set_register_value(rd, sum2);
            }

            // sbc
            0x6 => {
                tracing::debug!("THUMB: SBC Rd{} Rs{}", rd, rs);
                let borrow = 1 - self.get_cpsr_bit(C_FLAG) as u32;
                let sub2 = rd_value.wrapping_sub(rs_value).wrapping_sub(borrow);

                let c_bit = ((rd_value as u64) >= (rs_value as u64) + (borrow as u64)) as u8;

                let v_bit = if (rd_value >> 31 != rs_value >> 31) && (sub2 >> 31 != rd_value >> 31)
                {
                    1
                } else {
                    0
                };

                self.ro_set_nz_flags(sub2);
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);

                self.set_register_value(rd, sub2);
            }

            // ror
            0x7 => {
                tracing::debug!("THUMB: ROR Rd{} Rs{}", rd, rs);
                let n = rs_value & 0xFF;
                let data = rd_value.rotate_right(n & 31);
                self.ro_set_nz_flags(data);
                if n != 0 {
                    self.set_cpsr_bit(C_FLAG, (data >> 31) as u8);
                }
                self.set_register_value(rd, data);

                clk += 1;
            }

            // tst
            0x8 => {
                tracing::debug!("THUMB: TST Rd{} Rs{}", rd, rs);
                let data = rd_value & rs_value;
                self.ro_set_nz_flags(data);
            }

            // neg
            0x9 => {
                tracing::debug!("THUMB: NEG Rd{} Rs{}", rd, rs);
                let data = 0u32.overflowing_sub(rs_value);

                let c_bit = !data.1 as u8;
                let v_bit = i32::overflowing_sub(0, rs_value as i32).1 as u8;

                self.ro_set_nz_flags(data.0);
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);

                self.set_register_value(rd, data.0);
            }

            // cmp
            0xA => {
                tracing::debug!("THUMB: CMP Rd{} Rs{}", rd, rs);
                let data = rd_value.overflowing_sub(rs_value);

                let c_bit = !data.1 as u8;
                let v_bit = i32::overflowing_sub(rd_value as i32, rs_value as i32).1 as u8;

                self.ro_set_nz_flags(data.0);
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);
            }

            // cmn
            0xB => {
                tracing::debug!("THUMB: CMN Rd{} Rs{}", rd, rs);
                let data = rd_value.overflowing_add(rs_value);

                self.ro_set_nz_flags(data.0);
                let c_bit = data.1 as u8;
                let v_bit = i32::overflowing_add(rd_value as i32, rs_value as i32).1 as u8;
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);
            }

            // orr
            0xC => {
                tracing::debug!("THUMB: ORR Rd{} Rs{}", rd, rs);
                let data = rd_value | rs_value;
                self.ro_set_nz_flags(data);
                self.set_register_value(rd, data);
            }

            // mul
            0xD => {
                tracing::debug!("THUMB: MUL Rd{} Rs{}", rd, rs);
                let data = rd_value.overflowing_mul(rs_value).0;
                self.ro_set_nz_flags(data);
                self.set_register_value(rd, data);

                clk += mul_get_m(rd_value, true);
            }

            // bic
            0xE => {
                tracing::debug!("THUMB: BIC Rd{} Rs{}", rd, rs);
                let data = rd_value & !rs_value;
                self.ro_set_nz_flags(data);
                self.set_register_value(rd, data);
            }

            // mvn
            0xF => {
                tracing::debug!("THUMB: MVN Rd{} Rs{}", rd, rs);
                let data = !rs_value;
                self.ro_set_nz_flags(data);
                self.set_register_value(rd, data);
            }

            _ => {
                unreachable!()
            }
        }

        clk
    }

    fn ro_execute_hi_reg(
        &mut self,
        memory: &GBAMemory,
        opcode: u8,
        msbd: usize,
        msbs: usize,
        rs: usize,
        rd: usize,
    ) -> u32 {
        let mut clk: u32 = 0;

        let rd = msbd << 3 | rd;
        let rd_value = if rd == PC {
            self.registers.pc.wrapping_add(2)
        } else {
            self.get_register_value(rd)
        };

        let rs = msbs << 3 | rs;
        let rs_value = if rs == PC {
            self.registers.pc.wrapping_add(2)
        } else {
            self.get_register_value(rs)
        };

        match opcode {
            // add
            0b00 => {
                tracing::debug!("THUMB: ADD Rd{} Rs{}", rd, rs);

                let data = rd_value.wrapping_add(rs_value);
                if rd == PC {
                    clk += self.get_refill_clk(memory, data & !1);
                } else {
                    self.set_register_value(rd, data);
                }
            }

            // cmp
            0b01 => {
                tracing::debug!("THUMB: CMP Rd{} Rs{}", rd, rs);
                let tuple = rd_value.overflowing_sub(rs_value);
                let data = tuple.0;

                let n_bit = ((data >> 31) & 1) as u8;
                let z_bit = (data == 0) as u8;
                let c_bit = !tuple.1 as u8;
                let v_bit = i32::overflowing_sub(rd_value as i32, rs_value as i32).1 as u8;

                self.set_cpsr_bit(N_FLAG, n_bit);
                self.set_cpsr_bit(Z_FLAG, z_bit);
                self.set_cpsr_bit(C_FLAG, c_bit);
                self.set_cpsr_bit(V_FLAG, v_bit);
            }

            // mov
            0b10 => {
                tracing::debug!("THUMB: MOV Rd{} Rs{}", rd, rs);

                if rd == PC {
                    clk += self.get_refill_clk(memory, rs_value & !1);
                } else {
                    self.set_register_value(rd, rs_value);
                }
            }

            // bx
            0b11 => {
                tracing::debug!("THUMB: BX Rd{} Rs{}", rd, rs);

                let target = rs_value;
                if target & 1 == 0 {
                    // switch to ARM
                    self.set_cpsr_bit(T_FLAG, 0);
                    self.registers.pc = (target.wrapping_add(2)) & !3;
                } else {
                    // switch to THUMB
                    self.set_cpsr_bit(T_FLAG, 1);
                    self.registers.pc = target & !1;
                }

                clk += self.get_refill_clk(memory, target);
            }

            _ => {
                unreachable!();
            }
        }

        clk
    }
}

// THUMB load/store logic
impl Cpu {
    fn ls_execute_pcr(&mut self, memory: &mut GBAMemory, rd: usize, imm: u32) -> u32 {
        let pc_value = (self.registers.pc.wrapping_add(2)) & !2;
        let addr = pc_value.wrapping_add(imm);
        tracing::debug!("THUMB: LDR Rd{} [PC + imm:{} = {:08X}]", rd, imm, addr);

        let (data, clk) = memory.read32(addr);
        self.set_register_value(rd, data);

        // clk += 1S + 1N + 1I
        clk + 1
    }

    fn ls_execute_ro(
        &mut self,
        memory: &mut GBAMemory,
        opcode: u8,
        ro: usize,
        rb: usize,
        rd: usize,
    ) -> u32 {
        let offset = self.get_register_value(ro);

        let addr = self.get_register_value(rb).wrapping_add(offset);
        match opcode {
            // str
            0b00 => {
                tracing::debug!("THUMB: STR Rd{} [Rb{} + Ro{} = {:08X}]", rd, rb, ro, addr);
                let data = self.get_register_value(rd);

                let clk: u32 = memory.write32(addr, data);

                // clk += 2N
                clk
            }

            // strb
            0b01 => {
                tracing::debug!("THUMB: STRB Rd{} [Rb{} + Ro{} = {:08X}]", rd, rb, ro, addr);
                let data = self.get_register_value(rd) as u8;

                let clk: u32 = memory.write8(addr, data);

                // clk += 2N
                clk
            }

            // ldr
            0b10 => {
                tracing::debug!("THUMB: LDR Rd{} [Rb{} + Ro{} = {:08X}]", rd, rb, ro, addr);
                let (data, clk) = memory.read32(addr);
                let data = data.rotate_right(8 * (addr & 3));
                self.set_register_value(rd, data);

                // clk += 1S + 1N + 1I
                clk + 1
            }

            // ldrb
            0b11 => {
                tracing::debug!("THUMB: LDRB Rd{} [Rb{} + Ro{} = {:08X}]", rd, rb, ro, addr);
                let (data, clk) = memory.read8(addr);

                self.set_register_value(rd, data as u32);

                // clk += 1S + 1N + 1I
                clk + 1
            }

            _ => {
                unreachable!();
            }
        }
    }

    fn ls_execute_sh(
        &mut self,
        memory: &mut GBAMemory,
        opcode: u8,
        ro: usize,
        rb: usize,
        rd: usize,
    ) -> u32 {
        let ro_value = self.get_register_value(ro);
        let rb_value = self.get_register_value(rb);

        let addr = rb_value.wrapping_add(ro_value);
        match opcode {
            //STRH
            0b00 => {
                tracing::debug!("THUMB: STRH Rd{} [Rb{} + Ro{} = {:08X}]", rd, rb, ro, addr);
                let data = self.get_register_value(rd) as u16;

                let clk: u32 = memory.write16(addr, data);
                // clk += 2N
                clk
            }

            // LDSB
            0b01 => {
                tracing::debug!("THUMB: LDSB Rd{} [Rb{} + Ro{} = {:08X}]", rd, rb, ro, addr);
                let (read_data, clk) = memory.read8(addr);
                let data = read_data as i8 as i32 as u32;

                self.set_register_value(rd, data);
                // clk += 1S + 1N + 1I
                clk + 1
            }

            // LDRH
            0b10 => {
                tracing::debug!("THUMB: LDRH Rd{} [Rb{} + Ro{} = {:08X}]", rd, rb, ro, addr);
                let (data, clk) = memory.read16(addr);
                let data = if addr % 2 == 1 {
                    (data as u32).rotate_right(8)
                } else {
                    data as u32
                };

                self.set_register_value(rd, data);
                // clk += 1S + 1N + 1I
                clk + 1
            }

            // LDSH
            0b11 => {
                tracing::debug!("THUMB: LDSH Rd{} [Rb{} + Ro{} = {:08X}]", rd, rb, ro, addr);
                if addr % 2 == 1 {
                    let (read_data, clk) = memory.read8(addr);
                    let data = read_data as i8 as i32 as u32;

                    self.set_register_value(rd, data);
                    // clk += 1S + 1N + 1I
                    clk + 1
                } else {
                    let (read_data, clk) = memory.read16(addr);
                    let data = read_data as i16 as i32 as u32;

                    self.set_register_value(rd, data);
                    // clk += 1S + 1N + 1I
                    clk + 1
                }
            }

            _ => {
                unreachable!();
            }
        }
    }

    fn ls_execute_io(
        &mut self,
        memory: &mut GBAMemory,
        opcode: u8,
        imm: u32,
        rb: usize,
        rd: usize,
    ) -> u32 {
        let rb_value = self.get_register_value(rb);
        let word_addr = rb_value.wrapping_add(imm << 2);
        let byte_addr = rb_value.wrapping_add(imm);

        match opcode {
            // STR
            0b00 => {
                tracing::debug!(
                    "THUMB: STR Rd{} [Rb{} + imm:{} = {:08X}]",
                    rd,
                    rb,
                    imm,
                    word_addr
                );
                let data = self.get_register_value(rd);

                let clk: u32 = memory.write32(word_addr, data);

                // clk += 2N
                clk
            }

            // LDR
            0b01 => {
                tracing::debug!(
                    "THUMB: LDR Rd{} [Rb{} + imm:{} = {:08X}]",
                    rd,
                    rb,
                    imm,
                    word_addr
                );
                let (data, clk) = memory.read32(word_addr);
                let data = data.rotate_right(8 * (word_addr & 3));

                self.set_register_value(rd, data);

                // clk += 1N+1S+1I
                clk + 1
            }

            // STRB
            0b10 => {
                tracing::debug!(
                    "THUMB: STRB Rd{} [Rb{} + imm:{} = {:08X}]",
                    rd,
                    rb,
                    imm,
                    byte_addr
                );
                let data = self.get_register_value(rd);

                let clk: u32 = memory.write8(byte_addr, data as u8);

                // clk += 2N
                clk
            }

            // LDRB
            0b11 => {
                tracing::debug!(
                    "THUMB: LDRB Rd{} [Rb{} + imm:{} = {:08X}]",
                    rd,
                    rb,
                    imm,
                    byte_addr
                );
                let (data, clk) = memory.read8(byte_addr);

                self.set_register_value(rd, data as u32);

                // clk += 1N+1S+1I
                clk + 1
            }

            _ => {
                unreachable!();
            }
        }
    }

    fn ls_execute_h(
        &mut self,
        memory: &mut GBAMemory,
        opcode: u8,
        imm: u32,
        rb: usize,
        rd: usize,
    ) -> u32 {
        let addr = self.get_register_value(rb).wrapping_add(imm);
        match opcode {
            // strh
            0 => {
                tracing::debug!(
                    "THUMB: STRH Rd{} [Rb{} + imm:{} = {:08X}]",
                    rd,
                    rb,
                    imm,
                    addr
                );
                let data = self.get_register_value(rd) as u16;

                let clk: u32 = memory.write16(addr, data);

                // clk += 2N
                clk
            }

            // ldrh
            1 => {
                tracing::debug!(
                    "THUMB: LDRH Rd{} [Rb{} + imm:{} = {:08X}]",
                    rd,
                    rb,
                    imm,
                    addr
                );
                let (data, clk) = memory.read16(addr);
                let data = if !addr.is_multiple_of(2) {
                    (data as u32).rotate_right(8)
                } else {
                    data as u32
                };

                self.set_register_value(rd, data);

                // clk += 1S+1N+1I
                clk + 1
            }

            _ => {
                unreachable!();
            }
        }
    }

    fn ls_execute_spr(&mut self, memory: &mut GBAMemory, opcode: u8, rd: usize, imm: u32) -> u32 {
        let addr = self.get_register_value(SP).wrapping_add(imm);
        match opcode {
            // str
            0 => {
                tracing::debug!("THUMB: STR Rd{} [SP + imm:{} = {:08X}]", rd, imm, addr);
                let data = self.get_register_value(rd);

                let clk: u32 = memory.write32(addr, data);

                // clk += 2N
                clk
            }

            // ldr
            1 => {
                tracing::debug!("THUMB: LDR Rd{} [SP + imm:{} = {:08X}]", rd, imm, addr);
                let (data, clk) = memory.read32(addr);
                let data = data.rotate_right(8 * (addr & 3));

                self.set_register_value(rd, data);

                // clk += 1S + 1N + 1I
                clk + 1
            }

            _ => {
                unreachable!();
            }
        }
    }
}

// THUMB Memory Addressing
impl Cpu {
    fn ma_execute_ra(&mut self, opcode: u8, rd: usize, imm: u32) -> u32 {
        match opcode {
            // add rd, pc, imm
            0 => {
                tracing::debug!("THUMB: ADD Rd{} PC imm{}", rd, imm);
                let data = ((self.registers.pc.wrapping_add(2)) & !2).wrapping_add(imm);

                self.set_register_value(rd, data);
            }

            // add rd, sp, imm
            1 => {
                tracing::debug!("THUMB: ADD Rd{} SP imm{}", rd, imm);
                let data = self.get_register_value(SP).wrapping_add(imm);

                self.set_register_value(rd, data);
            }

            _ => {
                unreachable!();
            }
        }

        0
    }

    fn ma_execute_spo(&mut self, opcode: u8, imm: u32) -> u32 {
        let sp_value = self.get_register_value(SP);

        let data = match opcode {
            // add sp, imm
            0 => {
                tracing::debug!("THUMB: ADD SP imm{}", imm);
                sp_value.wrapping_add(imm)
            }

            // sub sp, imm
            1 => {
                tracing::debug!("THUMB: ADD SP imm{}", imm);
                sp_value.wrapping_sub(imm)
            }

            _ => {
                unreachable!();
            }
        };

        self.set_register_value(SP, data);

        0
    }
}

// THUMB Multiple Load Store
impl Cpu {
    fn mls_exec_pp(
        &mut self,
        memory: &mut GBAMemory,
        opcode: u8,
        pc_lr: u8,
        rlist: &mut Vec<usize>,
    ) -> u32 {
        let mut clk: u32 = 0;

        match opcode {
            // push
            0 => {
                tracing::debug!(
                    "THUMB: PUSH rlist:{:?}{}",
                    rlist,
                    if pc_lr == 1 {
                        "LR"
                    } else {
                        ""
                    }
                );
                if pc_lr == 1 {
                    rlist.push(LR);
                }
                for &reg in rlist.iter().rev() {
                    let data = self.get_register_value(reg);
                    let addr = self.get_register_value(SP).wrapping_sub(4);
                    clk += memory.write32(addr, data);

                    self.set_register_value(SP, addr);
                }
            }
            // pop
            1 => {
                tracing::debug!(
                    "THUMB: POP rlist:{:?}{}",
                    rlist,
                    if pc_lr == 1 {
                        "LR"
                    } else {
                        ""
                    }
                );
                if pc_lr == 1 {
                    rlist.push(PC);
                }

                for &reg in rlist.iter() {
                    let addr = self.get_register_value(SP);
                    let (data, mut io_clk) = memory.read32(addr);
                    let data = if reg == PC {
                        io_clk += self.get_refill_clk(memory, data);
                        data & !1
                    } else {
                        data
                    };

                    clk += io_clk;

                    self.set_register_value(reg, data);

                    self.set_register_value(SP, addr.wrapping_add(4));
                }
                clk += 1;
            }

            _ => {
                unreachable!();
            }
        }

        clk
    }

    fn mls_exec_mls(
        &mut self,
        memory: &mut GBAMemory,
        opcode: u8,
        rb: usize,
        rlist: &mut Vec<usize>,
    ) -> u32 {
        let mut clk: u32 = 0;

        let empty = rlist.is_empty();
        if empty {
            rlist.push(PC);
        }

        match opcode {
            // stmia
            0 => {
                tracing::debug!(target: targets::THUMB, "STMIA Rb{} rlist:{:?}", rb, rlist);
                let init_addr = self.get_register_value(rb);
                let mut addr = init_addr;
                let end_base_value = if empty {
                    init_addr.wrapping_add(0x40)
                } else {
                    init_addr.wrapping_add(4 * rlist.len() as u32)
                };

                for (i, &reg) in rlist.iter().enumerate() {
                    let data = if reg == PC {
                        self.registers.pc.wrapping_add(4)
                    } else if reg == rb {
                        if i == 0 {
                            init_addr
                        } else {
                            end_base_value
                        }
                    } else {
                        self.get_register_value(reg)
                    };

                    clk += memory.write32(addr, data);
                    addr = addr.wrapping_add(4);
                }

                self.set_register_value(rb, end_base_value);
            }

            // ldmia
            1 => {
                tracing::debug!("THUMB: LDMIA Rb{} rlist:{:?}", rb, rlist);
                let init_addr = self.get_register_value(rb);
                let mut addr = init_addr;

                let end_base_value = if empty {
                    init_addr.wrapping_add(0x40)
                } else {
                    init_addr.wrapping_add(4 * rlist.len() as u32)
                };

                for &reg in rlist.iter() {
                    let (data, mut io_clk) = memory.read32(addr);
                    let data = if reg == PC {
                        io_clk += self.get_refill_clk(memory, data);
                        data & !1
                    } else {
                        data
                    };

                    clk += io_clk;

                    self.set_register_value(reg, data);
                    addr = addr.wrapping_add(4);
                }

                if !rlist.contains(&rb) {
                    self.set_register_value(rb, end_base_value);
                }

                clk += 1;
            }

            _ => {
                unreachable!();
            }
        }

        clk
    }
}

// THUMB Jumps and Calls
impl Cpu {
    fn jc_execute_cb(&mut self, memory: &GBAMemory, cond: bool, offset: u32) -> u32 {
        if !cond {
            return 0;
        }
        let dest = self.registers.pc.wrapping_add(2).wrapping_add(offset) & !1;
        self.registers.pc = dest;

        self.get_refill_clk(memory, dest)
    }
}
