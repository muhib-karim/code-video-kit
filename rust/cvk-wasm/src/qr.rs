use std::fmt::Write;

const MAX_VERSION: usize = 10;
const MAX_SIZE: usize = MAX_VERSION * 4 + 17; // 57

const ECC_CODEWORDS_PER_BLOCK: [[usize; 11]; 4] = [
    [0, 7, 10, 15, 20, 26, 18, 20, 24, 30, 18],
    [0, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26],
    [0, 13, 22, 18, 26, 18, 24, 18, 22, 20, 24],
    [0, 17, 28, 22, 16, 22, 28, 26, 26, 24, 28],
];

const NUM_ERROR_CORRECTION_BLOCKS: [[usize; 11]; 4] = [
    [0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 4],
    [0, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5],
    [0, 1, 1, 2, 2, 4, 4, 6, 6, 8, 8],
    [0, 1, 1, 2, 4, 4, 4, 5, 6, 8, 8],
];

const FORMAT_BITS: [u32; 4] = [1, 0, 3, 2];

const fn build_gf_tables() -> ([u8; 512], [u8; 256]) {
    let mut exp = [0u8; 512];
    let mut log = [0u8; 256];
    let mut x: u16 = 1;
    let mut i = 0;
    while i < 255 {
        exp[i] = x as u8;
        exp[i + 255] = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if (x & 0x100) != 0 {
            x ^= 0x11d;
        }
        i += 1;
    }
    exp[510] = exp[0];
    exp[511] = exp[1];
    (exp, log)
}

const GF_TABLES: ([u8; 512], [u8; 256]) = build_gf_tables();

#[inline(always)]
fn gf_mul(a: u8, b: u8) -> u8 {
    if a == 0 || b == 0 {
        return 0;
    }
    let idx = GF_TABLES.1[a as usize] as usize + GF_TABLES.1[b as usize] as usize;
    GF_TABLES.0[idx]
}

#[inline]
fn num_raw_data_modules(ver: usize) -> usize {
    let mut result = (16 * ver + 128) * ver + 64;
    if ver >= 2 {
        let num_align = ver / 7 + 2;
        result -= (25 * num_align - 10) * num_align - 55;
        if ver >= 7 {
            result -= 36;
        }
    }
    result
}

#[inline]
fn num_data_codewords(ver: usize, ecl: usize) -> usize {
    num_raw_data_modules(ver) / 8 - ECC_CODEWORDS_PER_BLOCK[ecl][ver] * NUM_ERROR_CORRECTION_BLOCKS[ecl][ver]
}

pub fn choose_version(byte_len: usize, ecl: usize) -> Option<usize> {
    if ecl >= 4 {
        return None;
    }
    for ver in 1..=MAX_VERSION {
        let cc_bits = if ver <= 9 { 8 } else { 16 };
        let needed = 4 + cc_bits + byte_len.saturating_mul(8);
        if needed <= num_data_codewords(ver, ecl) * 8 {
            return Some(ver);
        }
    }
    None
}

fn alignment_positions(ver: usize) -> ([usize; 7], usize) {
    let mut out = [0usize; 7];
    if ver == 1 {
        return (out, 0);
    }
    let size = ver * 4 + 17;
    let num_align = ver / 7 + 2;
    let denom = num_align * 2 - 2;
    let step = (ver * 4 + 4).div_ceil(denom) * 2;
    out[0] = 6;
    let mut pos = size - 7;
    let mut count = 1;
    while count < num_align {
        let mut k = count;
        while k > 1 {
            out[k] = out[k - 1];
            k -= 1;
        }
        out[1] = pos;
        count += 1;
        pos = pos.saturating_sub(step);
    }
    (out, count)
}

fn rs_divisor(degree: usize) -> ([u8; 32], usize) {
    let mut result = [0u8; 32];
    result[degree - 1] = 1;
    let mut root: u8 = 1;
    for _ in 0..degree {
        for j in 0..degree {
            result[j] = gf_mul(result[j], root);
            if j + 1 < degree {
                result[j] ^= result[j + 1];
            }
        }
        root = gf_mul(root, 0x02);
    }
    (result, degree)
}

