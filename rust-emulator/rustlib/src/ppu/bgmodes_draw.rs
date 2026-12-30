use crate::{
    memory::GBAMemory,
    ppu::{
        Ppu,
        registers::{OAMObj, RegBgxcnt, RegTileData},
    },
    util::constants::{HDRAW_PIXELS, KB, OAM_PRAM_START, OAM_SPRITES_ADDR, PRAM_START, VRAM_START},
};

// COLOR INDEX 0 IN PRAM IS CONSIDERED FULLY TRANSPARENT

fn convert_bgr555_rgba(bgr: u16) -> u32 {
    let r = 0b11111 & bgr;
    let g = 0b11111 & (bgr >> 5);
    let b = 0b11111 & (bgr >> 10);

    let r8 = ((r << 3) | (r >> 2)) as u32;
    let g8 = ((g << 3) | (g >> 2)) as u32;
    let b8 = ((b << 3) | (b >> 2)) as u32;

    (0xFF << 24) | (b8 << 16) | (g8 << 8) | r8
}

pub struct BGLayer {
    pub bg_index: usize,
    pub cnt: RegBgxcnt,
    pub xy: (u16, u16),
    pub sc_addr: u32,
    pub width: u16,
    pub height: u16,
    pub scanline: [Option<u16>; HDRAW_PIXELS as usize],
    pub kind: bool, // 0 - text; 1 - affine
}

impl Ppu {
    pub fn obj_draw_scanline(
        &self,
        memory: &GBAMemory,
        screen_y: u8,
        obj: &OAMObj,
        scanline: &mut [Option<(u8, u32)>; HDRAW_PIXELS as usize],
        obj_char_vram_mapping: bool,
        bitmap_mode: bool,
    ) {
        let (tex_w, tex_h) = if obj.atr0.rot_scale && obj.atr0.double_size {
            (obj.width / 2, obj.height / 2)
        } else {
            (obj.width, obj.height)
        };

        let stride: u32 = if obj_char_vram_mapping {
            let width_tiles = tex_w / 8;
            if obj.atr0.colors_palettes {
                width_tiles * 2
            } else {
                width_tiles
            }
        } else {
            32
        };

        if !obj.atr0.rot_scale {
            let sprite_y = if obj.atr1.vflip {
                obj.height - screen_y.wrapping_sub(obj.atr0.y_coord) as u32 - 1
            } else {
                screen_y.wrapping_sub(obj.atr0.y_coord) as u32
            };

            for i in 0..obj.width {
                let sprite_x = if obj.atr1.hflip {
                    obj.width - 1 - i
                } else {
                    i
                };

                let screen_x: u16 = (obj.atr1.x_coord + i as u16) % 512;
                if screen_x >= HDRAW_PIXELS as u16 {
                    continue;
                }

                if let Some(color) =
                    self.obj_pixel(memory, obj, sprite_x, sprite_y, stride, bitmap_mode)
                    && scanline[screen_x as usize].is_none_or(|pixel| obj.atr2.priority < pixel.0)
                {
                    scanline[screen_x as usize] = Some((obj.atr2.priority, color));
                }
            }
        } else {
            let [pa, pb, pc, pd] = self.get_affine_params(obj.atr1.rot_scale_param as u32);

            let half_w = obj.width as i32 / 2;
            let half_h = obj.height as i32 / 2;

            let iy = screen_y.wrapping_sub(obj.atr0.y_coord) as i32 - half_h;

            for i in 0..obj.width {
                let screen_x = (obj.atr1.x_coord + i as u16) % 512;
                if screen_x >= HDRAW_PIXELS as u16 {
                    continue;
                }

                let ix = i as i32 - half_w;

                let tx = ((pa * ix + pb * iy) >> 8) + tex_w as i32 / 2;
                let ty = ((pc * ix + pd * iy) >> 8) + tex_h as i32 / 2;

                if tx < 0 || ty < 0 || tx >= tex_w as i32 || ty >= tex_h as i32 {
                    continue;
                }

                if let Some(color) =
                    self.obj_pixel(memory, obj, tx as u32, ty as u32, stride, bitmap_mode)
                    && scanline[screen_x as usize].is_none_or(|pixel| obj.atr2.priority < pixel.0)
                {
                    scanline[screen_x as usize] = Some((obj.atr2.priority, color));
                }
            }
        }
    }

