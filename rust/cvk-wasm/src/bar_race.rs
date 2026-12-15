use std::cmp::Ordering;

#[inline]
fn value_at_slice(values: &[f64], t: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let t = if t.is_finite() { t } else { 0.0 };
    if t <= 0.0 {
        return values[0];
    }
    let last = values.len() - 1;
    if t >= last as f64 {
        return values[last];
    }
    let i = t.floor() as usize;
    let f = t - (i as f64);
    values[i] + (values[i + 1] - values[i]) * f
}

pub fn ranks_for(values: &[f64]) -> Vec<u32> {
    let n = values.len();
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| {
        let va = values[a];
        let vb = values[b];
        match (va.is_nan(), vb.is_nan()) {
            (true, true) => a.cmp(&b),
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => {
                if vb > va {
                    Ordering::Greater
                } else if vb < va {
                    Ordering::Less
                } else {
                    a.cmp(&b)
                }
            }
        }
    });
    let mut ranks = vec![0u32; n];
    for (rank, &orig_idx) in idx.iter().enumerate() {
        ranks[orig_idx] = rank as u32;
    }
    ranks
}

pub fn race_positions_flat(
    flat_values: &[f64],
    offsets: &[u32],
    lengths: &[u32],
    t: f64,
    swap_p: f64,
) -> Vec<f64> {
    race_positions_batch(flat_values, offsets, lengths, &[t], &[swap_p])
}

/// Batch bar-chart-race frame evaluator: computes all `times.len()` frames in ONE WASM call,
/// caching integer keyframe ranks across frames that share keyframes!
pub fn race_positions_batch(
    flat_values: &[f64],
    offsets: &[u32],
    lengths: &[u32],
    times: &[f64],
    swap_ps: &[f64],
) -> Vec<f64> {
    let n = offsets.len().min(lengths.len());
    let num_frames = times.len().min(swap_ps.len());
    if n == 0 || num_frames == 0 {
        return Vec::new();
    }
    let mut max_key: usize = 0;
    for &len in lengths.iter().take(n) {
        let k = (len as usize).saturating_sub(1);
        if k > max_key {
            max_key = k;
        }
    }

    // Precompute ranks at every integer keyframe 0..=max_key once!
    let mut kf_ranks: Vec<Vec<u32>> = Vec::with_capacity(max_key + 1);
    let mut vals_buf = vec![0.0f64; n];
    for kf in 0..=max_key {
        let kf_f = kf as f64;
        for s in 0..n {
            let start = offsets[s] as usize;
            let len = lengths[s] as usize;
            let end = start.saturating_add(len).min(flat_values.len());
            let slice = if start <= end { &flat_values[start..end] } else { &[] };
            vals_buf[s] = value_at_slice(slice, kf_f);
        }
        kf_ranks.push(ranks_for(&vals_buf));
    }

    let mut out = Vec::with_capacity(num_frames * n * 3);
    for f_idx in 0..num_frames {
        let t_safe = if times[f_idx].is_finite() { times[f_idx] } else { 0.0 };
        let tc = t_safe.clamp(0.0, max_key as f64);
        let i0 = tc.floor() as usize;
        let i1 = (i0 + 1).min(max_key);
        let swap_p = swap_ps[f_idx];

        for s in 0..n {
            let start = offsets[s] as usize;
            let len = lengths[s] as usize;
            let end = start.saturating_add(len).min(flat_values.len());
            let slice = if start <= end { &flat_values[start..end] } else { &[] };
            vals_buf[s] = value_at_slice(slice, t_safe);
        }
        let r0 = &kf_ranks[i0];
        let r1 = &kf_ranks[i1];
        let current = ranks_for(&vals_buf);

        for s in 0..n {
            let pos = (r0[s] as f64) + ((r1[s] as f64) - (r0[s] as f64)) * swap_p;
            out.push(vals_buf[s]);
            out.push(current[s] as f64);
            out.push(pos);
        }
    }
    out
}
