use wasm_bindgen::prelude::*;

pub mod bar_race;
pub mod chart;
pub mod diff;
pub mod qr;
pub mod ranges;
pub mod tokenizer;

#[wasm_bindgen]
pub fn cvk_wasm_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[wasm_bindgen]
pub fn encode_qr_wasm(text: &str, ecl: u8) -> Vec<u8> {
    qr::encode_qr_bytes(text.as_bytes(), ecl as usize)
}

#[wasm_bindgen]
pub fn encode_qr_svg_path_wasm(text: &str, ecl: u8, quiet: u32) -> String {
    qr::encode_qr_svg_path(text.as_bytes(), ecl as usize, quiet as usize)
}

#[wasm_bindgen]
pub fn tokenize_wasm(code: &str, lang: u8) -> Vec<u32> {
    tokenizer::tokenize_packed(code, lang)
}

#[wasm_bindgen]
pub fn parse_line_ranges_wasm(spec: &str) -> Vec<u32> {
    ranges::parse_line_ranges(spec)
}

#[wasm_bindgen]
pub fn diff_lines_wasm(before: &str, after: &str) -> Vec<u32> {
    diff::myers_diff_lines(before, after)
}

#[wasm_bindgen]
pub fn scale_points_wasm(values: &[f64], width: f64, height: f64, min: f64, max: f64) -> Vec<f64> {
    chart::scale_points_flat(values, width, height, min, max)
}

#[wasm_bindgen]
pub fn path_length_wasm(xy: &[f64]) -> f64 {
    chart::path_length_flat(xy)
}

#[wasm_bindgen]
pub fn build_line_path_wasm(xy: &[f64]) -> String {
    chart::build_line_path_flat(xy)
}

#[wasm_bindgen]
pub fn ranks_for_wasm(values: &[f64]) -> Vec<u32> {
    bar_race::ranks_for(values)
}

#[wasm_bindgen]
pub fn race_positions_flat_wasm(
    flat_values: &[f64],
    offsets: &[u32],
    lengths: &[u32],
    t: f64,
    swap_p: f64,
) -> Vec<f64> {
    bar_race::race_positions_flat(flat_values, offsets, lengths, t, swap_p)
}

#[wasm_bindgen]
pub fn race_positions_batch_wasm(
    flat_values: &[f64],
    offsets: &[u32],
    lengths: &[u32],
    times: &[f64],
    swap_ps: &[f64],
) -> Vec<f64> {
    bar_race::race_positions_batch(flat_values, offsets, lengths, times, swap_ps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_v1_and_overflow() {
        let out = qr::encode_qr_bytes(b"HELLO", 1);
        assert_eq!(out[0], 1);
        assert_eq!(out[1], 21);
        assert_eq!(out.len(), 2 + 21 * 21);
        assert!(qr::encode_qr_bytes(&vec![b'x'; 500], 3).is_empty());
        let svg = qr::encode_qr_svg_path(b"HELLO", 1, 4);
        assert!(svg.starts_with('M'));
        assert!(svg.ends_with('z'));
    }

    #[test]
    fn qr_all_versions_and_ecls() {
        for ecl in 0..4 {
            let out = qr::encode_qr_bytes(b"https://github.com/muhib-karim/code-video-kit", ecl);
            assert!(out.len() > 2);
            let ver = out[0] as usize;
            let size = out[1] as usize;
            assert_eq!(size, ver * 4 + 17);
            assert_eq!(out.len(), 2 + size * size);
            assert_eq!(out[2 + (size - 8) * size + 8], 1);
        }
    }

    #[test]
    fn ranges_bitset_parity() {
        assert_eq!(ranges::parse_line_ranges("5-3,4,1"), vec![1, 3, 4, 5]);
        assert_eq!(ranges::parse_line_ranges("a, 0, 2-x, 2"), vec![2]);
        assert_eq!(ranges::parse_line_ranges("9007199254740992,1-9007199254740992,2"), vec![2]);
        let capped = ranges::parse_line_ranges("1-20000000");
        assert_eq!(capped.len(), 100_000);
        assert_eq!(capped[0], 1);
        assert_eq!(*capped.last().unwrap(), 100_000);
    }

    #[test]
    fn myers_line_diff_basic() {
        let ops = diff::myers_diff_lines("a\nb\nc\nd\n", "a\nx\nc\ny\nd\n");
        // Expect: ctx(a), rem(b), add(x), ctx(c), add(y), ctx(d)
        assert_eq!(ops.len(), 18);
        assert_eq!(ops[0], 0); // a
        assert_eq!(ops[3], 2); // -b
        assert_eq!(ops[6], 1); // +x
        assert_eq!(ops[9], 0); // c
        assert_eq!(ops[12], 1); // +y
        assert_eq!(ops[15], 0); // d
    }

    #[test]
    fn chart_scale_path_length() {
        let xy = chart::scale_points_flat(&[0.0, 50.0, 100.0], 200.0, 100.0, 0.0, 100.0);
        assert_eq!(xy, vec![0.0, 100.0, 100.0, 50.0, 200.0, 0.0]);
        assert_eq!(chart::build_line_path_flat(&xy), "M0 100 L100 50 L200 0");
        assert!((chart::path_length_flat(&[0.0, 0.0, 3.0, 4.0, 3.0, 10.0]) - 11.0).abs() < 1e-12);
    }

    #[test]
    fn bar_race_batch_and_nan() {
        assert_eq!(bar_race::ranks_for(&[10.0, 30.0, 20.0]), vec![2, 0, 1]);
        assert_eq!(bar_race::ranks_for(&[f64::NAN, 10.0, 20.0]), vec![2, 1, 0]);
        let batch = bar_race::race_positions_batch(
            &[10.0, 20.0, 30.0, 30.0, 25.0, 10.0],
            &[0, 3],
            &[3, 3],
            &[0.0, 1.5, 2.0],
            &[0.0, 0.5, 0.0],
        );
        assert_eq!(batch.len(), 3 * 2 * 3);
        assert!((batch[6] - 25.0).abs() < 1e-12);
    }

    #[test]
    fn tokenizer_ts_py_bash() {
        let ts = tokenizer::tokenize_packed("const naïve = café(0xffn); // 🚀", 0);
        assert!(!ts.is_empty());
        assert_eq!(ts[0], tokenizer::TOK_KEYWORD);
        let py = tokenizer::tokenize_packed("@cache\ndef f():\n    return 3j", 2);
        assert_eq!(py[0], tokenizer::TOK_FUNCTION);
        let bash = tokenizer::tokenize_packed("curl -sS \\\n  https://example.com", 3);
        assert_eq!(bash[0], tokenizer::TOK_FUNCTION);
    }
}