    fn obj_pixel(
        &self,
        memory: &GBAMemory,
        obj: &OAMObj,
        sprite_x: u32,
        sprite_y: u32,
        stride: u32,
        bitmap_mode: bool,
    ) -> Option<u32> {
        let tile_x = sprite_x / 8;
        let tile_y = sprite_y / 8;

        let tile_pixel_x = sprite_x % 8;
        let tile_pixel_y = sprite_y % 8;

        let start_tile = obj.atr2.tile_number;
        let tile_number = if obj.atr0.colors_palettes {
            (start_tile as u32 + tile_y * stride + tile_x * 2) & 0x3FF
        } else {
            (start_tile as u32 + tile_y * stride + tile_x) & 0x3FF
        };

        if tile_number < 512 && bitmap_mode {
            return None;
        }

        let pixel_data_addr = if obj.atr0.colors_palettes {
            OAM_SPRITES_ADDR + tile_number * 32 + tile_pixel_y * 8 + tile_pixel_x
        } else {
            OAM_SPRITES_ADDR + tile_number * 32 + tile_pixel_y * 4 + tile_pixel_x / 2
        };

        let pixel_data = memory.peek8(pixel_data_addr);

        let palette_bank = obj.atr2.palette_number;
        let palette_index = if obj.atr0.colors_palettes {
            pixel_data
        } else {
            if tile_pixel_x.is_multiple_of(2) {
                pixel_data & 0b1111
            } else {
                pixel_data >> 4
            }
        };

        if palette_index == 0 {
            return None;
        }

        let palette_addr = if obj.atr0.colors_palettes {
            OAM_PRAM_START + palette_index as u32 * 2
        } else {
            OAM_PRAM_START + (palette_bank as u32 * 16 + palette_index as u32) * 2
        };

        Some(convert_bgr555_rgba(memory.peek16(palette_addr)))
    }

    fn render_text_scanline(&self, memory: &GBAMemory, layer: &mut BGLayer, screen_y: u8) {
        for screen_x in 0..HDRAW_PIXELS {
            let map_x = (screen_x as u16 + layer.xy.0) % layer.width;
            let map_y = (screen_y as u16 + layer.xy.1) % layer.height;

            let mut tile_x: u32 = map_x as u32 / 8;
            let tile_pixel_x = map_x % 8;
            let mut tile_y: u32 = map_y as u32 / 8;
            let tile_pixel_y = map_y % 8;

            let block_offset_x: u32 = if tile_x >= 32 {
                1
            } else {
                0
            };
            let block_offset_y: u32 = if tile_y >= 32 {
                2
            } else {
                0
            };
            let block_offset = block_offset_y + block_offset_x;

            tile_x %= 32;
            tile_y %= 32;

            let screenblock_addr = layer.sc_addr + block_offset * 2 * KB;
            let tile_index = tile_y * 32 + tile_x;
            let tile_addr = screenblock_addr + tile_index * 2;

            let tile_data: RegTileData = memory.peek16(tile_addr).into();

            let color_depth_bytes: u32 = if layer.cnt.colors_palettes {
                8
            } else {
                4
            };
            let tile_pixels_addr = VRAM_START
                + layer.cnt.char_base_block as u32 * 16 * KB
                + tile_data.tile_number as u32 * color_depth_bytes * 8;

            let curr_x = if tile_data.hflip {
                7 - tile_pixel_x
            } else {
                tile_pixel_x
            };
            let curr_y = if tile_data.vflip {
                7 - tile_pixel_y
            } else {
                tile_pixel_y
            };

            let color = if layer.cnt.colors_palettes {
                let offset = curr_y as u32 * 8 + curr_x as u32;
                let idx = memory.peek8(tile_pixels_addr + offset) as u32;
                if idx == 0 {
                    None
                } else {
                    Some(memory.peek16(PRAM_START + idx * 2))
                }
            } else {
                let offset = curr_y as u32 * 4 + curr_x as u32 / 2;
                let byte = memory.peek8(tile_pixels_addr + offset) as u32;
                let nib = if curr_x.is_multiple_of(2) {
                    byte & 0x0F
                } else {
                    byte >> 4
                };
                if nib == 0 {
                    None
                } else {
                    let idx = tile_data.palette_number as u32 * 16 + nib;
                    Some(memory.peek16(PRAM_START + idx * 2))
                }
            };
            layer.scanline[screen_x as usize] = color;
        }
    }