fn rs_remainder(data: &[u8], divisor: &[u8], out: &mut [u8]) {
    let deg = divisor.len();
    for slot in out.iter_mut().take(deg) {
        *slot = 0;
    }
    for &b in data {
        let factor = b ^ out[0];
        out.copy_within(1..deg, 0);
        out[deg - 1] = 0;
        if factor != 0 {
            let log_f = GF_TABLES.1[factor as usize] as usize;
            for i in 0..deg {
                let d = divisor[i];
                if d != 0 {
                    out[i] ^= GF_TABLES.0[GF_TABLES.1[d as usize] as usize + log_f];
                }
            }
        }
    }
}

#[inline(always)]
fn get_bit(x: u32, i: u32) -> u8 {
    ((x >> i) & 1) as u8
}

#[inline]
fn draw_format_into(modules: &mut [u8], is_fn: &mut [u8], size: usize, ecl: usize, mask: u32, mark_fn: bool) {
    let data = (FORMAT_BITS[ecl] << 3) | mask;
    let mut rem = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    }
    let fbits = ((data << 10) | rem) ^ 0x5412;
    let mut put = |x: usize, y: usize, dark: u8| {
        let idx = y * size + x;
        modules[idx] = dark;
        if mark_fn {
            is_fn[idx] = 1;
        }
    };
    for i in 0..=5 {
        put(8, i, get_bit(fbits, i as u32));
    }
    put(8, 7, get_bit(fbits, 6));
    put(8, 8, get_bit(fbits, 7));
    put(7, 8, get_bit(fbits, 8));
    for i in 9..15 {
        put(14 - i, 8, get_bit(fbits, i as u32));
    }
    for i in 0..8 {
        put(size - 1 - i, 8, get_bit(fbits, i as u32));
    }
    for i in 8..15 {
        put(8, size - 15 + i, get_bit(fbits, i as u32));
    }
    put(8, size - 8, 1);
}

#[inline]
fn apply_mask_into<const MASK: u8>(base: &[u8], is_fn: &[u8], dst: &mut [u8], size: usize) {
    for y in 0..size {
        let row_off = y * size;
        let b_row = &base[row_off..row_off + size];
        let f_row = &is_fn[row_off..row_off + size];
        let d_row = &mut dst[row_off..row_off + size];
        match MASK {
            0 => {
                let mut inv = (y & 1) == 0;
                for x in 0..size {
                    d_row[x] = b_row[x] ^ (u8::from(inv) & (f_row[x] ^ 1));
                    inv = !inv;
                }
            }
            1 => {
                let inv = u8::from((y & 1) == 0);
                for x in 0..size {
                    d_row[x] = b_row[x] ^ (inv & (f_row[x] ^ 1));
                }
            }
            2 => {
                let mut x3 = 0u8;
                for x in 0..size {
                    let inv = u8::from(x3 == 0);
                    d_row[x] = b_row[x] ^ (inv & (f_row[x] ^ 1));
                    x3 += 1;
                    if x3 == 3 {
                        x3 = 0;
                    }
                }
            }
            3 => {
                let mut s3 = (y % 3) as u8;
                for x in 0..size {
                    let inv = u8::from(s3 == 0);
                    d_row[x] = b_row[x] ^ (inv & (f_row[x] ^ 1));
                    s3 += 1;
                    if s3 == 3 {
                        s3 = 0;
                    }
                }
            }
            4 => {
                let y2 = (y >> 1) & 1;
                let mut x3_cnt = 0u8;
                let mut x3_par = 0usize;
                for x in 0..size {
                    let inv = u8::from(((x3_par + y2) & 1) == 0);
                    d_row[x] = b_row[x] ^ (inv & (f_row[x] ^ 1));
                    x3_cnt += 1;
                    if x3_cnt == 3 {
                        x3_cnt = 0;
                        x3_par ^= 1;
                    }
                }
            }
            5 => {
                let y_even = (y & 1) == 0;
                let y_m3 = (y % 3) == 0;
                let mut x3 = 0u8;
                for x in 0..size {
                    let prod_even = y_even || ((x & 1) == 0);
                    let prod_m3 = y_m3 || (x3 == 0);
                    let inv = u8::from(prod_even && prod_m3);
                    d_row[x] = b_row[x] ^ (inv & (f_row[x] ^ 1));
                    x3 += 1;
                    if x3 == 3 {
                        x3 = 0;
                    }
                }
            }
            6 => {
                let y_m2 = y & 1;
                let y_m3 = (y % 3) as u8;
                let mut x3 = 0u8;
                for x in 0..size {
                    let p2 = ((x & 1) & y_m2) as u8;
                    let mut p3 = x3 * y_m3;
                    if p3 >= 3 {
                        p3 -= 3;
                    }
                    let inv = u8::from(((p2 + p3) & 1) == 0);
                    d_row[x] = b_row[x] ^ (inv & (f_row[x] ^ 1));
                    x3 += 1;
                    if x3 == 3 {
                        x3 = 0;
                    }
                }
            }
            _ => {
                let y_m2 = y & 1;
                let y_m3 = (y % 3) as u8;
                let mut x3 = 0u8;
                for x in 0..size {
                    let s2 = ((x + y_m2) & 1) as u8;
                    let mut p3 = x3 * y_m3;
                    if p3 >= 3 {
                        p3 -= 3;
                    }
                    let inv = u8::from(((s2 + p3) & 1) == 0);
                    d_row[x] = b_row[x] ^ (inv & (f_row[x] ^ 1));
                    x3 += 1;
                    if x3 == 3 {
                        x3 = 0;
                    }
                }
            }
        }
    }
}

