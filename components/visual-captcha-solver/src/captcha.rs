use std::io::{self, Read};

use crate::font::GLYPHS;

pub const WIDTH: usize = 200;
pub const HEIGHT: usize = 70;
const WAVE: [i8; WIDTH] = [
    0, 4, 8, 12, 16, 20, 23, 27, 31, 35, 39, 43, 47, 50, 54, 58, 61, 65, 68, 71, 75, 78, 81, 84,
    87, 90, 93, 96, 98, 101, 103, 105, 108, 110, 112, 114, 115, 117, 119, 120, 121, 122, 123, 124,
    125, 126, 126, 127, 127, 127, 127, 127, 127, 127, 126, 126, 125, 124, 123, 122, 121, 120, 119,
    117, 115, 114, 112, 110, 108, 105, 103, 101, 98, 96, 93, 90, 87, 84, 81, 78, 75, 71, 68, 65,
    61, 58, 54, 50, 47, 43, 39, 35, 31, 27, 23, 20, 16, 12, 8, 4, 0, -4, -8, -12, -16, -20, -23,
    -27, -31, -35, -39, -43, -47, -50, -54, -58, -61, -65, -68, -71, -75, -78, -81, -84, -87, -90,
    -93, -96, -98, -101, -103, -105, -108, -110, -112, -114, -115, -117, -119, -120, -121, -122,
    -123, -124, -125, -126, -126, -127, -127, -127, -127, -127, -127, -127, -126, -126, -125, -124,
    -123, -122, -121, -120, -119, -117, -115, -114, -112, -110, -108, -105, -103, -101, -98, -96,
    -93, -90, -87, -84, -81, -78, -75, -71, -68, -65, -61, -58, -54, -50, -47, -43, -39, -35, -31,
    -27, -23, -20, -16, -12, -8, -4,
];
const LETTERS: &[u8; 25] = b"abcdafahijklmnopqrstuvwxy";
pub const SYMBOLS: &str = "abcdfhijklmnopqrstuvwxy";
pub const SYMBOL_WIDTH: usize = 64;

pub struct Symbol {
    pub pixels: [u8; SYMBOL_WIDTH * HEIGHT],
    pub label: u8,
}

pub struct Captcha {
    pub pixels: [u8; WIDTH * HEIGHT],
    pub answer: String,
}

pub fn generate(random: &mut impl Read) -> io::Result<Captcha> {
    let mut character_values = [0; 5];
    let mut distortion = [0; WIDTH];
    let mut dot_bytes = [0; 400];
    let mut offsets = [0; 2];
    random.read_exact(&mut character_values)?;
    random.read_exact(&mut distortion)?;
    random.read_exact(&mut dot_bytes)?;
    random.read_exact(&mut offsets)?;

    let mut pixels = [255; WIDTH * HEIGHT];
    let vertical_offset = usize::from(offsets[0] & 0x7f);
    let horizontal_offset = usize::from(offsets[1] & 0x3f);
    let mut position = 30;
    let mut answer = String::with_capacity(character_values.len());
    for value in character_values {
        let glyph_index = usize::from(value % 25);
        answer.push(char::from(LETTERS[glyph_index]));
        position = draw_letter(
            &mut pixels,
            GLYPHS[glyph_index],
            position,
            &distortion,
            vertical_offset,
            horizontal_offset,
        );
    }
    draw_noise(&mut pixels, &distortion, &dot_bytes, vertical_offset);
    Ok(Captcha { pixels, answer })
}