    fn render_affine_scanline(&self, memory: &GBAMemory, layer: &mut BGLayer, screen_y: u8) {
        let bg = layer.bg_index - 2;

        let bgx = memory.registers.bgx[bg];
        let bgy = memory.registers.bgy[bg];
        let [pa, pb, pc, pd] = memory.registers.bgp[bg].map(|p| p as i32);

        let char_base = VRAM_START + layer.cnt.char_base_block as u32 * 16 * KB;
        let sc_addr = VRAM_START + layer.cnt.screen_base_block as u32 * 2 * KB;

        let (map_size, tiles_per_row): (i32, u32) = match layer.cnt.screen_size {
            0 => (128, 16),
            1 => (256, 32),
            2 => (512, 64),
            3 => (1024, 128),
            _ => unreachable!(),
        };
        let wrap = layer.cnt.display_area_overflow;

        let mut row_x = bgx + pb * screen_y as i32;
        let mut row_y = bgy + pd * screen_y as i32;

        for screen_x in 0..HDRAW_PIXELS {
            let mut tex_x = row_x >> 8;
            let mut tex_y = row_y >> 8;

            let in_bounds;
            if wrap {
                tex_x = tex_x.rem_euclid(map_size);
                tex_y = tex_y.rem_euclid(map_size);
                in_bounds = true;
            } else {
                in_bounds = tex_x >= 0 && tex_x < map_size && tex_y >= 0 && tex_y < map_size;
            }

            let color: Option<u16> = if !in_bounds {
                None
            } else {
                let tile_col = (tex_x / 8) as u32;
                let tile_row = (tex_y / 8) as u32;
                let pixel_x = (tex_x % 8) as u32;
                let pixel_y = (tex_y % 8) as u32;
                let entry = tile_row * tiles_per_row + tile_col;

                let tile_number = memory.peek8(sc_addr + entry) as u32;

                let tile_base = char_base + tile_number * 64;
                let pal_index = memory.peek8(tile_base + pixel_y * 8 + pixel_x) as u32;
                if pal_index == 0 {
                    None
                } else {
                    Some(memory.peek16(PRAM_START + pal_index * 2))
                }
            };

            layer.scanline[screen_x as usize] = color;
            row_x += pa;
            row_y += pc;
        }
    }
}

fn get_combined_layers(
    layers: &mut [BGLayer],
    obj_scanline: &[Option<(u8, u32)>; HDRAW_PIXELS as usize],
) -> [Option<u32>; HDRAW_PIXELS as usize] {
    let mut final_scanline = [None; HDRAW_PIXELS as usize];
    layers.sort_by_key(|a| (a.cnt.bg_priority, a.bg_index));

    for i in 0..HDRAW_PIXELS as usize {
        for layer in layers.iter() {
            if let Some((obj_priority, color)) = obj_scanline[i]
                && obj_priority <= layer.cnt.bg_priority
            {
                final_scanline[i] = Some(color);
                break;
            }

            if let Some(bgr) = layer.scanline[i] {
                final_scanline[i] = Some(convert_bgr555_rgba(bgr));
                break;
            }
        }

        if final_scanline[i].is_none()
            && let Some((_, color)) = obj_scanline[i]
        {
            final_scanline[i] = Some(color);
        }
    }

    final_scanline
}

fn merge_obj_pixel(bg_color: u32, bg_priority: u8, obj_pixel: Option<(u8, u32)>) -> u32 {
    match obj_pixel {
        Some((obj_priority, color)) if obj_priority <= bg_priority => color,
        _ => bg_color,
    }
}

fn get_output_scanline(
    backdrop: u32,
    combined: &[Option<u32>; HDRAW_PIXELS as usize],
) -> [u32; HDRAW_PIXELS as usize] {
    let mut output = [0u32; HDRAW_PIXELS as usize];
    for i in 0..HDRAW_PIXELS as usize {
        output[i] = combined[i].unwrap_or(backdrop);
    }
    output
}

impl Ppu {
    pub fn bgm0_draw_scanline(
        &self,
        memory: &GBAMemory,
        screen_y: u8,
        layers: &mut [BGLayer],
        obj_scanline: &[Option<(u8, u32)>; HDRAW_PIXELS as usize],
    ) -> [u32; HDRAW_PIXELS as usize] {
        for layer in layers.iter_mut() {
            self.render_text_scanline(memory, layer, screen_y);
        }

        let combined_scanline = get_combined_layers(layers, obj_scanline);

        let backdrop = convert_bgr555_rgba(memory.peek16(PRAM_START));
        get_output_scanline(backdrop, &combined_scanline)
    }