/// Single-pass row-major penalty evaluation (rules 1, 2, 4 — bit-identical to JS).
#[inline]
fn penalty_single_pass(m: &[u8], size: usize) -> u32 {
    let mut result = 0u32;
    let mut dark = 0usize;
    let mut col_color = [0u8; MAX_SIZE];
    let mut col_run = [0u8; MAX_SIZE];

    // Row 0
    {
        let r0 = &m[..size];
        let mut h_color = r0[0];
        let mut h_run = 1u8;
        dark += h_color as usize;
        col_color[0] = h_color;
        col_run[0] = 1;
        for x in 1..size {
            let c = r0[x];
            dark += c as usize;
            col_color[x] = c;
            col_run[x] = 1;
            if c == h_color {
                h_run += 1;
                if h_run == 5 {
                    result += 3;
                } else if h_run > 5 {
                    result += 1;
                }
            } else {
                h_color = c;
                h_run = 1;
            }
        }
    }

    // Rows 1..size: horizontal runs + vertical runs + 2x2 blocks + dark count in ONE cache-friendly pass!
    for y in 1..size {
        let prev = &m[(y - 1) * size..y * size];
        let row = &m[y * size..(y + 1) * size];
        let c0 = row[0];
        dark += c0 as usize;
        let mut h_color = c0;
        let mut h_run = 1u8;
        if c0 == col_color[0] {
            col_run[0] += 1;
            if col_run[0] == 5 {
                result += 3;
            } else if col_run[0] > 5 {
                result += 1;
            }
        } else {
            col_color[0] = c0;
            col_run[0] = 1;
        }

        for x in 1..size {
            let c = row[x];
            dark += c as usize;
            // Horizontal run
            if c == h_color {
                h_run += 1;
                if h_run == 5 {
                    result += 3;
                } else if h_run > 5 {
                    result += 1;
                }
            } else {
                h_color = c;
                h_run = 1;
            }
            // Vertical run
            if c == col_color[x] {
                col_run[x] += 1;
                if col_run[x] == 5 {
                    result += 3;
                } else if col_run[x] > 5 {
                    result += 1;
                }
            } else {
                col_color[x] = c;
                col_run[x] = 1;
            }
            // 2x2 block ending at (x, y)
            if c == row[x - 1] && c == prev[x] && c == prev[x - 1] {
                result += 3;
            }
        }
    }

    let total = size * size;
    let diff = (dark * 20).abs_diff(total * 10);
    let ceil_div = if diff == 0 { 0 } else { diff.div_ceil(total) };
    let k = ceil_div.saturating_sub(1);
    result += (k as u32) * 10;
    result
}

