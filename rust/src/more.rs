// More of Pyxel's API for MicroPython on the ESP32-S3: the length of the
// colour table, drawing on images, making data smaller.
// Copyright (c) 2026 haruka_apps. MIT License.

use crate::{get_image, set_last_error};

/// Shorten the colour table, or lengthen it with black.
#[no_mangle]
pub extern "C" fn pyxel_c_set_num_colors(n: u32) {
    pyxel::colors().resize(n.clamp(1, 256) as usize, 0);
}

/// Draw on an image. `op` is the method (see modmore.c); a holds its
/// arguments.
#[no_mangle]
pub extern "C" fn pyxel_c_image_draw(idx: u32, op: u32, a: *const f32, n: u32, col: u8) -> bool {
    let Some(img) = get_image(idx) else {
        set_last_error("image index out of range");
        return false;
    };
    let mut a7 = [0.0f32; 7];
    for (i, v) in a7.iter_mut().enumerate().take(n as usize) {
        *v = unsafe { *a.add(i) };
    }
    let [a, b, c, d, e, f, _] = a7;
    let mut i = img.borrow_mut();
    match op {
        0 => i.clear(col),
        1 => i.draw_line(a, b, c, d, col),
        2 => i.draw_rect(a, b, c, d, col),
        3 => i.draw_rect_border(a, b, c, d, col),
        4 => i.draw_circle(a, b, c, col),
        5 => i.draw_circle_border(a, b, c, col),
        6 => i.draw_ellipse(a, b, c, d, col),
        7 => i.draw_ellipse_border(a, b, c, d, col),
        8 => i.draw_triangle(a, b, c, d, e, f, col),
        9 => i.draw_triangle_border(a, b, c, d, e, f, col),
        10 => i.flood_fill(a, b, col),
        11 => i.set_dithering(a),
        12 if n == 0 => i.reset_clip_rect(),
        12 => i.set_clip_rect(a, b, c, d),
        13 if n == 0 => i.reset_camera(),
        13 => i.set_camera(a, b),
        14 if n == 0 => i.reset_color_map(),
        14 => i.map_color(a as u8, col),
        _ => return false,
    }
    true
}

/// Between two games.
#[no_mangle]
pub extern "C" fn pyxel_c_release() {
    crate::release_objects();
    pyxel::release_unused();
}

/// btnv(key): an axis or a position; for a button 0 or 1.
#[no_mangle]
pub extern "C" fn pyxel_c_btnv(key: u32) -> i32 {
    let axis = key >= pyxel::GAMEPAD1_AXIS_LEFTX && (key & 0xff) < 6;
    if axis || (pyxel::MOUSE_POS_X..=pyxel::MOUSE_WHEEL_Y).contains(&key) {
        pyxel::pyxel().button_value(key)
    } else {
        pyxel::pyxel().is_button_down(key) as i32
    }
}

/// `n` bytes made smaller (zlib format): writes at most `size` bytes to `out`.
/// Returns how many, or 0 if there is not enough room (or memory).
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_deflate(data: *const u8, n: usize, out: *mut u8, size: usize) -> usize {
    let (data, out) = unsafe { (std::slice::from_raw_parts(data, n), std::slice::from_raw_parts_mut(out, size)) };
    let mut z = flate2::Compress::new_with_window_bits(flate2::Compression::new(1), true, 12);
    match z.compress(data, out, flate2::FlushCompress::Finish) {
        Ok(flate2::Status::StreamEnd) => z.total_out() as usize,
        _ => 0,
    }
}

/// The other way round: true if there were exactly `size` bytes.
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_inflate(data: *const u8, n: usize, out: *mut u8, size: usize) -> bool {
    let (data, out) = unsafe { (std::slice::from_raw_parts(data, n), std::slice::from_raw_parts_mut(out, size)) };
    let mut z = flate2::Decompress::new_with_window_bits(true, 12);
    matches!(z.decompress(data, out, flate2::FlushDecompress::Finish), Ok(flate2::Status::StreamEnd))
        && z.total_out() == size as u64
}
