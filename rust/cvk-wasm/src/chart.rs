use std::fmt::Write;

pub fn scale_points_flat(values: &[f64], width: f64, height: f64, min: f64, max: f64) -> Vec<f64> {
    let n = values.len();
    let mut out = Vec::with_capacity(n * 2);
    if n == 0 {
        return out;
    }
    let raw_span = max - min;
    let span = if raw_span == 0.0 || raw_span.is_nan() {
        1.0
    } else {
        raw_span
    };
    let inv_span = height / span;
    let x_step = if n <= 1 { 0.0 } else { width / ((n - 1) as f64) };
    for (i, &v) in values.iter().enumerate() {
        let x = if n <= 1 { 0.0 } else { (i as f64) * x_step };
        let y = height - (v - min) * inv_span;
        out.push(x);
        out.push(y);
    }
    out
}

pub fn path_length_flat(xy: &[f64]) -> f64 {
    let n = xy.len() / 2;
    if n < 2 {
        return 0.0;
    }
    let mut len = 0.0f64;
    let mut prev_x = xy[0];
    let mut prev_y = xy[1];
    for i in 1..n {
        let x = xy[i * 2];
        let y = xy[i * 2 + 1];
        len += (x - prev_x).hypot(y - prev_y);
        prev_x = x;
        prev_y = y;
    }
    len
}

/// Formats `Math.round(n * 100) / 100` identically to JS String(number).
#[inline]
fn push_rounded_2(buf: &mut String, n: f64) {
    if !n.is_finite() {
        if n.is_nan() {
            buf.push_str("NaN");
        } else if n.is_sign_negative() {
            buf.push_str("-Infinity");
        } else {
            buf.push_str("Infinity");
        }
        return;
    }
    let scaled = n * 100.0;
    if scaled.abs() > 4.5e15 {
        let r = (scaled + 0.5).floor() / 100.0;
        let _ = write!(buf, "{r}");
        return;
    }
    // JS Math.round(x) === Math.floor(x + 0.5)
    let cents = (scaled + 0.5).floor() as i64;
    if cents == 0 {
        buf.push('0');
        return;
    }
    if cents < 0 {
        buf.push('-');
    }
    let abs = cents.unsigned_abs();
    let int_part = abs / 100;
    let frac = abs % 100;
    let _ = write!(buf, "{int_part}");
    if frac != 0 {
        buf.push('.');
        if frac.is_multiple_of(10) {
            buf.push((b'0' + (frac / 10) as u8) as char);
        } else {
            buf.push((b'0' + (frac / 10) as u8) as char);
            buf.push((b'0' + (frac % 10) as u8) as char);
        }
    }
}

pub fn build_line_path_flat(xy: &[f64]) -> String {
    let n = xy.len() / 2;
    if n == 0 {
        return String::new();
    }
    let mut buf = String::with_capacity(n * 14);
    for i in 0..n {
        if i > 0 {
            buf.push(' ');
            buf.push('L');
        } else {
            buf.push('M');
        }
        push_rounded_2(&mut buf, xy[i * 2]);
        buf.push(' ');
        push_rounded_2(&mut buf, xy[i * 2 + 1]);
    }
    buf
}
