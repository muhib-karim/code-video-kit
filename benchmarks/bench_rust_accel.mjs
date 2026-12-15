#!/usr/bin/env node
/**
 * Reproducible benchmark comparing fat-LTO Rust/WASM (`rust/cvk-wasm`) against
 * the 100%-parity pure-TypeScript fallback across all accelerated kernels.
 *
 * Usage:
 *   npm run build
 *   (cd rust/cvk-wasm && wasm-pack build --target nodejs --release --out-dir pkg)
 *   node benchmarks/bench_rust_accel.mjs
 */
import assert from 'node:assert/strict';
import os from 'node:os';
import { performance } from 'node:perf_hooks';
import {
  buildLinePath,
  diffLines,
  encodeQR,
  encodeQRSvgPath,
  getAccelBackend,
  parseLineRanges,
  racePositionsBatch,
  refreshAccelBackend,
  scalePoints,
  tokenize,
} from '../dist/index.js';

function bench(name, iters, fn) {
  for (let i = 0; i < Math.min(10, Math.max(2, Math.floor(iters / 10))); i++) fn();
  const t0 = performance.now();
  let sink = 0;
  for (let i = 0; i < iters; i++) {
    const r = fn();
    sink ^= typeof r === 'number' ? r | 0 : Array.isArray(r) ? r.length : typeof r === 'string' ? r.length : r.size ?? 1;
  }
  const elapsedMs = performance.now() - t0;
  return { name, iters, elapsedMs, sink };
}

const qrPayloads = [
  ['https://github.com/muhib-karim/code-video-kit', 'M'],
  ['https://muhib-karim.github.io/code-video-kit/?group=code&q=diff', 'Q'],
  ['A'.repeat(95) + '-release-v0.2.0', 'H'],
  ['x'.repeat(180), 'M'],
];

const tsSource = Array.from({ length: 120 }, (_, i) =>
  `export async function handler${i}(req: Request, count: number = 0x${(i + 16).toString(16)}): Promise<Record<string, unknown>> {\n` +
  `  const label = \`item-\${count}-café\`; // line ${i}\n` +
  `  if (count > 42 && req.method === 'POST') return { ok: true, label, score: count * 1.5e2 };\n` +
  `  return { ok: false, label };\n` +
  `}\n`,
).join('\n');

const rangeSpec = '1-25000, 10000-40000, 50000-75000, 99999-5000, 3, 7, 99998-100005';

const diffBefore = Array.from({ length: 600 }, (_, i) => `const line_${i} = computeValue(${i}, ${i % 13});`).join('\n') + '\n';
const diffAfter = Array.from({ length: 600 }, (_, i) =>
  i % 9 === 0
    ? `const line_${i} = computeFastRust(${i}, ${i % 13});\nconst audit_${i} = true;`
    : i % 11 === 0
      ? null
      : `const line_${i} = computeValue(${i}, ${i % 13});`,
).filter(Boolean).join('\n') + '\n';

const chartValues = Array.from({ length: 5000 }, (_, i) => 50 + Math.sin(i * 0.05) * 40 + (i % 7) * 0.37);
const chartPts = scalePoints(chartValues, 1280, 720, 0, 100);

const raceSeries = Array.from({ length: 120 }, (_, i) => ({
  label: `Series_${i}`,
  values: Array.from({ length: 12 }, (_, k) => Math.abs(Math.sin(i * 1.3 + k * 0.7)) * 1000 + i),
}));
const raceTimes = Array.from({ length: 180 }, (_, f) => (f / 179) * 11);

const cases = [
  {
    name: 'encodeQR (v3-v10, 4 payloads)',
    iters: 300,
    run: () => qrPayloads.map(([txt, ecl]) => encodeQR(txt, ecl)),
    verify: (a, b) => assert.deepEqual(a, b),
  },
  {
    name: 'encodeQRSvgPath (v3-v10, 4 payloads)',
    iters: 300,
    run: () => qrPayloads.map(([txt, ecl]) => encodeQRSvgPath(txt, ecl, 4)),
    verify: (a, b) => assert.deepEqual(a, b),
  },
  {
    name: 'tokenize (TS, 600 lines)',
    iters: 150,
    run: () => tokenize(tsSource, 'ts'),
    verify: (a, b) => assert.deepEqual(a, b),
  },
  {
    name: 'parseLineRanges (100k bitset)',
    iters: 80,
    run: () => parseLineRanges(rangeSpec),
    verify: (a, b) => assert.deepEqual(a, b),
  },
  {
    name: 'diffLines Myers O(ND) (600 lines)',
    iters: 80,
    run: () => diffLines(diffBefore, diffAfter),
    verify: (a, b) => assert.deepEqual(a, b),
  },
  {
    name: 'buildLinePath (5,000 pts)',
    iters: 200,
    run: () => buildLinePath(chartPts),
    verify: (a, b) => assert.equal(a, b),
  },
  {
    name: 'racePositionsBatch (120 series x 180 frames)',
    iters: 15,
    run: () => racePositionsBatch(raceSeries, raceTimes, (p) => p * p * (3 - 2 * p)),
    verify: (a, b) => assert.deepEqual(a, b),
  },
];

assert.equal(refreshAccelBackend(false), 'rust-wasm', 'Expected compiled rust/cvk-wasm pkg to be active');
assert.equal(refreshAccelBackend(true), 'typescript', 'Expected pure-TS fallback to activate');

console.log('code-video-kit Rust/WASM Benchmark');
console.log(`Node ${process.version} | ${os.cpus()[0]?.model ?? 'CPU'} (${os.cpus().length} vCPUs)`);
console.log('');
console.log('| Kernel | Pure TS (ms) | Rust/WASM (ms) | Speedup | Parity |');
console.log('|---|---:|---:|---:|:---:|');

for (const c of cases) {
  refreshAccelBackend(true);
  assert.equal(getAccelBackend(), 'typescript');
  const tsSample = c.run();
  const tsRes = bench(c.name, c.iters, c.run);

  refreshAccelBackend(false);
  assert.equal(getAccelBackend(), 'rust-wasm');
  const wasmSample = c.run();
  c.verify(wasmSample, tsSample);
  const wasmRes = bench(c.name, c.iters, c.run);

  const ratio = tsRes.elapsedMs / wasmRes.elapsedMs;
  console.log(
    `| ${c.name} | ${tsRes.elapsedMs.toFixed(2)} | ${wasmRes.elapsedMs.toFixed(2)} | **${ratio.toFixed(2)}x** | PASS |`,
  );
}
