//! C64 SID (PSID) file import.
//!
//! PSID files contain 6502 player code and data rather than notes. LoomTrak
//! runs the player in a small built-in 6502 emulator, captures the SID
//! register state at the native frame rate (50 Hz PAL / 60 Hz NTSC), and
//! translates those frames into tracker patterns using live ChipTune/SID
//! instruments and `Yxx`/`Zxx` automation.

use std::collections::HashMap;

use crate::error::{format_err, Result};
use crate::model::*;

const PSID_HEADER_LEN: usize = 0x76;
const PSID_V2_HEADER_LEN: usize = 0x7c;

/// Parsed PSID header and payload location.
#[derive(Clone, Debug)]
pub struct SidHeader {
    pub version: u16,
    pub data_offset: u16,
    pub load_addr: u16,
    pub init_addr: u16,
    pub play_addr: u16,
    pub songs: u16,
    pub start_song: u16,
    pub speed: u32,
    pub name: String,
    pub author: String,
    pub released: String,
    pub flags: u16,
    pub pal: bool,
    pub model_8580: bool,
}

impl SidHeader {
    pub fn default_hz(&self) -> u32 {
        if self.pal {
            50
        } else {
            60
        }
    }

    /// Playback frame rate for a 0-based subtune index.
    pub fn tune_hz(&self, tune: usize) -> u32 {
        let cia = self.speed != 0 && tune < 32 && (self.speed & (1 << tune)) != 0;
        if cia {
            60
        } else {
            self.default_hz()
        }
    }
}

fn read_cstr(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

/// Parse a PSID/RSID header. RSID files are rejected because they require the
/// copyrighted C64 KERNAL/BASIC ROMs.
pub fn parse_psid(data: &[u8]) -> Result<(SidHeader, &[u8])> {
    if data.len() < PSID_HEADER_LEN {
        return format_err("truncated SID file (missing PSID header)");
    }
    let rsid = &data[0..4] == b"RSID";
    if &data[0..4] != b"PSID" && !rsid {
        return format_err("not a PSID/RSID SID file");
    }
    if rsid {
        return Err(crate::error::Ft2Error::Unsupported(
            "RSID files require C64 KERNAL/BASIC ROMs and are not supported; convert to PSID first"
                .into(),
        ));
    }
    let u16_at = |off: usize| u16::from_be_bytes([data[off], data[off + 1]]);
    let version = u16_at(4);
    let data_offset = u16_at(6) as usize;
    let load_addr = u16_at(8);
    let init_addr = u16_at(10);
    let play_addr = u16_at(12);
    let songs = u16_at(14).max(1);
    let start_song = u16_at(16).clamp(1, songs);
    let speed = u32::from_be_bytes([data[18], data[19], data[20], data[21]]);
    let name = read_cstr(&data[22..54]);
    let author = read_cstr(&data[54..86]);
    let released = read_cstr(&data[86..118]);
    let flags = if version >= 2 && data.len() >= PSID_V2_HEADER_LEN {
        u16_at(118)
    } else {
        0
    };
    if data_offset < PSID_HEADER_LEN || data_offset > data.len() {
        return format_err(format!(
            "invalid PSID data offset {data_offset:#x} (file is {} bytes)",
            data.len()
        ));
    }
    let mut payload_start = data_offset;
    let load_addr = if load_addr == 0 {
        if payload_start + 2 > data.len() {
            return format_err("truncated PSID load address");
        }
        let addr = u16::from_le_bytes([data[payload_start], data[payload_start + 1]]);
        payload_start += 2;
        addr
    } else {
        load_addr
    };
    if payload_start > data.len() {
        return format_err("truncated PSID payload");
    }
    let payload = &data[payload_start..];
    if payload.is_empty() {
        return format_err("PSID file contains no player data");
    }
    if load_addr as usize + payload.len() > 0x10000 {
        return format_err("PSID payload does not fit in 64 KiB C64 memory");
    }
    // PSID v2NG flags bits 2-3: clock (1=PAL, 2=NTSC); bits 4-5: model
    // (1=6581, 2=8580). Zero/unset means safe defaults (PAL 6581).
    let clock_code = (flags >> 2) & 3;
    let pal = clock_code != 2;
    let model_code = (flags >> 4) & 3;
    let model_8580 = model_code == 2;
    Ok((
        SidHeader {
            version,
            data_offset: data_offset as u16,
            load_addr,
            init_addr,
            play_addr,
            songs,
            start_song,
            speed,
            name,
            author,
            released,
            flags,
            pal,
            model_8580,
        },
        payload,
    ))
}

/// A captured SID frame: the 25 write-only SID registers ($D400-$D418)
/// immediately after one call to the player's play routine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SidFrame {
    pub regs: [u8; 25],
}

/// Compact 6502 emulator used to run PSID player code.
struct C64Player {
    ram: Vec<u8>,
    sid: [u8; 25],
    a: u8,
    x: u8,
    y: u8,
    sp: u8,
    pc: u16,
    p: u8,
    cycles: u64,
    sentinel: u16,
    raster_cycle: u32,
    noise_state: u32,
    write_count: u32,
    /// Incremental XOR hash of the whole 64 KiB RAM image, updated on writes
    /// so loop detection does not need to rescan memory every frame.
    ram_hash: u64,
}

const FLAG_N: u8 = 0x80;
const FLAG_V: u8 = 0x40;
const FLAG_U: u8 = 0x20;
const FLAG_B: u8 = 0x10;
const FLAG_D: u8 = 0x08;
const FLAG_I: u8 = 0x04;
const FLAG_Z: u8 = 0x02;
const FLAG_C: u8 = 0x01;