fn encode_qr_into(bytes: &[u8], ecl: usize, out_modules: &mut [u8; MAX_SIZE * MAX_SIZE]) -> Option<(usize, usize)> {
    let ver = choose_version(bytes.len(), ecl)?;
    let size = ver * 4 + 17;
    let cap_codewords = num_data_codewords(ver, ecl);

    let mut data_codewords = [0u8; 300];
    let mut bit_pos: usize = 0;
    #[inline]
    fn push_bits(buf: &mut [u8], bit_pos: &mut usize, val: u32, len: usize) {
        for i in (0..len).rev() {
            if ((val >> i) & 1) != 0 {
                buf[*bit_pos >> 3] |= 1 << (7 - (*bit_pos & 7));
            }
            *bit_pos += 1;
        }
    }
    push_bits(&mut data_codewords, &mut bit_pos, 0x4, 4);
    push_bits(&mut data_codewords, &mut bit_pos, bytes.len() as u32, if ver <= 9 { 8 } else { 16 });
    for &b in bytes {
        push_bits(&mut data_codewords, &mut bit_pos, b as u32, 8);
    }
    let cap_bits = cap_codewords * 8;
    let term = 4.min(cap_bits - bit_pos);
    push_bits(&mut data_codewords, &mut bit_pos, 0, term);
    let align_pad = (8 - (bit_pos & 7)) & 7;
    push_bits(&mut data_codewords, &mut bit_pos, 0, align_pad);
    let mut pad_byte = 0xec_u32;
    while bit_pos < cap_bits {
        push_bits(&mut data_codewords, &mut bit_pos, pad_byte, 8);
        pad_byte ^= 0xec ^ 0x11;
    }

    let num_blocks = NUM_ERROR_CORRECTION_BLOCKS[ecl][ver];
    let block_ecc_len = ECC_CODEWORDS_PER_BLOCK[ecl][ver];
    let raw_codewords = num_raw_data_modules(ver) / 8;
    let num_short_blocks = num_blocks - (raw_codewords % num_blocks);
    let short_block_len = raw_codewords / num_blocks;
    let short_data_len = short_block_len - block_ecc_len;
    let (div_arr, div_len) = rs_divisor(block_ecc_len);
    let divisor = &div_arr[..div_len];

    let mut blocks = [[0u8; 160]; 8];
    let block_stride = short_data_len + 1 + block_ecc_len;
    let mut k = 0usize;
    let mut ecc_buf = [0u8; 32];
    for (i, block) in blocks.iter_mut().enumerate().take(num_blocks) {
        let dat_len = short_data_len + usize::from(i >= num_short_blocks);
        let dat = &data_codewords[k..k + dat_len];
        k += dat_len;
        rs_remainder(dat, divisor, &mut ecc_buf[..block_ecc_len]);
        block[..dat_len].copy_from_slice(dat);
        let ecc_start = if i < num_short_blocks {
            block[dat_len] = 0;
            dat_len + 1
        } else {
            dat_len
        };
        block[ecc_start..ecc_start + block_ecc_len].copy_from_slice(&ecc_buf[..block_ecc_len]);
    }

    let mut codewords = [0u8; 400];
    let mut cw_len = 0usize;
    for i in 0..block_stride {
        for (j, block) in blocks.iter().enumerate().take(num_blocks) {
            if i != short_data_len || j >= num_short_blocks {
                codewords[cw_len] = block[i];
                cw_len += 1;
            }
        }
    }

    let area = size * size;
    let mut base = [0u8; MAX_SIZE * MAX_SIZE];
    let mut is_fn = [0u8; MAX_SIZE * MAX_SIZE];
    let set_fn = |modules: &mut [u8], is_fn: &mut [u8], x: usize, y: usize, dark: u8| {
        let idx = y * size + x;
        modules[idx] = dark;
        is_fn[idx] = 1;
    };

    for i in 0..size {
        let dark = u8::from((i & 1) == 0);
        set_fn(&mut base, &mut is_fn, 6, i, dark);
        set_fn(&mut base, &mut is_fn, i, 6, dark);
    }

    let finder = |modules: &mut [u8], is_fn: &mut [u8], cx: isize, cy: isize| {
        for dy in -4..=4_isize {
            for dx in -4..=4_isize {
                let dist = dx.abs().max(dy.abs());
                let x = cx + dx;
                let y = cy + dy;
                if x >= 0 && (x as usize) < size && y >= 0 && (y as usize) < size {
                    set_fn(modules, is_fn, x as usize, y as usize, u8::from(dist != 2 && dist != 4));
                }
            }
        }
    };
    let s_i = size as isize;
    finder(&mut base, &mut is_fn, 3, 3);
    finder(&mut base, &mut is_fn, s_i - 4, 3);
    finder(&mut base, &mut is_fn, 3, s_i - 4);

    let (align, na) = alignment_positions(ver);
    for i in 0..na {
        for j in 0..na {
            if (i == 0 && j == 0) || (i == 0 && j == na - 1) || (i == na - 1 && j == 0) {
                continue;
            }
            for dy in -2..=2_isize {
                for dx in -2..=2_isize {
                    let dark = u8::from(dx.abs().max(dy.abs()) != 1);
                    set_fn(
                        &mut base,
                        &mut is_fn,
                        (align[i] as isize + dx) as usize,
                        (align[j] as isize + dy) as usize,
                        dark,
                    );
                }
            }
        }
    }

    draw_format_into(&mut base, &mut is_fn, size, ecl, 0, true);

    if ver >= 7 {
        let mut rem = ver as u32;
        for _ in 0..12 {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1f25);
        }
        let vbits = ((ver as u32) << 12) | rem;
        for i in 0..18 {
            let dark = get_bit(vbits, i as u32);
            let a = size - 11 + (i % 3);
            let b = i / 3;
            set_fn(&mut base, &mut is_fn, a, b, dark);
            set_fn(&mut base, &mut is_fn, b, a, dark);
        }
    }

    let mut bit_index = 0usize;
    let total_bits = cw_len * 8;
    let mut right: isize = (size - 1) as isize;
    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        for vert in 0..size {
            for j in 0..2_isize {
                let x = (right - j) as usize;
                let upward = ((right + 1) & 2) == 0;
                let y = if upward { size - 1 - vert } else { vert };
                let idx = y * size + x;
                if is_fn[idx] == 0 && bit_index < total_bits {
                    base[idx] = (codewords[bit_index >> 3] >> (7 - (bit_index & 7))) & 1;
                    bit_index += 1;
                }
            }
        }
        right -= 2;
    }

    let mut cand = [0u8; MAX_SIZE * MAX_SIZE];
    let mut best_penalty = u32::MAX;

    macro_rules! eval_mask {
        ($m:literal) => {{
            apply_mask_into::<$m>(&base, &is_fn, &mut cand, size);
            draw_format_into(&mut cand, &mut is_fn, size, ecl, $m, false);
            let p = penalty_single_pass(&cand[..area], size);
            if p < best_penalty {
                best_penalty = p;
                out_modules[..area].copy_from_slice(&cand[..area]);
            }
        }};
    }
    eval_mask!(0);
    eval_mask!(1);
    eval_mask!(2);
    eval_mask!(3);
    eval_mask!(4);
    eval_mask!(5);
    eval_mask!(6);
    apply_mask_into::<7>(&base, &is_fn, &mut cand, size);
    draw_format_into(&mut cand, &mut is_fn, size, ecl, 7, false);
    if penalty_single_pass(&cand[..area], size) < best_penalty {
        out_modules[..area].copy_from_slice(&cand[..area]);
    }

    Some((ver, size))
}