pub fn generate_symbol(label: u8, random: &mut impl Read) -> io::Result<Symbol> {
    let glyph_index = LETTERS
        .iter()
        .position(|letter| *letter == label)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "unknown CAPTCHA symbol"))?;
    let mut character_values = [0; 5];
    let mut distortion = [0; WIDTH];
    let mut dot_bytes = [0; 400];
    let mut offsets = [0; 2];
    let mut selected = [0; 1];
    random.read_exact(&mut character_values)?;
    random.read_exact(&mut distortion)?;
    random.read_exact(&mut dot_bytes)?;
    random.read_exact(&mut offsets)?;
    random.read_exact(&mut selected)?;
    let crop_margin = 4 + usize::from(selected[0] / 5 % 17);
    let selected = usize::from(selected[0] % 5);
    let vertical_offset = usize::from(offsets[0] & 0x7f);
    let horizontal_offset = usize::from(offsets[1] & 0x3f);
    let mut scratch = [255; WIDTH * HEIGHT];
    let mut position = 30;
    for value in &character_values[..selected] {
        position = draw_letter(
            &mut scratch,
            GLYPHS[usize::from(*value % 25)],
            position,
            &distortion,
            vertical_offset,
            horizontal_offset,
        );
    }
    let mut pixels = [255; WIDTH * HEIGHT];
    draw_letter(
        &mut pixels,
        GLYPHS[glyph_index],
        position,
        &distortion,
        vertical_offset,
        horizontal_offset,
    );
    draw_noise(&mut pixels, &distortion, &dot_bytes, vertical_offset);
    let left = position.saturating_sub(crop_margin);
    let mut cropped = [255; SYMBOL_WIDTH * HEIGHT];
    for row in 0..HEIGHT {
        for column in 0..SYMBOL_WIDTH {
            if left + column < WIDTH {
                cropped[row * SYMBOL_WIDTH + column] = pixels[row * WIDTH + left + column];
            }
        }
    }
    Ok(Symbol {
        pixels: cropped,
        label,
    })
}

fn draw_noise(
    pixels: &mut [u8; WIDTH * HEIGHT],
    distortion: &[u8; WIDTH],
    dot_bytes: &[u8; 400],
    vertical_offset: usize,
) {
    draw_line(pixels, distortion, vertical_offset);
    for &bytes in dot_bytes.as_chunks::<4>().0 {
        let value = u32::from_le_bytes(bytes);
        let position = (value as usize) % (WIDTH * 67);
        for offset in [0, 1, 2, WIDTH, WIDTH + 1, WIDTH + 2] {
            pixels[position + offset] = 255;
        }
    }
}

fn draw_letter(
    pixels: &mut [u8; WIDTH * HEIGHT],
    glyph: &[i8],
    position: usize,
    distortion: &[u8; WIDTH],
    vertical_offset: usize,
    horizontal_offset: usize,
) -> usize {
    let mut row = 0;
    let mut column = 0;
    let mut rightmost = position;
    let mut vertical_wave = vertical_offset + position;
    let mut horizontal_wave = horizontal_offset + position;
    for &value in glyph {
        match value {
            -101 => break,
            -100 => {
                row += 1;
                column = 0;
                vertical_wave = vertical_offset + position;
            }
            value if value < 0 => column += usize::from(value.unsigned_abs()),
            value => {
                let vertical_skew = isize::from(WAVE[vertical_wave % WIDTH] / 16);
                vertical_wave = vertical_wave % WIDTH
                    + usize::from(distortion[(position + column) % WIDTH] & 1)
                    + 1;
                let horizontal_skew = isize::from(WAVE[horizontal_wave % WIDTH] / 70);
                horizontal_wave = horizontal_wave % WIDTH + usize::from(distortion[row] & 1);
                let base_pixel = (16 + row) * WIDTH + position + column;
                let skew = vertical_skew
                    * isize::try_from(WIDTH).expect("image width fits in isize")
                    + horizontal_skew;
                let index = base_pixel.wrapping_add_signed(skew);
                if let Some(pixel) = pixels.get_mut(index) {
                    *pixel = value.cast_unsigned() << 4;
                }
                rightmost = rightmost.max(position + column);
                column += 1;
            }
        }
    }
    rightmost
}

fn draw_line(pixels: &mut [u8; WIDTH * HEIGHT], distortion: &[u8; WIDTH], offset: usize) {
    let mut wave = offset;
    for (column, value) in distortion.iter().enumerate().take(WIDTH - 1) {
        let skew = isize::from(WAVE[wave % WIDTH] / 16);
        wave = wave % WIDTH + usize::from(value & 4);
        let position = 45_usize.wrapping_add_signed(skew) * WIDTH + column;
        for offset in [0, 1, WIDTH, WIDTH + 1] {
            pixels[position + offset] = 0;
        }
    }
}