fn ram_cell_hash(addr: u16, val: u8) -> u64 {
    let mut x = ((addr as u64) << 8) ^ (val as u64);
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

impl C64Player {
    fn new(load_addr: u16, payload: &[u8], play_addr: u16) -> Self {
        let mut ram = vec![0u8; 0x10000];
        let start = load_addr as usize;
        ram[start..start + payload.len()].copy_from_slice(payload);
        // Pick a synthetic return address in free RAM that is not covered by
        // the loaded player image, the stack page or the zero page.
        let mut sentinel = 0u16;
        for cand in (0x0200u16..=0xFFEF).rev() {
            let c = cand as usize;
            if c >= start && c < start + payload.len() {
                continue;
            }
            if c < 0x0200 || (0xD000..=0xDFFF).contains(&c) {
                continue;
            }
            sentinel = cand;
            break;
        }
        // Store RTS only if a free RAM address was actually found (avoid
        // overwriting player code/data on full 64 KB images).
        if sentinel != 0 {
            ram[sentinel as usize] = 0x60;
        }
        let _ = play_addr;
        let mut ram_hash = 0u64;
        for (addr, &b) in ram.iter().enumerate() {
            ram_hash ^= ram_cell_hash(addr as u16, b);
        }
        C64Player {
            ram,
            sid: [0; 25],
            a: 0,
            x: 0,
            y: 0,
            sp: 0xFD,
            pc: 0,
            p: FLAG_U | FLAG_I,
            cycles: 0,
            sentinel,
            raster_cycle: 0,
            noise_state: 0x7ffff8,
            write_count: 0,
            ram_hash,
        }
    }

    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0xD012 => ((self.raster_cycle / 63) % 312) as u8,
            0xD400..=0xD41F => {
                let off = (addr - 0xD400) as usize;
                match off {
                    0x1B => {
                        // OSC3/random read: simple deterministic LFSR byte.
                        let bit = ((self.noise_state >> 22) ^ (self.noise_state >> 17)) & 1;
                        self.noise_state = ((self.noise_state << 1) | bit) & 0x7fffff;
                        (self.noise_state >> 15) as u8
                    }
                    0x1C => ((self.cycles / 97) & 0xFF) as u8,
                    _ if off < 25 => self.sid[off],
                    _ => 0,
                }
            }
            // Multi-SID chips ($D420..=$D7FF) are not emulated; avoid aliasing
            // them onto SID #1.
            0xD420..=0xD7FF => 0,
            _ => self.ram[addr as usize],
        }
    }

    fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0xD400..=0xD41F => {
                let off = (addr - 0xD400) as usize;
                if off < 25 {
                    self.sid[off] = val;
                    self.write_count = self.write_count.wrapping_add(1);
                }
            }
            0xD420..=0xD7FF => {}
            _ => {
                let slot = &mut self.ram[addr as usize];
                if *slot != val {
                    self.ram_hash ^= ram_cell_hash(addr, *slot) ^ ram_cell_hash(addr, val);
                    *slot = val;
                }
            }
        }
    }

    fn read16(&mut self, addr: u16) -> u16 {
        let lo = self.read(addr) as u16;
        let hi = self.read(addr.wrapping_add(1)) as u16;
        lo | (hi << 8)
    }

    fn fetch(&mut self) -> u8 {
        let v = self.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    fn fetch16(&mut self) -> u16 {
        let lo = self.fetch() as u16;
        let hi = self.fetch() as u16;
        lo | (hi << 8)
    }

    fn push(&mut self, val: u8) {
        self.write(0x0100 | self.sp as u16, val);
        self.sp = self.sp.wrapping_sub(1);
    }

    fn pop(&mut self) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        self.read(0x0100 | self.sp as u16)
    }

    fn set_flag(&mut self, flag: u8, on: bool) {
        if on {
            self.p |= flag;
        } else {
            self.p &= !flag;
        }
    }

    fn set_nz(&mut self, val: u8) {
        self.set_flag(FLAG_Z, val == 0);
        self.set_flag(FLAG_N, val & 0x80 != 0);
    }

    fn zp_addr(&mut self) -> u16 {
        self.fetch() as u16
    }

    fn zp_read16(&mut self, addr: u16) -> u16 {
        let lo = self.read(addr) as u16;
        let hi_addr = addr.wrapping_add(1) & 0x00FF;
        let hi = self.read(hi_addr) as u16;
        lo | (hi << 8)
    }

    fn abs_read(&mut self) -> (u16, bool) {
        let a = self.fetch16();
        (a, false)
    }

    fn abs_idx(&mut self, idx: u8, read_access: bool) -> (u16, bool) {
        let base = self.fetch16();
        let addr = base.wrapping_add(idx as u16);
        let crossed = (base & 0xFF00) != (addr & 0xFF00);
        (addr, crossed && read_access)
    }

    fn ind_idx(&mut self, idx: u8, read_access: bool) -> (u16, bool) {
        let zp = self.fetch() as u16;
        let base = self.zp_read16(zp);
        let addr = base.wrapping_add(idx as u16);
        let crossed = (base & 0xFF00) != (addr & 0xFF00);
        (addr, crossed && read_access)
    }

    fn ind_x(&mut self) -> u16 {
        let zp = self.fetch().wrapping_add(self.x) as u16;
        self.zp_read16(zp)
    }

    fn branch(&mut self, cond: bool) -> u64 {
        let off = self.fetch() as i8;
        if cond {
            let old = self.pc;
            self.pc = self.pc.wrapping_add(off as u16);
            if (old & 0xFF00) != (self.pc & 0xFF00) {
                4
            } else {
                3
            }
        } else {
            2
        }
    }

    fn cmp(&mut self, reg: u8, val: u8) {
        let r = reg.wrapping_sub(val);
        self.set_flag(FLAG_C, reg >= val);
        self.set_nz(r);
    }

    fn asl(&mut self, val: u8) -> u8 {
        self.set_flag(FLAG_C, val & 0x80 != 0);
        let r = val << 1;
        self.set_nz(r);
        r
    }

    fn lsr(&mut self, val: u8) -> u8 {
        self.set_flag(FLAG_C, val & 1 != 0);
        let r = val >> 1;
        self.set_nz(r);
        r
    }

    fn rol(&mut self, val: u8) -> u8 {
        let old_c = if self.p & FLAG_C != 0 { 1 } else { 0 };
        self.set_flag(FLAG_C, val & 0x80 != 0);
        let r = (val << 1) | old_c;
        self.set_nz(r);
        r
    }

    fn ror(&mut self, val: u8) -> u8 {
        let old_c = if self.p & FLAG_C != 0 { 0x80 } else { 0 };
        self.set_flag(FLAG_C, val & 1 != 0);
        let r = (val >> 1) | old_c;
        self.set_nz(r);
        r
    }

    fn adc(&mut self, val: u8) {
        let carry = if self.p & FLAG_C != 0 { 1u16 } else { 0 };
        if self.p & FLAG_D != 0 {
            let mut lo = (self.a & 0x0F) as u16 + (val & 0x0F) as u16 + carry;
            if lo > 9 {
                lo += 6;
            }
            let mut hi = (self.a >> 4) as u16 + (val >> 4) as u16 + (lo >> 4);
            let res_hi = (hi as u8) << 4;
            let overflow = (!(self.a ^ val) & (self.a ^ res_hi)) & 0x80 != 0;
            if hi > 9 {
                hi += 6;
            }
            self.a = ((lo & 0x0F) | ((hi & 0x0F) << 4)) as u8;
            self.set_flag(FLAG_C, hi > 0x0F);
            self.set_nz(self.a);
            self.set_flag(FLAG_V, overflow);
        } else {
            let sum = self.a as u16 + val as u16 + carry;
            let r = sum as u8;
            let overflow = (!(self.a ^ val) & (self.a ^ r) & 0x80) != 0;
            self.set_flag(FLAG_C, sum > 0xFF);
            self.set_flag(FLAG_V, overflow);
            self.a = r;
            self.set_nz(r);
        }
    }

    fn sbc(&mut self, val: u8) {
        // Standard 6502 SBC is ADC with inverted operand; in decimal mode
        // implement the usual BCD correction.
        if self.p & FLAG_D != 0 {
            let borrow = if self.p & FLAG_C == 0 { 1i16 } else { 0 };
            let mut lo = (self.a & 0x0F) as i16 - (val & 0x0F) as i16 - borrow;
            let mut hi = (self.a >> 4) as i16 - (val >> 4) as i16;
            if lo < 0 {
                lo -= 6;
                hi -= 1;
            }
            if hi < 0 {
                hi -= 6;
            }
            let r = ((lo & 0x0F) | ((hi & 0x0F) << 4)) as u8;
            let overflow = ((self.a ^ val) & (self.a ^ r) & 0x80) != 0;
            self.set_flag(FLAG_C, hi >= 0);
            self.set_flag(FLAG_V, overflow);
            self.a = r;
            self.set_nz(r);
        } else {
            let borrow = if self.p & FLAG_C != 0 { 0i16 } else { 1 };
            let diff = self.a as i16 - val as i16 - borrow;
            let r = diff as u8;
            let overflow = ((self.a ^ val) & (self.a ^ r) & 0x80) != 0;
            self.set_flag(FLAG_C, diff >= 0);
            self.set_flag(FLAG_V, overflow);
            self.a = r;
            self.set_nz(r);
        }
    }

    /// Execute one instruction. Returns false if it reached the sentinel.
    fn step(&mut self) -> bool {
        if self.pc == self.sentinel {
            return false;
        }
        let opcode = self.fetch();
        let mut extra = 0u64;
        match opcode {
            // ---- ORA ----
            0x09 => {
                let v = self.fetch();
                self.a |= v;
                self.set_nz(self.a);
                extra += 2;
            }
            0x05 => {
                let a = self.zp_addr();
                self.a |= self.read(a);
                self.set_nz(self.a);
                extra += 3;
            }
            0x15 => {
                let a = self.zp_addr().wrapping_add(self.x as u16) & 0xFF;
                self.a |= self.read(a);
                self.set_nz(self.a);
                extra += 4;
            }
            0x0D => {
                let (a, _) = self.abs_read();
                self.a |= self.read(a);
                self.set_nz(self.a);
                extra += 4;
            }
            0x1D => {
                let (a, c) = self.abs_idx(self.x, true);
                self.a |= self.read(a);
                self.set_nz(self.a);
                extra += 4 + c as u64;
            }
            0x19 => {
                let (a, c) = self.abs_idx(self.y, true);
                self.a |= self.read(a);
                self.set_nz(self.a);
                extra += 4 + c as u64;
            }
            0x01 => {
                let a = self.ind_x();
                self.a |= self.read(a);
                self.set_nz(self.a);
                extra += 6;
            }
            0x11 => {
                let (a, c) = self.ind_idx(self.y, true);
                self.a |= self.read(a);
                self.set_nz(self.a);
                extra += 5 + c as u64;
            }
            // ---- AND ----
            0x29 | 0x25 | 0x35 | 0x2D | 0x3D | 0x39 | 0x21 | 0x31 => {
                let (v, cyc) = self.operand_for_group(opcode);
                self.a &= v;
                self.set_nz(self.a);
                extra += cyc;
            }
            // ---- EOR ----
            0x49 | 0x45 | 0x55 | 0x4D | 0x5D | 0x59 | 0x41 | 0x51 => {
                let (v, cyc) = self.operand_for_group(opcode);
                self.a ^= v;
                self.set_nz(self.a);
                extra += cyc;
            }
            // ---- ADC ----
            0x69 | 0x65 | 0x75 | 0x6D | 0x7D | 0x79 | 0x61 | 0x71 => {
                let (v, cyc) = self.operand_for_group(opcode);
                self.adc(v);
                extra += cyc;
            }
            // ---- LDA ----
            0xA9 | 0xA5 | 0xB5 | 0xAD | 0xBD | 0xB9 | 0xA1 | 0xB1 => {
                let (v, cyc) = self.operand_for_group(opcode);
                self.a = v;
                self.set_nz(v);
                extra += cyc;
            }
            // ---- CMP ----
            0xC9 | 0xC5 | 0xD5 | 0xCD | 0xDD | 0xD9 | 0xC1 | 0xD1 => {
                let (v, cyc) = self.operand_for_group(opcode);
                self.cmp(self.a, v);
                extra += cyc;
            }
            // ---- SBC ----
            0xE9 | 0xE5 | 0xF5 | 0xED | 0xFD | 0xF9 | 0xE1 | 0xF1 => {
                let (v, cyc) = self.operand_for_group(opcode);
                self.sbc(v);
                extra += cyc;
            }
            // ---- STA ----
            0x85 => {
                let a = self.zp_addr();
                self.write(a, self.a);
                extra += 3;
            }
            0x95 => {
                let a = self.zp_addr().wrapping_add(self.x as u16) & 0xFF;
                self.write(a, self.a);
                extra += 4;
            }
            0x8D => {
                let a = self.fetch16();
                self.write(a, self.a);
                extra += 4;
            }
            0x9D => {
                let a = self.fetch16().wrapping_add(self.x as u16);
                self.write(a, self.a);
                extra += 5;
            }
            0x99 => {
                let a = self.fetch16().wrapping_add(self.y as u16);
                self.write(a, self.a);
                extra += 5;
            }
            0x81 => {
                let a = self.ind_x();
                self.write(a, self.a);
                extra += 6;
            }
            0x91 => {
                let a = self.ind_idx(self.y, false).0;
                self.write(a, self.a);
                extra += 6;
            }
            // ---- LDX ----
            0xA2 => {
                self.x = self.fetch();
                self.set_nz(self.x);
                extra += 2;
            }
            0xA6 => {
                let a = self.zp_addr();
                self.x = self.read(a);
                self.set_nz(self.x);
                extra += 3;
            }
            0xB6 => {
                let a = self.zp_addr().wrapping_add(self.y as u16) & 0xFF;
                self.x = self.read(a);
                self.set_nz(self.x);
                extra += 4;
            }
            0xAE => {
                let (a, _) = self.abs_read();
                self.x = self.read(a);
                self.set_nz(self.x);
                extra += 4;
            }
            0xBE => {
                let (a, c) = self.abs_idx(self.y, true);
                self.x = self.read(a);
                self.set_nz(self.x);
                extra += 4 + c as u64;
            }
            // ---- LDY ----
            0xA0 => {
                self.y = self.fetch();
                self.set_nz(self.y);
                extra += 2;
            }
            0xA4 => {
                let a = self.zp_addr();
                self.y = self.read(a);
                self.set_nz(self.y);
                extra += 3;
            }
            0xB4 => {
                let a = self.zp_addr().wrapping_add(self.x as u16) & 0xFF;
                self.y = self.read(a);
                self.set_nz(self.y);
                extra += 4;
            }
            0xAC => {
                let (a, _) = self.abs_read();
                self.y = self.read(a);
                self.set_nz(self.y);
                extra += 4;
            }
            0xBC => {
                let (a, c) = self.abs_idx(self.x, true);
                self.y = self.read(a);
                self.set_nz(self.y);
                extra += 4 + c as u64;
            }
            // ---- STX ----
            0x86 => {
                let a = self.zp_addr();
                self.write(a, self.x);
                extra += 3;
            }
            0x96 => {
                let a = self.zp_addr().wrapping_add(self.y as u16) & 0xFF;
                self.write(a, self.x);
                extra += 4;
            }
            0x8E => {
                let a = self.fetch16();
                self.write(a, self.x);
                extra += 4;
            }
            // ---- STY ----
            0x84 => {
                let a = self.zp_addr();
                self.write(a, self.y);
                extra += 3;
            }
            0x94 => {
                let a = self.zp_addr().wrapping_add(self.x as u16) & 0xFF;
                self.write(a, self.y);
                extra += 4;
            }
            0x8C => {
                let a = self.fetch16();
                self.write(a, self.y);
                extra += 4;
            }
            // ---- CPX / CPY ----
            0xE0 => {
                let v = self.fetch();
                self.cmp(self.x, v);
                extra += 2;
            }
            0xE4 => {
                let a = self.zp_addr();
                let v = self.read(a);
                self.cmp(self.x, v);
                extra += 3;
            }
            0xEC => {
                let (a, _) = self.abs_read();
                let v = self.read(a);
                self.cmp(self.x, v);
                extra += 4;
            }
            0xC0 => {
                let v = self.fetch();
                self.cmp(self.y, v);
                extra += 2;
            }
            0xC4 => {
                let a = self.zp_addr();
                let v = self.read(a);
                self.cmp(self.y, v);
                extra += 3;
            }
            0xCC => {
                let (a, _) = self.abs_read();
                let v = self.read(a);
                self.cmp(self.y, v);
                extra += 4;
            }
            // ---- BIT ----
            0x24 => {
                let a = self.zp_addr();
                let v = self.read(a);
                self.set_flag(FLAG_Z, (self.a & v) == 0);
                self.set_flag(FLAG_N, v & 0x80 != 0);
                self.set_flag(FLAG_V, v & 0x40 != 0);
                extra += 3;
            }
            0x2C => {
                let (a, _) = self.abs_read();
                let v = self.read(a);
                self.set_flag(FLAG_Z, (self.a & v) == 0);
                self.set_flag(FLAG_N, v & 0x80 != 0);
                self.set_flag(FLAG_V, v & 0x40 != 0);
                extra += 4;
            }
            // ---- Branches ----
            0x10 => extra += self.branch(self.p & FLAG_N == 0),
            0x30 => extra += self.branch(self.p & FLAG_N != 0),
            0x50 => extra += self.branch(self.p & FLAG_V == 0),
            0x70 => extra += self.branch(self.p & FLAG_V != 0),
            0x90 => extra += self.branch(self.p & FLAG_C == 0),
            0xB0 => extra += self.branch(self.p & FLAG_C != 0),
            0xD0 => extra += self.branch(self.p & FLAG_Z == 0),
            0xF0 => extra += self.branch(self.p & FLAG_Z != 0),
            // ---- Jumps / calls ----
            0x4C => {
                self.pc = self.fetch16();
                extra += 3;
            }
            0x6C => {
                let ptr = self.fetch16();
                let lo = self.read(ptr) as u16;
                let hi_addr = (ptr & 0xFF00) | (ptr.wrapping_add(1) & 0x00FF);
                let hi = self.read(hi_addr) as u16;
                self.pc = lo | (hi << 8);
                extra += 5;
            }
            0x20 => {
                let target = self.fetch16();
                let ret = self.pc.wrapping_sub(1);
                self.push((ret >> 8) as u8);
                self.push((ret & 0xFF) as u8);
                self.pc = target;
                extra += 6;
            }
            0x60 => {
                let lo = self.pop() as u16;
                let hi = self.pop() as u16;
                self.pc = (lo | (hi << 8)).wrapping_add(1);
                extra += 6;
            }
            0x40 => {
                self.p = (self.pop() & !FLAG_B) | FLAG_U;
                let lo = self.pop() as u16;
                let hi = self.pop() as u16;
                self.pc = lo | (hi << 8);
                extra += 6;
            }
            0x00 => {
                // BRK: push PC+1 and status with B, then jump via IRQ vector.
                self.pc = self.pc.wrapping_add(1);
                self.push((self.pc >> 8) as u8);
                self.push((self.pc & 0xFF) as u8);
                self.push(self.p | FLAG_B | FLAG_U);
                self.p |= FLAG_I;
                self.pc = self.read16(0xFFFE);
                extra += 7;
            }
            // ---- Stack / flags / transfers ----
            0x48 => {
                self.push(self.a);
                extra += 3;
            }
            0x68 => {
                self.a = self.pop();
                self.set_nz(self.a);
                extra += 4;
            }
            0x08 => {
                self.push(self.p | FLAG_B | FLAG_U);
                extra += 3;
            }
            0x28 => {
                self.p = (self.pop() & !FLAG_B) | FLAG_U;
                extra += 4;
            }
            0x18 => {
                self.p &= !FLAG_C;
                extra += 2;
            }
            0x38 => {
                self.p |= FLAG_C;
                extra += 2;
            }
            0x58 => {
                self.p &= !FLAG_I;
                extra += 2;
            }
            0x78 => {
                self.p |= FLAG_I;
                extra += 2;
            }
            0xB8 => {
                self.p &= !FLAG_V;
                extra += 2;
            }
            0xD8 => {
                self.p &= !FLAG_D;
                extra += 2;
            }
            0xF8 => {
                self.p |= FLAG_D;
                extra += 2;
            }
            0xAA => {
                self.x = self.a;
                self.set_nz(self.x);
                extra += 2;
            }
            0x8A => {
                self.a = self.x;
                self.set_nz(self.a);
                extra += 2;
            }
            0xA8 => {
                self.y = self.a;
                self.set_nz(self.y);
                extra += 2;
            }
            0x98 => {
                self.a = self.y;
                self.set_nz(self.a);
                extra += 2;
            }
            0xBA => {
                self.x = self.sp;
                self.set_nz(self.x);
                extra += 2;
            }
            0x9A => {
                self.sp = self.x;
                extra += 2;
            }
            0xE8 => {
                self.x = self.x.wrapping_add(1);
                self.set_nz(self.x);
                extra += 2;
            }
            0xCA => {
                self.x = self.x.wrapping_sub(1);
                self.set_nz(self.x);
                extra += 2;
            }
            0xC8 => {
                self.y = self.y.wrapping_add(1);
                self.set_nz(self.y);
                extra += 2;
            }
            0x88 => {
                self.y = self.y.wrapping_sub(1);
                self.set_nz(self.y);
                extra += 2;
            }
            0xEA => extra += 2,
            // ---- Shifts / rotates / inc / dec ----
            0x0A => {
                self.a = self.asl(self.a);
                extra += 2;
            }
            0x4A => {
                self.a = self.lsr(self.a);
                extra += 2;
            }
            0x2A => {
                self.a = self.rol(self.a);
                extra += 2;
            }
            0x6A => {
                self.a = self.ror(self.a);
                extra += 2;
            }
            0x06 | 0x16 | 0x0E | 0x1E => {
                let (a, _) = self.rmw_addr(opcode);
                let v = self.read(a);
                let r = self.asl(v);
                self.write(a, r);
                extra += if opcode == 0x06 {
                    5
                } else if opcode == 0x16 {
                    6
                } else if opcode == 0x0E {
                    6
                } else {
                    7
                };
            }
            0x46 | 0x56 | 0x4E | 0x5E => {
                let (a, _) = self.rmw_addr(opcode);
                let v = self.read(a);
                let r = self.lsr(v);
                self.write(a, r);
                extra += if opcode == 0x46 {
                    5
                } else if opcode == 0x56 {
                    6
                } else if opcode == 0x4E {
                    6
                } else {
                    7
                };
            }
            0x26 | 0x36 | 0x2E | 0x3E => {
                let (a, _) = self.rmw_addr(opcode);
                let v = self.read(a);
                let r = self.rol(v);
                self.write(a, r);
                extra += if opcode == 0x26 {
                    5
                } else if opcode == 0x36 {
                    6
                } else if opcode == 0x2E {
                    6
                } else {
                    7
                };
            }
            0x66 | 0x76 | 0x6E | 0x7E => {
                let (a, _) = self.rmw_addr(opcode);
                let v = self.read(a);
                let r = self.ror(v);
                self.write(a, r);
                extra += if opcode == 0x66 {
                    5
                } else if opcode == 0x76 {
                    6
                } else if opcode == 0x6E {
                    6
                } else {
                    7
                };
            }
            0xE6 | 0xF6 | 0xEE | 0xFE => {
                let (a, _) = self.rmw_addr(opcode);
                let r = self.read(a).wrapping_add(1);
                self.write(a, r);
                self.set_nz(r);
                extra += if opcode == 0xE6 {
                    5
                } else if opcode == 0xF6 {
                    6
                } else if opcode == 0xEE {
                    6
                } else {
                    7
                };
            }
            0xC6 | 0xD6 | 0xCE | 0xDE => {
                let (a, _) = self.rmw_addr(opcode);
                let r = self.read(a).wrapping_sub(1);
                self.write(a, r);
                self.set_nz(r);
                extra += if opcode == 0xC6 {
                    5
                } else if opcode == 0xD6 {
                    6
                } else if opcode == 0xCE {
                    6
                } else {
                    7
                };
            }
            // ---- Common undocumented opcodes used by some players ----
            // NOPs
            0x1A | 0x3A | 0x5A | 0x7A | 0xDA | 0xFA => extra += 2,
            0x80 | 0x82 | 0x89 | 0xC2 | 0xE2 => {
                let _ = self.fetch();
                extra += 2;
            }
            0x04 | 0x44 | 0x64 => {
                let _ = self.zp_addr();
                extra += 3;
            }
            0x14 | 0x34 | 0x54 | 0x74 | 0xD4 | 0xF4 => {
                let _ = self.zp_addr();
                extra += 4;
            }
            0x0C => {
                let _ = self.fetch16();
                extra += 4;
            }
            0x1C | 0x3C | 0x5C | 0x7C | 0xDC | 0xFC => {
                let (_a, c) = self.abs_idx(self.x, true);
                extra += 4 + c as u64;
            }
            // LAX
            0xAB => {
                let v = self.fetch();
                self.a = v;
                self.x = v;
                self.set_nz(v);
                extra += 2;
            }
            0xA7 => {
                let a = self.zp_addr();
                let v = self.read(a);
                self.a = v;
                self.x = v;
                self.set_nz(v);
                extra += 3;
            }
            0xB7 => {
                let a = self.zp_addr().wrapping_add(self.y as u16) & 0xFF;
                let v = self.read(a);
                self.a = v;
                self.x = v;
                self.set_nz(v);
                extra += 4;
            }
            0xAF => {
                let (a, _) = self.abs_read();
                let v = self.read(a);
                self.a = v;
                self.x = v;
                self.set_nz(v);
                extra += 4;
            }
            0xBF => {
                let (a, c) = self.abs_idx(self.y, true);
                let v = self.read(a);
                self.a = v;
                self.x = v;
                self.set_nz(v);
                extra += 4 + c as u64;
            }
            0xA3 => {
                let a = self.ind_x();
                let v = self.read(a);
                self.a = v;
                self.x = v;
                self.set_nz(v);
                extra += 6;
            }
            0xB3 => {
                let (a, c) = self.ind_idx(self.y, true);
                let v = self.read(a);
                self.a = v;
                self.x = v;
                self.set_nz(v);
                extra += 5 + c as u64;
            }
            // SAX
            0x87 => {
                let a = self.zp_addr();
                self.write(a, self.a & self.x);
                extra += 3;
            }
            0x97 => {
                let a = self.zp_addr().wrapping_add(self.y as u16) & 0xFF;
                self.write(a, self.a & self.x);
                extra += 4;
            }
            0x8F => {
                let a = self.fetch16();
                self.write(a, self.a & self.x);
                extra += 4;
            }
            0x83 => {
                let a = self.ind_x();
                self.write(a, self.a & self.x);
                extra += 6;
            }
            // SLO / RLA / SRE / RRA / DCP / ISC
            0x07 | 0x17 | 0x0F | 0x1F | 0x1B | 0x03 | 0x13 => {
                let (a, cyc) = self.undoc_rmw_addr(opcode);
                let raw = self.read(a);
                let v = self.asl(raw);
                self.write(a, v);
                self.a |= v;
                self.set_nz(self.a);
                extra += cyc;
            }
            0x27 | 0x37 | 0x2F | 0x3F | 0x3B | 0x23 | 0x33 => {
                let (a, cyc) = self.undoc_rmw_addr(opcode);
                let raw = self.read(a);
                let v = self.rol(raw);
                self.write(a, v);
                self.a &= v;
                self.set_nz(self.a);
                extra += cyc;
            }
            0x47 | 0x57 | 0x4F | 0x5F | 0x5B | 0x43 | 0x53 => {
                let (a, cyc) = self.undoc_rmw_addr(opcode);
                let raw = self.read(a);
                let v = self.lsr(raw);
                self.write(a, v);
                self.a ^= v;
                self.set_nz(self.a);
                extra += cyc;
            }
            0x67 | 0x77 | 0x6F | 0x7F | 0x7B | 0x63 | 0x73 => {
                let (a, cyc) = self.undoc_rmw_addr(opcode);
                let raw = self.read(a);
                let v = self.ror(raw);
                self.write(a, v);
                self.adc(v);
                extra += cyc;
            }
            0xC7 | 0xD7 | 0xCF | 0xDF | 0xDB | 0xC3 | 0xD3 => {
                let (a, cyc) = self.undoc_rmw_addr(opcode);
                let v = self.read(a).wrapping_sub(1);
                self.write(a, v);
                self.cmp(self.a, v);
                extra += cyc;
            }
            0xE7 | 0xF7 | 0xEF | 0xFF | 0xFB | 0xE3 | 0xF3 => {
                let (a, cyc) = self.undoc_rmw_addr(opcode);
                let v = self.read(a).wrapping_add(1);
                self.write(a, v);
                self.sbc(v);
                extra += cyc;
            }
            0x0B | 0x2B => {
                let v = self.fetch();
                self.a &= v;
                self.set_nz(self.a);
                self.set_flag(FLAG_C, self.a & 0x80 != 0);
                extra += 2;
            }
            0x4B => {
                let v = self.fetch();
                self.a &= v;
                self.a = self.lsr(self.a);
                extra += 2;
            }
            0x6B => {
                let v = self.fetch();
                self.a &= v;
                self.a = self.ror(self.a);
                let b6 = (self.a >> 6) & 1;
                let b5 = (self.a >> 5) & 1;
                self.set_flag(FLAG_C, b6 != 0);
                self.set_flag(FLAG_V, (b6 ^ b5) != 0);
                extra += 2;
            }
            0xCB => {
                let v = self.fetch();
                let diff = (self.a & self.x).wrapping_sub(v);
                self.set_flag(FLAG_C, (self.a & self.x) >= v);
                self.x = diff;
                self.set_nz(self.x);
                extra += 2;
            }
            _ => {
                // Unknown/illegal opcode. Treat as one-byte NOP so import does
                // not crash; players using exotic illegal ops are rare.
                extra += 2;
            }
        }
        self.cycles = self.cycles.wrapping_add(extra.max(2));
        self.raster_cycle = (self.raster_cycle + (extra.max(2) as u32) * 3) % (63 * 312);
        true
    }

    fn operand_for_group(&mut self, opcode: u8) -> (u8, u64) {
        match opcode & 0x1F {
            0x09 => (self.fetch(), 2), // immediate patterns are numbers ending 9
            _ => {
                // Dispatch by actual opcode because 0x09 overlaps ORA etc.
                match opcode {
                    0x29 | 0x49 | 0x69 | 0xA9 | 0xC9 | 0xE9 => (self.fetch(), 2),
                    0x25 | 0x45 | 0x65 | 0xA5 | 0xC5 | 0xE5 => {
                        let a = self.zp_addr();
                        (self.read(a), 3)
                    }
                    0x35 | 0x55 | 0x75 | 0xB5 | 0xD5 | 0xF5 => {
                        let a = self.zp_addr().wrapping_add(self.x as u16) & 0xFF;
                        (self.read(a), 4)
                    }
                    0x2D | 0x4D | 0x6D | 0xAD | 0xCD | 0xED => {
                        let (a, _) = self.abs_read();
                        (self.read(a), 4)
                    }
                    0x3D | 0x5D | 0x7D | 0xBD | 0xDD | 0xFD => {
                        let (a, c) = self.abs_idx(self.x, true);
                        (self.read(a), 4 + c as u64)
                    }
                    0x39 | 0x59 | 0x79 | 0xB9 | 0xD9 | 0xF9 => {
                        let (a, c) = self.abs_idx(self.y, true);
                        (self.read(a), 4 + c as u64)
                    }
                    0x21 | 0x41 | 0x61 | 0xA1 | 0xC1 | 0xE1 => {
                        let a = self.ind_x();
                        (self.read(a), 6)
                    }
                    0x31 | 0x51 | 0x71 | 0xB1 | 0xD1 | 0xF1 => {
                        let (a, c) = self.ind_idx(self.y, true);
                        (self.read(a), 5 + c as u64)
                    }
                    _ => (0, 2),
                }
            }
        }
    }

    fn rmw_addr(&mut self, opcode: u8) -> (u16, bool) {
        match opcode {
            0x06 | 0x46 | 0x26 | 0x66 | 0xE6 | 0xC6 => (self.zp_addr(), false),
            0x16 | 0x56 | 0x36 | 0x76 | 0xF6 | 0xD6 => {
                (self.zp_addr().wrapping_add(self.x as u16) & 0xFF, false)
            }
            0x0E | 0x4E | 0x2E | 0x6E | 0xEE | 0xCE => (self.fetch16(), false),
            0x1E | 0x5E | 0x3E | 0x7E | 0xFE | 0xDE => {
                (self.fetch16().wrapping_add(self.x as u16), false)
            }
            _ => (self.zp_addr(), false),
        }
    }

    fn undoc_rmw_addr(&mut self, opcode: u8) -> (u16, u64) {
        match opcode {
            0x07 | 0x27 | 0x47 | 0x67 | 0xC7 | 0xE7 => (self.zp_addr(), 5),
            0x17 | 0x37 | 0x57 | 0x77 | 0xD7 | 0xF7 => {
                (self.zp_addr().wrapping_add(self.x as u16) & 0xFF, 6)
            }
            0x0F | 0x2F | 0x4F | 0x6F | 0xCF | 0xEF => (self.fetch16(), 6),
            0x1F | 0x3F | 0x5F | 0x7F | 0xDF | 0xFF => {
                (self.fetch16().wrapping_add(self.x as u16), 7)
            }
            0x1B | 0x3B | 0x5B | 0x7B | 0xDB | 0xFB => {
                (self.fetch16().wrapping_add(self.y as u16), 7)
            }
            0x03 | 0x23 | 0x43 | 0x63 | 0xC3 | 0xE3 => (self.ind_x(), 8),
            0x13 | 0x33 | 0x53 | 0x73 | 0xD3 | 0xF3 => (self.ind_idx(self.y, false).0, 8),
            _ => (self.zp_addr(), 5),
        }
    }

    /// Call a PSID subroutine at `target`; returns an error when it does not
    /// RTS back to our sentinel within `cycle_limit` cycles.
    fn call(&mut self, target: u16, cycle_limit: u64) -> Result<()> {
        if target == 0 {
            return Ok(());
        }
        self.pc = target;
        let ret = self.sentinel.wrapping_sub(1);
        self.push((ret >> 8) as u8);
        self.push((ret & 0xFF) as u8);
        let start = self.cycles;
        while self.pc != self.sentinel {
            if self.cycles.wrapping_sub(start) > cycle_limit {
                return format_err(format!(
                    "PSID player at ${target:04X} did not return within {cycle_limit} cycles"
                ));
            }
            if !self.step() {
                break;
            }
            // Guard against runaway execution wrapping through zero.
            if self.sp > 0xFE && self.pc == 0 {
                return format_err("PSID player crashed (PC wrapped to $0000)");
            }
        }
        Ok(())
    }
}

