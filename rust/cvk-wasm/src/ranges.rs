const MAX_LINE: u64 = 100_000;
const MAX_SAFE_INT: u64 = 9_007_199_254_740_991;
const BITSET_WORDS: usize = (MAX_LINE as usize / 64) + 1; // 1563 words

fn trim_js(s: &str) -> &str {
    s.trim_matches(|c: char| {
        matches!(
            c,
            ' ' | '\t' | '\n' | '\r' | '\u{000b}' | '\u{000c}' | '\u{00a0}'
                | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}'
                | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
        )
    })
}

fn parse_safe_u64(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let trimmed = s.trim_start_matches('0');
    if trimmed.is_empty() {
        return Some(0);
    }
    if trimmed.len() > 16 {
        return None;
    }
    let val: u64 = trimmed.parse().ok()?;
    if val <= MAX_SAFE_INT {
        Some(val)
    } else {
        None
    }
}

pub fn parse_line_ranges(spec: &str) -> Vec<u32> {
    let mut bits = [0u64; BITSET_WORDS];
    let mut min_word = BITSET_WORDS;
    let mut max_word = 0usize;
    let mut count = 0usize;

    for raw in spec.split(',') {
        let part = trim_js(raw);
        if part.is_empty() {
            continue;
        }
        let (a, b) = if let Some(dash) = part.find('-') {
            let left = trim_js(&part[..dash]);
            let right = trim_js(&part[dash + 1..]);
            let Some(a) = parse_safe_u64(left) else {
                continue;
            };
            let Some(b) = parse_safe_u64(right) else {
                continue;
            };
            (a, b)
        } else {
            let Some(a) = parse_safe_u64(part) else {
                continue;
            };
            (a, a)
        };

        let lo = a.min(b).max(1);
        let hi = a.max(b).min(MAX_LINE);
        if lo > hi {
            continue;
        }
        let lo_u = lo as usize;
        let hi_u = hi as usize;
        let w_start = lo_u >> 6;
        let w_end = hi_u >> 6;
        if w_start < min_word {
            min_word = w_start;
        }
        if w_end > max_word {
            max_word = w_end;
        }
        if w_start == w_end {
            let width = hi_u - lo_u + 1;
            let mask = if width == 64 {
                u64::MAX
            } else {
                ((1u64 << width) - 1) << (lo_u & 63)
            };
            let prev = bits[w_start];
            let next = prev | mask;
            count += (next ^ prev).count_ones() as usize;
            bits[w_start] = next;
        } else {
            let first_mask = u64::MAX << (lo_u & 63);
            let prev_first = bits[w_start];
            let next_first = prev_first | first_mask;
            count += (next_first ^ prev_first).count_ones() as usize;
            bits[w_start] = next_first;

            for slot in bits.iter_mut().take(w_end).skip(w_start + 1) {
                let prev = *slot;
                count += (!prev).count_ones() as usize;
                *slot = u64::MAX;
            }

            let last_bits = (hi_u & 63) + 1;
            let last_mask = if last_bits == 64 {
                u64::MAX
            } else {
                (1u64 << last_bits) - 1
            };
            let prev_last = bits[w_end];
            let next_last = prev_last | last_mask;
            count += (next_last ^ prev_last).count_ones() as usize;
            bits[w_end] = next_last;
        }
    }

    if count == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(count);
    for (w_idx, &word) in bits.iter().enumerate().take(max_word + 1).skip(min_word) {
        let mut w = word;
        let base = (w_idx << 6) as u32;
        while w != 0 {
            let tz = w.trailing_zeros();
            out.push(base + tz);
            w &= w - 1;
        }
    }
    out
}
