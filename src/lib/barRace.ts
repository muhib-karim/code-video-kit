import { getWasm } from './wasmBridge';

/** One competitor in a bar chart race: a value per keyframe. */
export interface RaceSeries {
  label: string;
  color?: string;
  values: number[];
}

export interface RaceRow {
  label: string;
  /** Index of the series in the input array (stable identity for colour). */
  seriesIndex: number;
  value: number;
  /** Integer rank at the nearest keyframe ordering (0 = top). */
  rank: number;
  /** Smoothly interpolated rank used for vertical position. */
  position: number;
}

function valueAt(values: readonly number[], t: number): number {
  if (values.length === 0) return 0;
  const ts = Number.isFinite(t) ? t : 0;
  if (ts <= 0) return values[0];
  const last = values.length - 1;
  if (ts >= last) return values[last];
  const i = Math.floor(ts);
  const f = ts - i;
  return values[i] + (values[i + 1] - values[i]) * f;
}

function maxKeyframeIndex(series: readonly RaceSeries[]): number {
  let maxKey = 0;
  for (let i = 0; i < series.length; i++) {
    const k = series[i].values.length - 1;
    if (k > maxKey) maxKey = k;
  }
  return maxKey;
}

/**
 * Value of every series at fractional keyframe time `t`
 * (0 = first keyframe, 1 = second, ...). Linear between keyframes and
 * clamped at both ends.
 */
export function valuesAt(series: readonly RaceSeries[], t: number): number[] {
  return series.map((s) => valueAt(s.values, t));
}

/**
 * Ranks of every series (0 = largest) for the given values. Ties keep input
 * order so ranking is stable; NaN values always sort last deterministically.
 */
export function ranksFor(values: readonly number[]): number[] {
  const n = values.length;
  if (n === 0) return [];
  const wasm = getWasm();
  if (wasm) {
    const buf = values instanceof Float64Array ? values : Float64Array.from(values);
    const raw = wasm.ranks_for_wasm(buf);
    const out = new Array<number>(n);
    for (let i = 0; i < n; i++) out[i] = raw[i];
    return out;
  }
  const order = values
    .map((v, i) => ({ v, i }))
    .sort((a, b) => {
      const aNan = Number.isNaN(a.v);
      const bNan = Number.isNaN(b.v);
      if (aNan && bNan) return a.i - b.i;
      if (aNan) return 1;
      if (bNan) return -1;
      return b.v === a.v ? a.i - b.i : b.v - a.v;
    });
  const ranks = new Array<number>(n);
  order.forEach((o, rank) => {
    ranks[o.i] = rank;
  });
  return ranks;
}

/** Ranks at fractional time `t`, computed from interpolated values. */
export function rankAt(series: readonly RaceSeries[], t: number): number[] {
  return ranksFor(valuesAt(series, t));
}

/**
 * Full race state at fractional time `t`. Positions are interpolated between
 * the ranks at the surrounding integer keyframes using `swapEase` (0..1
 * progress within the keyframe interval), so bars glide instead of jumping.
 */
export function racePositions(
  series: readonly RaceSeries[],
  t: number,
  swapEase: (p: number) => number = (p) => p,
): RaceRow[] {
  const n = series.length;
  if (n === 0) return [];
  const maxKey = maxKeyframeIndex(series);
  const tSafe = Number.isFinite(t) ? t : 0;
  const tc = Math.min(Math.max(tSafe, 0), maxKey);
  const i0 = Math.floor(tc);
  const p = swapEase(tc - i0);

  const wasm = getWasm();
  if (wasm) {
    let totalVals = 0;
    const offsets = new Uint32Array(n);
    const lengths = new Uint32Array(n);
    for (let i = 0; i < n; i++) {
      offsets[i] = totalVals;
      const len = series[i].values.length;
      lengths[i] = len;
      totalVals += len;
    }
    const flat = new Float64Array(totalVals);
    for (let i = 0; i < n; i++) {
      flat.set(series[i].values, offsets[i]);
    }
    const raw = wasm.race_positions_flat_wasm(flat, offsets, lengths, tSafe, p);
    const rows = new Array<RaceRow>(n);
    for (let i = 0; i < n; i++) {
      const base = i * 3;
      rows[i] = {
        label: series[i].label,
        seriesIndex: i,
        value: raw[base],
        rank: raw[base + 1],
        position: raw[base + 2],
      };
    }
    return rows;
  }

  const values = valuesAt(series, tSafe);
  const i1 = Math.min(i0 + 1, maxKey);
  const r0 = rankAt(series, i0);
  const r1 = rankAt(series, i1);
  const current = ranksFor(values);
  return series.map((s, i) => ({
    label: s.label,
    seriesIndex: i,
    value: values[i],
    rank: current[i],
    position: r0[i] + (r1[i] - r0[i]) * p,
  }));
}

/** Converts a frame into fractional keyframe time. */
export function frameToKeyTime(frame: number, framesPerKeyframe: number): number {
  return Number.isFinite(frame) && Number.isFinite(framesPerKeyframe) && framesPerKeyframe > 0
    ? frame / framesPerKeyframe
    : 0;
}

/**
 * Computes bar-chart-race states across multiple fractional keyframe times in a
 * single pass (reusing keyframe ranks across frames). Accelerates multi-frame
 * precomputation in Rust/WASM with a 100%-parity pure-TS fallback.
 */
export function racePositionsBatch(
  series: readonly RaceSeries[],
  times: readonly number[],
  swapEase: (p: number) => number = (p) => p,
): RaceRow[][] {
  const n = series.length;
  const m = times.length;
  if (m === 0) return [];
  if (n === 0) return times.map(() => []);

  const maxKey = maxKeyframeIndex(series);
  const wasm = getWasm();
  if (wasm) {
    let totalVals = 0;
    const offsets = new Uint32Array(n);
    const lengths = new Uint32Array(n);
    for (let i = 0; i < n; i++) {
      offsets[i] = totalVals;
      const len = series[i].values.length;
      lengths[i] = len;
      totalVals += len;
    }
    const flat = new Float64Array(totalVals);
    for (let i = 0; i < n; i++) {
      flat.set(series[i].values, offsets[i]);
    }
    const tArr = new Float64Array(m);
    const pArr = new Float64Array(m);
    for (let f = 0; f < m; f++) {
      const tSafe = Number.isFinite(times[f]) ? times[f] : 0;
      const tc = Math.min(Math.max(tSafe, 0), maxKey);
      tArr[f] = tSafe;
      pArr[f] = swapEase(tc - Math.floor(tc));
    }
    const raw = wasm.race_positions_batch_wasm(flat, offsets, lengths, tArr, pArr);
    const frames = new Array<RaceRow[]>(m);
    let cursor = 0;
    for (let f = 0; f < m; f++) {
      const rows = new Array<RaceRow>(n);
      for (let i = 0; i < n; i++) {
        rows[i] = {
          label: series[i].label,
          seriesIndex: i,
          value: raw[cursor],
          rank: raw[cursor + 1],
          position: raw[cursor + 2],
        };
        cursor += 3;
      }
      frames[f] = rows;
    }
    return frames;
  }

  return times.map((t) => racePositions(series, t, swapEase));
}