/// Captured register snapshots for a subtune.
#[derive(Clone, Debug)]
pub struct SidCapture {
    pub header: SidHeader,
    pub tune: usize,
    pub hz: u32,
    pub frames: Vec<SidFrame>,
    pub player_requests_6581: bool,
}

fn fnv_bytes(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Musical SID-output signature used for players whose RAM state contains
/// free-running modulation phases. Pulse-width registers are excluded because
/// PWM sweeps can be phase-shifted between repetitions of the same tune.
fn sid_loop_signature(sid: &[u8; 25]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for (i, &b) in sid.iter().enumerate() {
        if matches!(i, 2 | 3 | 9 | 10 | 16 | 17) {
            continue;
        }
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[derive(Clone, Copy)]
struct LoopCandidate {
    p: usize,
    t: usize,
    gap: usize,
    run: usize,
    needed: usize,
    dead: bool,
}

/// Load a PSID and run its player to capture SID register frames.
pub fn capture_psid(data: &[u8], tune: Option<usize>) -> Result<SidCapture> {
    let (header, payload) = parse_psid(data)?;
    let tune = tune
        .map(|t| t.min(header.songs.saturating_sub(1) as usize))
        .unwrap_or((header.start_song.saturating_sub(1)) as usize);
    let hz = header.tune_hz(tune);
    if header.play_addr == 0 {
        return format_err("PSID file has no play address (RSID-style player unsupported)");
    }
    let mut player = C64Player::new(header.load_addr, payload, header.play_addr);
    // PSID init: A = subtune (0-based), X = 0 for 6581 / 1 for 8580, Y = 0.
    player.a = tune as u8;
    player.x = if header.model_8580 { 1 } else { 0 };
    player.y = 0;
    let init_addr = if header.init_addr == 0 {
        header.load_addr
    } else {
        header.init_addr
    };
    player.call(init_addr, 2_000_000)?;
    // A few players only set up on the first play call; capture from frame 0.
    // The generous ceiling covers long C64 tunes (Monty on the Run is 5:51);
    // most tracks stop much earlier when a loop is detected.
    let hz_usize = hz as usize;
    let max_frames = hz_usize * 840;
    let min_loop = hz_usize * 2;
    let warmup = hz_usize * 4;
    let mut frames = Vec::with_capacity(max_frames.min(4096));
    let mut loop_sigs: Vec<u64> = Vec::with_capacity(max_frames.min(4096));
    let mut seen_exact: HashMap<u64, usize> = HashMap::new();
    let mut seen_sig: HashMap<u64, usize> = HashMap::new();
    // One active verification per candidate period; duplicate alignments of
    // the same period fail or pass together.
    let mut active: HashMap<usize, LoopCandidate> = HashMap::new();
    for fr in 0..max_frames {
        player.call(header.play_addr, 200_000)?;
        frames.push(SidFrame { regs: player.sid });
        let sig = sid_loop_signature(&player.sid);
        loop_sigs.push(sig);

        // Verify pending musical-loop candidates against following frames.
        let mut accepted: Option<LoopCandidate> = None;
        for cand in active.values_mut() {
            if cand.dead {
                continue;
            }
            if fr > cand.t {
                if loop_sigs[fr - cand.gap] == sig {
                    cand.run += 1;
                    if cand.run >= cand.needed {
                        accepted = Some(*cand);
                        break;
                    }
                } else {
                    cand.dead = true;
                }
            }
        }
        if let Some(cand) = accepted {
            // p is the loop body start; if it is only a short startup
            // transient (players often leave pitch/PWM state unreset), trim
            // to one period; otherwise keep intro + one loop.
            let trim = if cand.p * 20 <= cand.gap {
                cand.gap
            } else {
                cand.p + cand.gap
            };
            frames.truncate(trim.min(frames.len()));
            break;
        }
        active.retain(|_, c| !c.dead);

        if fr >= warmup {
            // Fast exact-state repeat: SID registers + all 64 KiB RAM + CPU
            // registers. This catches simple players whose RAM contains no
            // free-running modulation phase.
            let mut h = fnv_bytes(0xcbf2_9ce4_8422_2325, &player.sid);
            h ^= player.ram_hash.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            h ^= (player.a as u64)
                | ((player.x as u64) << 8)
                | ((player.y as u64) << 16)
                | ((player.sp as u64) << 24);
            if let Some(&first) = seen_exact.get(&h) {
                if fr - first >= min_loop {
                    frames.truncate(fr);
                    break;
                }
            } else {
                seen_exact.insert(h, fr);
            }

            // Fallback for players with modulation phase in RAM (Hubbard tunes
            // keep LFO/filter state alongside order counters): wait until the
            // non-PWM SID register stream repeats for a long stretch. Short
            // repeated song sections (under a minute) are rejected.
            if let Some(&p) = seen_sig.get(&sig) {
                let gap = fr - p;
                if gap >= min_loop {
                    let needed = (gap / 4).max(hz_usize * 60);
                    active.entry(gap).or_insert(LoopCandidate {
                        p,
                        t: fr,
                        gap,
                        run: 1,
                        needed,
                        dead: false,
                    });
                }
            }
        }
        seen_sig.entry(sig).or_insert(fr);
    }
    let player_requests_6581 = !header.model_8580;
    Ok(SidCapture {
        header,
        tune,
        hz,
        frames,
        player_requests_6581,
    })
}

/// Import a PSID file into a LoomTrak tracker module.
pub fn import_sid(data: &[u8], tune: Option<usize>) -> Result<(Module, Vec<String>)> {
    let cap = capture_psid(data, tune)?;
    convert_capture(&cap)
}

fn convert_capture(cap: &SidCapture) -> Result<(Module, Vec<String>)> {
    let mut notes = Vec::new();
    if cap.header.songs > 1 {
        let is_start = cap.tune + 1 == cap.header.start_song as usize;
        notes.push(format!(
            "SID has {} subtunes; imported tune {}{}.",
            cap.header.songs,
            cap.tune + 1,
            if is_start {
                " (the PSID start song)"
            } else {
                ""
            }
        ));
    }
    notes.push(
        "SID import is an approximate conversion: 3 SID voices map to 3 tracker channels \
         with exact captured pitch/PWM/ADSR/waveform automation and per-voice ring/sync \
         modulation; shared-filter routing and some waveform details are simplified."
            .into(),
    );
    let rows_total = cap.frames.len().max(1);
    // 64-row patterns are the default, but long tunes (e.g. a 5:51 SID has
    // 17,536 frames) exceed 256 patterns at 64 rows. Grow the pattern height
    // instead of cutting the song off at the tracker's 256-pattern limit.
    let mut rows_per_pattern = 64usize;
    while rows_total.div_ceil(rows_per_pattern) > MAX_PATTERNS && rows_per_pattern < MAX_ROWS {
        rows_per_pattern *= 2;
    }
    let rows_per_pattern = rows_per_pattern.min(MAX_ROWS);
    let pattern_count = rows_total.div_ceil(rows_per_pattern);
    if pattern_count > MAX_PATTERNS {
        notes.push(format!(
            "SID import capped at {} patterns ({} frames).",
            MAX_PATTERNS,
            MAX_PATTERNS * rows_per_pattern
        ));
    }
    let pattern_count = pattern_count.min(MAX_PATTERNS).max(1);
    let rows_total = (rows_total).min(pattern_count * rows_per_pattern);

    let mut module = Module::new(3);
    module.name = if cap.header.name.is_empty() {
        "SID import".into()
    } else {
        cap.header.name.clone()
    };
    module.tracker = if cap.header.author.is_empty() {
        "SID import".into()
    } else {
        cap.header.author.chars().take(20).collect()
    };
    module.speed = 1;
    module.bpm = if cap.hz >= 60 { 150 } else { 125 };
    module.patterns = (0..pattern_count)
        .map(|_| Pattern::new(rows_per_pattern, module.channels))
        .collect();
    module.orders = (0..pattern_count).map(|i| i as u16).collect();
    module.instruments = (0..MAX_INSTRUMENTS)
        .map(|_| Instrument::default())
        .collect();
    // Keep a placeholder in slot 0 so instrument numbering is 1-based.
    let mut patches: Vec<SidPatch> = Vec::new();
    let mut patch_names: Vec<String> = Vec::new();
    let mut patch_ids: HashMap<SidPatchKey, u8> = HashMap::new();
    let mut channel_state = [
        VoiceChannelState::default(),
        VoiceChannelState::default(),
        VoiceChannelState::default(),
    ];

    let clock_hz = if cap.hz >= 60 {
        1_022_727u32
    } else {
        985_248u32
    };
    let mut last_volume: i32 = -1;
    let mut voice_used = [false; 3];

    for row in 0..rows_total {
        let frame = cap.frames.get(row).copied().unwrap_or_default();
        let regs = &frame.regs;
        let mode_vol = regs[0x18];
        let volume = (mode_vol & 0x0F) as i32;
        let filter_mode_bits = mode_vol & 0x70;
        let fc = ((regs[0x15] & 0x07) as u16) | ((regs[0x16] as u16) << 3);
        let res_filt = regs[0x17];
        let resonance = (res_filt >> 4) & 0x0F;
        let routing = res_filt & 0x0F;
        let pat_idx = row / rows_per_pattern;
        let pat_row = row % rows_per_pattern;

        for voice in 0..3usize {
            let b = voice * 7;
            let freq = (regs[b] as u16) | ((regs[b + 1] as u16) << 8);
            let pulse = ((regs[b + 2] as u16) | (((regs[b + 3] & 0x0F) as u16) << 8)) & 0x0FFF;
            let control = regs[b + 4];
            let gate = control & 0x01 != 0;
            let ring_mod = control & 0x04 != 0;
            let sync = control & 0x02 != 0;
            let wave_bits = (control >> 4) & 0x0F;
            let wave_idx = sid_waveform_index(wave_bits);
            let ad = regs[b + 5];
            let sr = regs[b + 6];
            let attack = ad >> 4;
            let decay = ad & 0x0F;
            let sustain = sr >> 4;
            let release = sr & 0x0F;
            let routed = (routing & (1 << voice)) != 0;
            let fmode = if routed {
                sid_filter_mode_index(filter_mode_bits)
            } else {
                0
            };
            let pw_pct = (((pulse as u32) * 100 + 2047) / 4095).clamp(1, 99) as u8;
            let cutoff_reg = fc.min(2047);

            // Build instrument identity from timbre parameters; pulse width
            // and cutoff are automated with Y/Z effects.
            let key = SidPatchKey {
                waveform: wave_idx,
                attack,
                decay,
                sustain,
                release,
                resonance,
                filter_mode: fmode,
                ring_mod,
                sync,
            };
            let ins_num = if let Some(&id) = patch_ids.get(&key) {
                id
            } else if patches.len() >= MAX_INSTRUMENTS {
                // Clamp gracefully instead of panicking when a SID produces >128
                // distinct patch combinations.
                MAX_INSTRUMENTS as u8
            } else {
                let id = (patches.len() + 1) as u8;
                let mut patch = SidPatch {
                    model: if cap.header.model_8580 { 1 } else { 0 },
                    clock: if cap.hz >= 60 { 1 } else { 0 },
                    waveform: wave_idx,
                    pulse_width: pw_pct,
                    attack,
                    decay,
                    sustain,
                    release,
                    cutoff: cutoff_reg,
                    resonance,
                    filter_mode: fmode,
                    filter_env_amount: 0,
                    filter_env_decay: 0,
                    pwm_rate: 0,
                    pwm_depth: 0,
                    legato: true,
                    ring_mod,
                    sync,
                    mod_pitch: 0,
                };
                patch.model = patch.model.min(1);
                let name = format!("SID V{} {:02X}", voice + 1, id);
                // Store imported SID voices as normal layer-based instruments:
                // the live SID patch lives in the layer's Sound Lab recipe
                // (Sample.generator with SoundModel::Sid) with preview PCM for
                // waveform/export, instead of the legacy instrument-level
                // `Instrument.sid` field.
                let mut params = crate::synth::SoundParams::defaults(crate::synth::SoundModel::Sid);
                params.sid = patch;
                let mut sample = crate::synth::generate_sound(&params, &name);
                sample.name = "SID Layer".into();
                let ins = &mut module.instruments[(id - 1) as usize];
                ins.sid = None;
                ins.samples.clear();
                ins.sample_map = [0; 96];
                ins.samples.push(sample);
                if ins.name.is_empty() {
                    ins.name = name.chars().take(22).collect();
                }
                patch_ids.insert(key, id);
                patches.push(patch);
                patch_names.push(name);
                id
            };
            let patch = patches[(ins_num - 1) as usize];
            let st = &mut channel_state[voice];
            let mut cell = Cell::default();

            // Note quantization: only emit a new note on gate-on or a
            // semitone/note change; keep same-note rows clean.
            if gate {
                let note_opt = freq_to_note(freq, clock_hz);
                let gate_rise = !st.gate;
                let note_changed = st.note != note_opt;
                // A held gate only changes pitch (legato note cell without an
                // instrument). Waveform/ADSR/control changes while held are
                // carried by the hidden per-row SID register automation, so a
                // timbre change must NOT retrigger the voice.
                let start_note = gate_rise || (st.note.is_none() && note_opt.is_some());
                if start_note || note_changed {
                    if let Some(note) = note_opt {
                        cell.note = note;
                        if start_note {
                            cell.instrument = ins_num;
                        }
                        if st.ins != Some(ins_num) {
                            st.pw_override = None;
                            st.z_override = None;
                        }
                        st.note = Some(note);
                        st.gate = true;
                        st.ins = Some(ins_num);
                        voice_used[voice] = true;
                    } else if gate_rise {
                        st.gate = true;
                    }
                }
            } else if st.gate {
                cell.note = NOTE_OFF;
                st.gate = false;
                st.note = None;
            }

            // Volume column follows the SID master volume (0..15). A small
            // fixed gain trim keeps three live SID voices from clipping when
            // summed by the tracker mixer.
            let scaled = ((volume * 64 * 9) / (15 * 20)).clamp(0, 64) as u8;
            let vol_col = 0x10 + scaled;
            let started = st.ins.is_some() || cell.note != 0;
            if cell.note != 0 || (started && volume != last_volume) {
                cell.volume = vol_col;
            }

            // Automation effects. Only one effect fits per cell, so when a
            // pulse-width update collides with a cutoff update on the same row
            // we keep cutoff on filtered voices and defer pulse width.
            let want_pw = wave_idx == 3 || wave_idx == 4 || wave_idx == 5 || wave_idx == 6;
            let effective_pw = st.pw_override.unwrap_or(patch.pulse_width);
            let pw_changed = want_pw && effective_pw != pw_pct;
            let want_cutoff = fmode != 0;
            let cutoff_param = ((cutoff_reg + 4) / 8).min(254) as u8;
            let effective_cut = st
                .z_override
                .unwrap_or(((patch.cutoff + 4) / 8).min(254) as u8);
            let cutoff_changed = want_cutoff && effective_cut != cutoff_param;

            if cutoff_changed {
                cell.effect = FX_SID_CUTOFF;
                cell.param = cutoff_param;
                st.z_override = Some(cutoff_param);
            } else if pw_changed {
                cell.effect = FX_SID_PW;
                cell.param = pw_pct;
                st.pw_override = Some(pw_pct);
            } else if !want_pw && st.pw_override.is_none() {
                // no-op
            }

            // Hidden exact-register automation: preserve the captured SID
            // frequency and pulse width at full 16/12-bit precision (captured
            // players often use fractional pitch slides/arpeggios and fine PWM
            // that do not quantise cleanly to notes or whole percentages).
            cell.sid_freq = freq;
            cell.sid_pw = pulse;
            // Preserve ADSR register writes too: SID players often change ADSR
            // mid-note (e.g. clearing sustain/release after gate-off to choke
            // drum tails). Store raw bytes + 1 so 0 means "no automation".
            cell.sid_ad = Some(regs[b + 5]);
            cell.sid_sr = Some(regs[b + 6]);
            // Preserve waveform/sync/ring/test bits too (gate is represented
            // by notes/key-off). Players change waveforms mid-note and during
            // release tails, not only at note-on.
            cell.sid_ctrl = Some(control & 0xFE);
            // Always preserve the cyclic ring/sync source oscillator frequency
            // (1<-3, 2<-1, 3<-2): players toggle sync/ring mid-note, and the
            // source oscillator phase affects the resulting timbre.
            let src = (voice + 2) % 3;
            let sb = src * 7;
            cell.sid_mod_freq = (regs[sb] as u16) | ((regs[sb + 1] as u16) << 8);
            if !cell.is_empty() || cell.has_sid_automation() {
                module.patterns[pat_idx].set(pat_row, voice, module.channels, cell);
            }
        }
        last_volume = volume;
    }

    if !voice_used[0] && !voice_used[1] && !voice_used[2] {
        return format_err("SID player produced no audible note events");
    }
    if !patches.is_empty() {
        let raw_name = cap.header.name.trim();
        let group_name: String = if raw_name.is_empty() {
            "SID Import".chars().take(MAX_GROUP_NAME_CHARS).collect()
        } else {
            raw_name.chars().take(MAX_GROUP_NAME_CHARS).collect()
        };
        module.instrument_groups.push(InstrumentGroup {
            name: group_name,
            start: 0,
            count: patches.len().min(MAX_INSTRUMENTS),
            collapsed: false,
        });
    }
    module.modified = false;
    Ok((module, notes))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
struct SidPatchKey {
    waveform: u8,
    attack: u8,
    decay: u8,
    sustain: u8,
    release: u8,
    resonance: u8,
    filter_mode: u8,
    ring_mod: bool,
    sync: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct VoiceChannelState {
    note: Option<u8>,
    ins: Option<u8>,
    gate: bool,
    pw_override: Option<u8>,
    z_override: Option<u8>,
}

fn sid_waveform_index(wave_bits: u8) -> u8 {
    let tri = wave_bits & 0x01 != 0;
    let saw = wave_bits & 0x02 != 0;
    let pulse = wave_bits & 0x04 != 0;
    let noise = wave_bits & 0x08 != 0;
    if noise {
        return 7;
    }
    match (tri, saw, pulse) {
        (true, false, false) => 0,
        (false, true, false) => 1,
        (true, true, false) => 2,
        (false, false, true) => 3,
        (true, false, true) => 4,
        (false, true, true) => 5,
        (true, true, true) => 6,
        _ => 0,
    }
}

fn sid_filter_mode_index(bits: u8) -> u8 {
    match bits & 0x70 {
        0x10 => 1, // low-pass
        0x20 => 2, // band-pass
        0x40 => 3, // high-pass
        0x50 => 4, // low+high = notch
        0x00 => 0,
        0x30 => 1, // LP+BP: closest representable is low-pass
        0x60 => 2, // BP+HP: closest representable is band-pass
        _ => 3,
    }
}

fn freq_to_note(freq: u16, clock_hz: u32) -> Option<u8> {
    if freq == 0 {
        return None;
    }
    let hz = freq as f64 * clock_hz as f64 / 16_777_216.0;
    if !hz.is_finite() || hz <= 0.0 {
        return None;
    }
    let midi = 69.0 + 12.0 * (hz / 440.0).log2();
    let note = (midi - 11.0).round();
    if !(1.0..=96.0).contains(&note) {
        None
    } else {
        Some(note as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monty() -> Vec<u8> {
        std::fs::read("tests/Monty_on_the_Run.sid").unwrap()
    }

    fn instrument_sid_patch(ins: &Instrument) -> Option<SidPatch> {
        ins.samples.iter().find_map(crate::sid::sample_sid_patch)
    }

    #[test]
    fn psid_header_capture_and_import_monty() {
        let data = monty();
        let (header, payload) = parse_psid(&data).unwrap();
        assert_eq!(header.name, "Monty on the Run");
        assert_eq!(header.author, "Rob Hubbard");
        assert_eq!(header.songs, 19);
        assert_eq!(header.load_addr, 0x8000);
        assert_eq!(header.play_addr, 0x8012);
        assert!(header.pal);
        assert!(!payload.is_empty());

        let cap = capture_psid(&data, None).unwrap();
        assert_eq!(cap.hz, 50);
        // Monty's full tune is 17,536 PAL frames (5:51) long; older heuristics
        // stopped at repeated sections after only ~40 seconds.
        assert_eq!(
            cap.frames.len(),
            17_536,
            "full Monty tune should be captured"
        );
        assert!(cap.frames.len() > 100, "player should produce frames");
        let nonzero = cap
            .frames
            .iter()
            .filter(|f| f.regs.iter().any(|&v| v != 0))
            .count();
        assert!(nonzero > 50, "SID registers should be written: {nonzero}");

        let (module, notes) = import_sid(&data, None).unwrap();
        assert_eq!(module.name, "Monty on the Run");
        assert_eq!(module.tracker, "Rob Hubbard");
        assert_eq!(module.channels, 3);
        assert_eq!(module.speed, 1);
        assert_eq!(module.bpm, 125);
        // 17,536 rows need 137 x 128-row patterns to stay under the 256-pattern
        // tracker limit; the full tune must not be capped at 256 x 64 rows.
        assert_eq!(module.patterns.len(), 137, "full tune imported");
        assert!(module.patterns.iter().all(|p| p.rows == 128));
        assert!(module.orders.len() == module.patterns.len());
        let used: Vec<&Instrument> = module
            .instruments
            .iter()
            .filter(|i| instrument_sid_patch(i).is_some())
            .collect();
        assert!(!used.is_empty(), "SID layer instruments created");
        assert!(
            used.iter().all(|i| i.sid.is_none()
                && i.samples.len() == 1
                && i.sample_map == [0; 96]
                && i.samples[0]
                    .generator
                    .as_deref()
                    .is_some_and(|p| p.model == crate::synth::SoundModel::Sid)),
            "imported SID voices use normal layer recipes, not legacy Instrument.sid"
        );
        // All generated SID patch instruments are grouped in the sidebar under
        // the song title.
        assert_eq!(module.instrument_groups.len(), 1);
        assert_eq!(module.instrument_groups[0].name, "Monty on the Run");
        assert_eq!(module.instrument_groups[0].start, 0);
        assert_eq!(module.instrument_groups[0].count, used.len());
        assert!(!module.instrument_groups[0].collapsed);
        assert!(used
            .iter()
            .all(|i| instrument_sid_patch(i).unwrap().pwm_depth == 0));
        assert!(used.iter().all(|i| instrument_sid_patch(i).unwrap().legato));
        let mut note_cells = 0usize;
        let mut legato_cells = 0usize;
        let mut y_cells = 0usize;
        for pat in &module.patterns {
            for cell in &pat.cells {
                if cell.note > 0 && cell.note < NOTE_OFF {
                    note_cells += 1;
                    if cell.instrument == 0 {
                        legato_cells += 1;
                    }
                }
                if cell.effect == FX_SID_PW {
                    y_cells += 1;
                }
                if cell.effect != 0 && cell.effect != FX_SID_PW && cell.effect != FX_SID_CUTOFF {
                    panic!("unexpected imported effect {}", cell.effect);
                }
            }
        }
        assert!(note_cells > 1000, "converted notes: {note_cells}");
        assert!(legato_cells > 500, "legato pitch changes: {legato_cells}");
        assert!(y_cells > 100, "PWM automation imported: {y_cells}");
        // Hidden exact SID register automation is preserved for fractional
        // arpeggio pitches and PWM (row 0 voice 2 = 0x4141 / 0xBA0).
        let c = module.patterns[0].get(0, 1, module.channels);
        assert_eq!(c.sid_freq, 0x4141);
        assert_eq!(c.sid_pw, 0xBA0);
        // A visually empty row still carries the exact frequency update.
        let c1 = module.patterns[0].get(1, 1, module.channels);
        assert_eq!(c1.note, 0);
        assert_eq!(c1.sid_freq, 0x4181);
        assert_eq!(c1.sid_pw, 0xBA0);
        assert!(notes.iter().any(|n| n.contains("subtunes")));
        assert!(notes.iter().any(|n| n.contains("approximate")));
    }

    #[test]
    fn imported_sid_cell_click_preview_is_audible() {
        let (module, _) = import_sid(&monty(), None).unwrap();
        let channels = module.channels;
        let mut target = None;
        'find: for (pi, pat) in module.patterns.iter().enumerate() {
            for row in 0..pat.rows.min(16) {
                for ch in 0..channels {
                    let cell = pat.get(row, ch, channels);
                    if cell.note > 0 && cell.note < NOTE_OFF {
                        target = Some((pi, row, ch));
                        break 'find;
                    }
                }
            }
        }
        let (pat, row, ch) = target.expect("imported SID has notes");
        let mut eng = crate::engine::Engine::new(module, 44100);
        let played = eng
            .play_row_preview(pat, row, ch, 1)
            .expect("imported SID cell should be previewable");
        assert!(played.note > 0);
        assert!(eng.row_preview_active());
        let mut buf = vec![0.0f32; 2 * 16384];
        eng.render(&mut buf);
        let peak = buf.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
        assert!(
            peak > 0.001,
            "imported SID cell preview should be audible: peak={peak}"
        );
    }

    #[test]
    fn imported_sid_renders_audio_in_engine() {
        let (module, _) = import_sid(&monty(), None).unwrap();
        let audio = crate::engine::render_module(&module, 44100, 1.0);
        assert!(audio.len() > 2 * 40000);
        let mut peak = 0.0f32;
        let mut sum = 0.0f64;
        let frames = audio.len() / 2;
        for f in 0..frames {
            let s = (audio[f * 2] + audio[f * 2 + 1]) * 0.5;
            peak = peak.max(s.abs());
            sum += (s as f64) * (s as f64);
        }
        let rms = (sum / frames as f64).sqrt();
        assert!(rms > 0.01, "imported SID must be audible: rms={rms}");
        assert!(peak > 0.1, "imported SID peak too low: {peak}");
        // The tail must stay audible (not decay to clicks after the first row).
        let start = frames * 3 / 4;
        let mut tail = 0.0f64;
        for f in start..frames {
            let s = (audio[f * 2] + audio[f * 2 + 1]) * 0.5;
            tail += (s as f64) * (s as f64);
        }
        let tail_rms = (tail / (frames - start) as f64).sqrt();
        assert!(tail_rms > 0.03, "imported SID tail too quiet: {tail_rms}");
    }

    #[test]
    fn sid_import_maps_triangle_and_noise_subtune() {
        // Subtune 3 of Monty mixes pulse, triangle and noise timbres.
        assert_eq!(sid_waveform_index(1), 0); // TRI
        assert_eq!(sid_waveform_index(2), 1); // SAW
        assert_eq!(sid_waveform_index(4), 3); // PULSE
        assert_eq!(sid_waveform_index(8), 7); // NOISE
        let (module, _) = import_sid(&monty(), Some(2)).unwrap();
        assert_eq!(module.speed, 1);
        let waves: Vec<u8> = module
            .instruments
            .iter()
            .filter_map(|i| instrument_sid_patch(i).map(|p| p.waveform))
            .collect();
        assert!(waves.contains(&0), "triangle instrument missing: {waves:?}");
        assert!(waves.contains(&7), "noise instrument missing: {waves:?}");
        assert!(module
            .patterns
            .iter()
            .any(|p| p.cells.iter().any(|c| c.note > 0 && c.note < NOTE_OFF)));
    }

    #[test]
    fn filter_mode_and_pwm_automation_are_imported() {
        let header = SidHeader {
            version: 2,
            data_offset: 0x7c,
            load_addr: 0x8000,
            init_addr: 0x8000,
            play_addr: 0x8012,
            songs: 1,
            start_song: 1,
            speed: 0,
            name: "Filter Test".into(),
            author: "Tester".into(),
            released: "2026".into(),
            flags: 0x14,
            pal: true,
            model_8580: false,
        };
        let mut base = [0u8; 25];
        base[0] = 0x00; // V1 freq lo
        base[1] = 0x10; // V1 freq hi (0x1000)
        base[2] = 0x00; // pulse lo (2048 = 0x800)
        base[3] = 0x08;
        base[4] = 0x41; // pulse + gate
        base[5] = 0x09; // A=0 D=9
        base[6] = 0x90; // S=9 R=0
        base[0x15] = 0x00; // cutoff 1024
        base[0x16] = 0x80;
        base[0x17] = 0x01; // route voice 1 to filter
        base[0x18] = 0x1F; // low-pass + volume 15
        let mut f1 = base;
        f1[2] = 0x00;
        f1[3] = 0x04; // pulse = 1024 (25%)
        f1[0x15] = 0x00;
        f1[0x16] = 0x40; // cutoff = 512
        let mut f2 = f1;
        f2[0x15] = 0x00;
        f2[0x16] = 0x40;
        let cap = SidCapture {
            header,
            tune: 0,
            hz: 50,
            frames: vec![
                SidFrame { regs: base },
                SidFrame { regs: f1 },
                SidFrame { regs: f2 },
            ],
            player_requests_6581: true,
        };
        let (module, _) = convert_capture(&cap).unwrap();
        assert_eq!(module.channels, 3);
        assert_eq!(module.bpm, 125);
        let ins = instrument_sid_patch(&module.instruments[0]).expect("SID layer patch");
        assert_eq!(ins.waveform, 3); // pulse
        assert_eq!(ins.filter_mode, 1); // low-pass
        assert_eq!(ins.cutoff, 1024);
        assert_eq!(ins.pulse_width, 50);
        // Row 1 has both a PW and cutoff change: cutoff wins; row 2 keeps
        // cutoff and applies the deferred pulse width.
        let z = module.patterns[0].get(1, 0, module.channels);
        assert_eq!(z.effect, FX_SID_CUTOFF);
        assert_eq!(z.param, 64);
        let y = module.patterns[0].get(2, 0, module.channels);
        assert_eq!(y.effect, FX_SID_PW);
        assert_eq!(y.param, 25);
        assert!(module.patterns[0].get(0, 0, module.channels).note > 0);
    }

    #[test]
    fn imported_ring_sync_preserves_modulator_frequency() {
        let header = SidHeader {
            version: 2,
            data_offset: 0x7c,
            load_addr: 0x8000,
            init_addr: 0x8000,
            play_addr: 0x8012,
            songs: 1,
            start_song: 1,
            speed: 0,
            name: "Ring Sync Test".into(),
            author: "Tester".into(),
            released: "2026".into(),
            flags: 0x14,
            pal: true,
            model_8580: false,
        };
        let mut regs = [0u8; 25];
        // Voice 1: triangle + ring + sync + gate (0x10|0x04|0x02|0x01).
        regs[0] = 0x00;
        regs[1] = 0x10;
        regs[4] = 0x17;
        regs[5] = 0x09;
        regs[6] = 0x90;
        // Voice 3 is the ring/sync source for voice 1: frequency 0x3000.
        regs[14] = 0x00;
        regs[15] = 0x30;
        regs[18] = 0x10;
        regs[19] = 0x09;
        regs[20] = 0x90;
        regs[0x18] = 0x0F;
        let cap = SidCapture {
            header,
            tune: 0,
            hz: 50,
            frames: vec![SidFrame { regs }; 3],
            player_requests_6581: true,
        };
        let (module, _) = convert_capture(&cap).unwrap();
        let patch = instrument_sid_patch(&module.instruments[0]).expect("SID layer patch");
        assert_eq!(module.instruments[0].sid, None);
        assert!(patch.ring_mod, "ring-mod control bit captured");
        assert!(patch.sync, "sync control bit captured");
        assert_eq!(patch.mod_pitch, 0);
        let cell = module.patterns[0].get(0, 0, module.channels);
        assert_eq!(cell.sid_freq, 0x1000);
        assert_eq!(
            cell.sid_mod_freq, 0x3000,
            "source oscillator register becomes hidden modulator automation"
        );
        // Project save/load keeps both the new patch flags and hidden mod freq.
        let bytes = crate::project::encode_project(&module).unwrap();
        assert!(
            bytes.windows(4).any(|w| w == b"SNDG"),
            "SID layer recipe saved in SNDG"
        );
        assert!(
            !bytes.windows(4).any(|w| w == b"SIDI"),
            "imported SID must not use legacy SIDI chunk"
        );
        let round = crate::project::parse_project(&bytes).unwrap();
        let rp =
            instrument_sid_patch(&round.instruments[0]).expect("round-tripped SID layer patch");
        assert_eq!(round.instruments[0].sid, None);
        assert!(rp.ring_mod && rp.sync);
        assert_eq!(
            round.patterns[0].get(0, 0, round.channels).sid_mod_freq,
            0x3000
        );
        let orig_cell = module.patterns[0].get(0, 0, module.channels);
        let round_cell = round.patterns[0].get(0, 0, round.channels);
        assert!(
            orig_cell.sid_ctrl.is_some()
                && orig_cell.sid_ad.is_some()
                && orig_cell.sid_sr.is_some()
        );
        assert_eq!(round_cell.sid_ctrl, orig_cell.sid_ctrl);
        assert_eq!(round_cell.sid_ad, orig_cell.sid_ad);
        assert_eq!(round_cell.sid_sr, orig_cell.sid_sr);
        assert!(bytes.windows(4).any(|w| w == b"SIDR"));
        // XM/MOD export paths bake the layer recipe into plain PCM.
        let mut xm_baked = module.clone();
        assert!(crate::sid::ensure_baked_sid_layers(
            &mut xm_baked.instruments[0]
        ));
        let xm_ins = &xm_baked.instruments[0];
        assert_eq!(xm_ins.samples.len(), 16);
        assert!(xm_ins
            .samples
            .iter()
            .all(|s| !s.data.is_empty() && s.generator.is_none()));
        let mut mod_baked = module.clone();
        assert!(crate::sid::bake_mod_sid_layers(
            &mut mod_baked.instruments[0]
        ));
        let mod_ins = &mod_baked.instruments[0];
        assert_eq!(mod_ins.samples.len(), 1);
        assert!(!mod_ins.samples[0].data.is_empty());
        assert!(mod_ins.samples[0].generator.is_none());
    }

    #[test]
    fn mid_note_waveform_and_adsr_automation_import_without_retrigger() {
        let header = SidHeader {
            version: 2,
            data_offset: 0x7c,
            load_addr: 0x8000,
            init_addr: 0x8000,
            play_addr: 0x8012,
            songs: 1,
            start_song: 1,
            speed: 0,
            name: "Mid Note".into(),
            author: "Tester".into(),
            released: "2026".into(),
            flags: 0x14,
            pal: true,
            model_8580: false,
        };
        let mut base = [0u8; 25];
        base[0x18] = 0x0F; // master volume
                           // Voice 1: pulse (0x40) gated on; source voice 3 runs a mod pitch.
        base[0] = 0x00;
        base[1] = 0x20;
        base[2] = 0x00;
        base[3] = 0x08;
        base[4] = 0x41; // PULSE | GATE
        base[5] = 0x09; // A0/D9
        base[6] = 0x70; // S7/R0
        base[14] = 0x00;
        base[15] = 0x30;
        base[18] = 0x10; // voice 3 triangle
        let mut f1 = base;
        f1[4] = 0x81; // mid-note switch to NOISE while gate stays high
        let mut f2 = base;
        f2[4] = 0x80; // gate off, noise release waveform
        let mut f3 = f2;
        f3[5] = 0x00; // player clears ADSR to choke the release tail
        f3[6] = 0x00;
        let cap = SidCapture {
            header,
            tune: 0,
            hz: 50,
            frames: vec![
                SidFrame { regs: base },
                SidFrame { regs: f1 },
                SidFrame { regs: f2 },
                SidFrame { regs: f3 },
                SidFrame { regs: f3 },
            ],
            player_requests_6581: true,
        };
        let (module, _) = convert_capture(&cap).unwrap();
        let p = &module.patterns[0];
        let r0 = p.get(0, 0, 3);
        assert!(r0.note > 0 && r0.instrument == 1);
        assert_eq!(r0.sid_ctrl, Some(0x40)); // captured waveform bits, gate excluded
        assert_eq!(r0.sid_ad, Some(0x09));
        assert_eq!(r0.sid_sr, Some(0x70));
        // Mid-note waveform change must not emit a new instrument/note event
        // (that would retrigger ADSR); only the hidden control byte changes.
        let r1 = p.get(1, 0, 3);
        assert_eq!(r1.note, 0);
        assert_eq!(r1.instrument, 0);
        assert_eq!(r1.sid_ctrl, Some(0x80));
        let r2 = p.get(2, 0, 3);
        assert_eq!(r2.note, NOTE_OFF);
        assert_eq!(r2.sid_ctrl, Some(0x80));
        let r3 = p.get(3, 0, 3);
        assert_eq!(
            r3.sid_ad,
            Some(0),
            "captured AD=00 preserved as a real zero"
        );
        assert_eq!(
            r3.sid_sr,
            Some(0),
            "captured SR=00 preserved as a real zero"
        );
    }

    #[test]
    fn commando_import_preserves_control_and_sync_automation() {
        let data = std::fs::read("tests/Commando.sid").unwrap();
        let (module, _) = import_sid(&data, None).unwrap();
        assert_eq!(module.name, "Commando");
        // Channel 2 starts with a gated sync voice at frequency zero before
        // its first note; zero registers/control must remain explicit.
        let r0 = module.patterns[0].get(0, 1, 3);
        assert_eq!(r0.sid_freq, 0);
        assert_eq!(r0.sid_ctrl, Some(0x42)); // PULSE + SYNC, gate excluded
        assert_eq!(r0.sid_mod_freq, 44888);
        let note = module.patterns[0].get(6, 1, 3);
        assert!(note.note > 0 && note.instrument > 0);
        // Release row switches to noise and must not retrigger.
        let rel = module.patterns[0].get(7, 1, 3);
        assert_eq!(rel.note, NOTE_OFF);
        assert_eq!(rel.sid_ctrl, Some(0x80));
    }

    #[test]
    fn sid_parser_reports_errors() {
        let mut rsid = monty();
        rsid[0..4].copy_from_slice(b"RSID");
        match parse_psid(&rsid) {
            Err(crate::error::Ft2Error::Unsupported(msg)) => assert!(msg.contains("RSID")),
            other => panic!("expected unsupported RSID, got {other:?}"),
        }
        assert!(parse_psid(b"PSID").is_err());
        let mut bad = monty();
        bad[6..8].copy_from_slice(&0xffffu16.to_be_bytes());
        assert!(parse_psid(&bad).is_err());
    }
}
