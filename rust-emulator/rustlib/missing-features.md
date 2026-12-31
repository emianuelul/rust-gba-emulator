# Missing features checklist

What's missing or only half done in the emulator core, based on reading the code on 2026-12-31.

Sizes: **S** = an evening or less, **M** = a few days, **L** = a week or more.

Goal: emulator core done by the end of February, frontend by the end of March.

---

## Small tasks

- [ ] **Keypad interrupt** (S): in `update_key`, check KEYCNT. Bit 14 enables it. Bit 15 picks AND (all selected keys pressed) or OR (any selected key pressed). The selected keys that are down are `!keyinput & keycnt & 0x3FF`. When the condition holds, set IF bit 12.
- [ ] **SWI 0x06 Div / 0x07 DivArm** (S): inputs are r0 = numerator and r1 = denominator, both signed. Outputs are r0 = quotient, r1 = remainder, r3 = |quotient|. DivArm swaps the two inputs. Check for a zero denominator first, because `/ 0` panics even in release.
- [ ] **SWI 0x08 Sqrt** (S): `r0 = (r0 as f64).sqrt() as u32`
- [ ] **SWI 0x09 ArcTan / 0x0A ArcTan2** (S): use `f64::atan2`, then scale the result to the GBA's 0–0xFFFF angle range.
- [ ] **HALTCNT (0x04000301)** (S): games can halt by writing this register instead of calling SWI 0x02. Bit 7 = 0 means halt, bit 7 = 1 means stop. Add an arm in `sync_io_register`.
- [ ] **SWI 0x01 RegisterRamReset** (S): many games call it at boot to clear memory and registers. Each bit of r0 selects an area to clear.

## BIOS calls (`cpu/bios.rs`)

These are the arms that are still empty `{}`, most important first.

- [ ] **0x11 / 0x12 LZ77UnComp (WRAM / VRAM)** (M), **high**: many games store their graphics compressed. The VRAM version must write 16 bits at a time.
- [ ] **0x0E BgAffineSet / 0x0F ObjAffineSet** (M), **high** for games with rotation or scaling. They build PA–PD from an angle and a scale.
- [ ] **0x14 / 0x15 RLUnComp (WRAM / VRAM)** (S–M), medium
- [ ] **0x10 BitUnPack** (S–M), low to medium (fonts)
- [ ] **0x13 HuffUnComp** (M), low
- [ ] **0x16–0x18 Diff8/Diff16 UnFilter** (S), low
- [ ] **0x00 SoftReset** (S), low
- [ ] **0x03 Stop** (S), low
- [ ] **Sound calls 0x19, 0x1A–0x1F, 0x28, 0x2A** (S each): only needed once sound works. **0x1F MidiKey2Freq** is used by the most common sound engine.

## Graphics (PPU)

- [ ] **Colour effects: BLDCNT, BLDALPHA, BLDY** (M)
  - Brightness up/down (fades) only needs the top pixel, so do it first.
  - Alpha blending needs the **top two** pixels and which layer each came from, so `get_combined_layers` has to keep both.
  - OBJ mode 1 (semi-transparent sprites) always blends as the first target.
- [ ] **Windows: WIN0, WIN1, WININ, WINOUT, OBJ window** (M): for each pixel, a window decides which layers show and whether colour effects apply. OBJ mode 2 sprites don't draw; they only mark which pixels are inside the OBJ window.
- [ ] **Affine BG internal reference point** (S–M): `render_affine_scanline` works out `bgx + pb * screen_y` from scratch every line. On hardware, BGX/BGY are copied into internal registers at VBlank and whenever the game writes them, and those advance by PB/PD each line. Games that change BGX/BGY mid-frame (Mode 7-style floors) look wrong without it.
- [ ] **Mosaic, BG and OBJ** (S–M): round the source x/y down to a multiple of the mosaic size before the tile lookup. Rare.
- [ ] **Mode 4: colour index 0 is transparent** (S): today it draws palette entry 0.
- [ ] **Forced blank, DISPCNT bit 7** (S): check that it draws white and skips rendering.
- [ ] Sprite render-time limit and green swap (S): rare, only if a game needs them.

## Memory and saves

- [ ] **Save type detection** (S): search the ROM for `SRAM_V`, `FLASH_V`, `FLASH512_V`, `FLASH1M_V`, `EEPROM_V`.
- [ ] **Flash saves, 64 KB and 128 KB** (M): command protocol (chip ID, erase sector/chip, write byte, bank switch for 128 KB). There's a `TODO` in `memory/writes.rs`. Some games won't boot without it.
- [ ] **EEPROM saves, 512 B and 8 KB** (M): accessed through DMA3 at the top of ROM space, in a bit-serial format.
- [ ] **Save import/export to JS** (S): Rust exposes the save bytes, and the frontend stores them (IndexedDB).
- [ ] RTC, real-time clock (M): only some games (Pokémon Ruby/Sapphire/Emerald).

## Sound

- [ ] Sound registers 0x04000060–0x040000A8 stored and read back correctly (S)
- [ ] **DMA sound A/B**: FIFO plus **DMA start timing 3 ("special")**, which never fires right now (M). Most music uses this.
- [ ] PSG channels 1–4: square with sweep, square, wave, noise, with length, envelope and sweep (M–L)
- [ ] Mixing, SOUNDCNT_H/X volumes, sample-rate conversion (M)
- [ ] Output to Web Audio, AudioWorklet plus a ring buffer (M, frontend)

## Interrupts and other details

- [ ] Serial and Game Pak interrupts: never raised. Fine to leave out for single-player games.
- [ ] Serial / SIOCNT: link cable only, so skip it. Reads returning 0 is fine.
- [ ] WAITCNT prefetch buffer: the bit is parsed but not used for timing. Only matters for timing-sensitive games or test ROMs.

---

## Suggested timeline

| When | What |
|---|---|
| Week 1 | Keypad interrupt, Div/DivArm, Sqrt, ArcTan/ArcTan2, HALTCNT, RegisterRamReset |
| Week 2 | LZ77 and RL decompression, BgAffineSet/ObjAffineSet |
| Weeks 3–4 | Colour effects, windows, affine reference point, mode 4 transparency |
| Week 5 | Saves: detection, Flash, EEPROM, export to JS |
| Weeks 6–8 | Sound: DMA sound first, then PSG |
| If there's time | Mosaic, RTC, sound SWIs |
| March | Frontend, including Web Audio output and save storage |

Sound is the part most likely to overrun. The emulator is fully playable without it, so if it slips it can move into March next to the Web Audio work.