    pub fn bgm1_draw_scanline(
        &self,
        memory: &GBAMemory,
        screen_y: u8,
        layers: &mut [BGLayer],
        obj_scanline: &[Option<(u8, u32)>; HDRAW_PIXELS as usize],
    ) -> [u32; HDRAW_PIXELS as usize] {
        for layer in layers.iter_mut() {
            if layer.kind {
                self.render_affine_scanline(memory, layer, screen_y);
            } else {
                self.render_text_scanline(memory, layer, screen_y);
            }
        }

        let combined_scanline = get_combined_layers(layers, obj_scanline);
        let backdrop = convert_bgr555_rgba(memory.peek16(PRAM_START));

        get_output_scanline(backdrop, &combined_scanline)
    }

    pub fn bgm2_draw_scanline(
        &self,
        memory: &GBAMemory,
        screen_y: u8,
        layers: &mut [BGLayer],
        obj_scanline: &[Option<(u8, u32)>; HDRAW_PIXELS as usize],
    ) -> [u32; HDRAW_PIXELS as usize] {
        for layer in layers.iter_mut() {
            self.render_affine_scanline(memory, layer, screen_y);
        }

        let combined_scanline = get_combined_layers(layers, obj_scanline);
        let backdrop = convert_bgr555_rgba(memory.peek16(PRAM_START));

        get_output_scanline(backdrop, &combined_scanline)
    }

    pub fn bgm3_draw_scanline(
        &self,
        memory: &GBAMemory,
        scanline_index: u8,
        obj_scanline: &[Option<(u8, u32)>; HDRAW_PIXELS as usize],
    ) -> [u32; HDRAW_PIXELS as usize] {
        // MODE 3 - 15bit colors, no pallette ram
        let mut scanline = [0u32; HDRAW_PIXELS as usize];
        let bg_priority = memory.registers.bgcnt[2].bg_priority;
        for i in 0..(HDRAW_PIXELS as u32) {
            let arr_index = (scanline_index as u32 * HDRAW_PIXELS as u32 + i) as usize;
            let addr = VRAM_START + (arr_index as u32) * 2;
            let pixel = memory.peek16(addr);
            scanline[i as usize] = merge_obj_pixel(
                convert_bgr555_rgba(pixel),
                bg_priority,
                obj_scanline[i as usize],
            );
        }
        scanline
    }

    pub fn bgm4_draw_scanline(
        &self,
        memory: &GBAMemory,
        scanline_index: u8,
        selected_frame_addr: u32,
        obj_scanline: &[Option<(u8, u32)>; HDRAW_PIXELS as usize],
    ) -> [u32; HDRAW_PIXELS as usize] {
        // MODE 4 - 8bit colors, 256/1 palette
        let mut scanline = [0u32; HDRAW_PIXELS as usize];
        let bg_priority = memory.registers.bgcnt[2].bg_priority;
        for i in 0..(HDRAW_PIXELS as u32) {
            let arr_index = scanline_index as u32 * HDRAW_PIXELS as u32 + i;
            let addr = selected_frame_addr + arr_index;
            let pram_index = memory.peek8(addr) as u32;
            let pixel = memory.peek16(PRAM_START + pram_index * 2);
            scanline[i as usize] = merge_obj_pixel(
                convert_bgr555_rgba(pixel),
                bg_priority,
                obj_scanline[i as usize],
            );
        }
        scanline
    }

    pub fn bgm5_draw_scanline(
        &self,
        memory: &GBAMemory,
        scanline_index: u8,
        selected_frame_addr: u32,
        obj_scanline: &[Option<(u8, u32)>; HDRAW_PIXELS as usize],
    ) -> [u32; HDRAW_PIXELS as usize] {
        // MODE 5 - 16bit colors, 160x128, no pallette ram
        let mut scanline = [0u32; HDRAW_PIXELS as usize];
        let backdrop = convert_bgr555_rgba(memory.peek16(PRAM_START));
        let bg_priority = memory.registers.bgcnt[2].bg_priority;
        for i in 0..(HDRAW_PIXELS as u32) {
            let color = if i < 160 && scanline_index < 128 {
                let addr = selected_frame_addr + (scanline_index as u32 * 160 + i) * 2;
                merge_obj_pixel(
                    convert_bgr555_rgba(memory.peek16(addr)),
                    bg_priority,
                    obj_scanline[i as usize],
                )
            } else {
                match obj_scanline[i as usize] {
                    Some((_, color)) => color,
                    None => backdrop,
                }
            };
            scanline[i as usize] = color;
        }
        scanline
    }
}
