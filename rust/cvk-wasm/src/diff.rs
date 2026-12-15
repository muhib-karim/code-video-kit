/// Myers O(ND) shortest edit script over line hashes/texts.
/// Returns packed u32 triples: `[kind (0=context, 1=add, 2=remove), old_idx_or_max, new_idx_or_max]`
/// where indices are 0-based into `old_lines` and `new_lines`.
pub const NO_IDX: u32 = u32::MAX;

#[inline]
fn split_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<&str> = text.split('\n').collect();
    for line in &mut lines {
        if let Some(stripped) = line.strip_suffix('\r') {
            *line = stripped;
        }
    }
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

#[inline]
fn hash_line(s: &str) -> u64 {
    // FNV-1a 64-bit
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in s.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn myers_diff_lines(before: &str, after: &str) -> Vec<u32> {
    let a = split_lines(before);
    let b = split_lines(after);
    let n = a.len();
    let m = b.len();

    if n == 0 && m == 0 {
        return Vec::new();
    }
    if n == 0 {
        let mut out = Vec::with_capacity(m * 3);
        for j in 0..m {
            out.extend_from_slice(&[1, NO_IDX, j as u32]);
        }
        return out;
    }
    if m == 0 {
        let mut out = Vec::with_capacity(n * 3);
        for i in 0..n {
            out.extend_from_slice(&[2, i as u32, NO_IDX]);
        }
        return out;
    }

    // Trim common prefix and suffix for O(1) handling of unchanged regions.
    let mut prefix = 0usize;
    let min_len = n.min(m);
    while prefix < min_len && a[prefix] == b[prefix] {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while suffix < (min_len - prefix) && a[n - 1 - suffix] == b[m - 1 - suffix] {
        suffix += 1;
    }

    let a_mid = &a[prefix..n - suffix];
    let b_mid = &b[prefix..m - suffix];
    let nn = a_mid.len();
    let mm = b_mid.len();

    let mut out = Vec::with_capacity((n + m) * 3);
    for idx in 0..prefix {
        out.extend_from_slice(&[0, idx as u32, idx as u32]);
    }

    if nn == 0 {
        for j in 0..mm {
            out.extend_from_slice(&[1, NO_IDX, (prefix + j) as u32]);
        }
    } else if mm == 0 {
        for i in 0..nn {
            out.extend_from_slice(&[2, (prefix + i) as u32, NO_IDX]);
        }
    } else {
        let ah: Vec<u64> = a_mid.iter().map(|s| hash_line(s)).collect();
        let bh: Vec<u64> = b_mid.iter().map(|s| hash_line(s)).collect();

        let max_d = nn + mm;
        let offset = max_d as isize;
        let width = 2 * max_d + 1;
        let mut v = vec![0isize; width];
        let mut trace: Vec<Vec<isize>> = Vec::new();
        let mut found_d = max_d;

        'outer: for d in 0..=max_d {
            let d_i = d as isize;
            // Save only the active window [-d..=d]
            let lo = (offset - d_i) as usize;
            let hi = (offset + d_i) as usize;
            trace.push(v[lo..=hi].to_vec());

            let mut k = -d_i;
            while k <= d_i {
                let k_idx = (k + offset) as usize;
                let mut x = if k == -d_i || (k != d_i && v[k_idx - 1] < v[k_idx + 1]) {
                    v[k_idx + 1]
                } else {
                    v[k_idx - 1] + 1
                };
                let mut y = x - k;
                while (x as usize) < nn
                    && (y as usize) < mm
                    && ah[x as usize] == bh[y as usize]
                    && a_mid[x as usize] == b_mid[y as usize]
                {
                    x += 1;
                    y += 1;
                }
                v[k_idx] = x;
                if (x as usize) >= nn && (y as usize) >= mm {
                    found_d = d;
                    break 'outer;
                }
                k += 2;
            }
        }

        // Backtrack shortest edit script
        let mut mid_ops: Vec<(u32, u32, u32)> = Vec::with_capacity(nn + mm);
        let mut x = nn as isize;
        let mut y = mm as isize;
        for d in (1..=found_d).rev() {
            let d_i = d as isize;
            let snap = &trace[d];
            let k = x - y;
            let get_v = |kk: isize| -> isize { snap[(kk + d_i) as usize] };
            let prev_k = if k == -d_i || (k != d_i && get_v(k - 1) < get_v(k + 1)) {
                k + 1
            } else {
                k - 1
            };
            let prev_x = get_v(prev_k);
            let prev_y = prev_x - prev_k;

            while x > prev_x && y > prev_y {
                x -= 1;
                y -= 1;
                mid_ops.push((0, (prefix + x as usize) as u32, (prefix + y as usize) as u32));
            }
            if x == prev_x {
                y -= 1;
                mid_ops.push((1, NO_IDX, (prefix + y as usize) as u32));
            } else {
                x -= 1;
                mid_ops.push((2, (prefix + x as usize) as u32, NO_IDX));
            }
        }
        while x > 0 && y > 0 {
            x -= 1;
            y -= 1;
            mid_ops.push((0, (prefix + x as usize) as u32, (prefix + y as usize) as u32));
        }
        mid_ops.reverse();
        for (kind, oi, ni) in mid_ops {
            out.extend_from_slice(&[kind, oi, ni]);
        }
    }

    for s in 0..suffix {
        let oi = (n - suffix + s) as u32;
        let ni = (m - suffix + s) as u32;
        out.extend_from_slice(&[0, oi, ni]);
    }
    out
}