pub fn encode_qr_bytes(bytes: &[u8], ecl: usize) -> Vec<u8> {
    let mut modules = [0u8; MAX_SIZE * MAX_SIZE];
    let Some((ver, size)) = encode_qr_into(bytes, ecl, &mut modules) else {
        return Vec::new();
    };
    let area = size * size;
    let mut out = Vec::with_capacity(2 + area);
    out.push(ver as u8);
    out.push(size as u8);
    out.extend_from_slice(&modules[..area]);
    out
}

/// Encodes directly to an SVG path string for QRCard (`M<x> <y>h1v1h-1z`), avoiding JS 2D boolean matrix overhead.
/// Returns empty string on overflow.
pub fn encode_qr_svg_path(bytes: &[u8], ecl: usize, quiet: usize) -> String {
    let mut modules = [0u8; MAX_SIZE * MAX_SIZE];
    let Some((_ver, size)) = encode_qr_into(bytes, ecl, &mut modules) else {
        return String::new();
    };
    let mut path = String::with_capacity(size * size * 10);
    for y in 0..size {
        let row = &modules[y * size..(y + 1) * size];
        let py = y + quiet;
        for (x, &dark) in row.iter().enumerate() {
            if dark != 0 {
                let _ = write!(path, "M{} {}h1v1h-1z", x + quiet, py);
            }
        }
    }
    path
}
