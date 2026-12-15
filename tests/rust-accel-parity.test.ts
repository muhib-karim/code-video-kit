import { afterAll, describe, expect, it } from 'vitest';
import { encodeQR, encodeQRSvgPath, type ErrorCorrectionLevel } from '../src/lib/qr';
import { tokenize, type Language } from '../src/lib/tokenizer';
import { parseLineRanges } from '../src/lib/ranges';
import { diffLines, parseUnifiedDiff } from '../src/lib/diff';
import { buildLinePath, niceMax, pathLength, scalePoints, speedup } from '../src/lib/chart';
import { frameToKeyTime, racePositions, racePositionsBatch, ranksFor, type RaceSeries } from '../src/lib/barRace';
import { readableOn, withAlpha } from '../src/theme';
import { getAccelBackend, isWasmActive, refreshAccelBackend } from '../src/lib/wasmBridge';

function runBoth<T>(fn: () => T): { wasm: T; ts: T; wasmWasActive: boolean } {
  refreshAccelBackend(false);
  const wasmWasActive = isWasmActive();
  const wasm = fn();
  refreshAccelBackend(true);
  expect(getAccelBackend()).toBe('typescript');
  const ts = fn();
  refreshAccelBackend();
  return { wasm, ts, wasmWasActive };
}

afterAll(() => {
  refreshAccelBackend();
});

describe('Rust/WASM acceleration & 100%-parity TypeScript fallback', () => {
  it('respects CVK_DISABLE_WASM=1 env toggle cleanly', () => {
    const prev = process.env.CVK_DISABLE_WASM;
    try {
      process.env.CVK_DISABLE_WASM = '1';
      expect(refreshAccelBackend()).toBe('typescript');
      expect(isWasmActive()).toBe(false);
    } finally {
      if (prev === undefined) delete process.env.CVK_DISABLE_WASM;
      else process.env.CVK_DISABLE_WASM = prev;
      refreshAccelBackend();
    }
  });

  it('encodeQR and encodeQRSvgPath have bit-for-bit parity across versions and ECLs', () => {
    const samples: Array<[string, ErrorCorrectionLevel]> = [
      ['HELLO', 'L'],
      ['https://github.com/muhib-karim/code-video-kit', 'M'],
      ['日本語 + emoji 🚀 café', 'Q'],
      ['x'.repeat(110), 'H'],
      ['a'.repeat(213), 'M'],
      ['lone surrogate \ud800 ok', 'L'],
    ];
    for (const [text, ecl] of samples) {
      const { wasm, ts } = runBoth(() => encodeQR(text, ecl));
      expect(wasm).toEqual(ts);
      const { wasm: svgW, ts: svgT } = runBoth(() => encodeQRSvgPath(text, ecl, 4));
      expect(svgW).toBe(svgT);
    }
    const { wasm: errWasm, ts: errTs } = runBoth(() => {
      try {
        encodeQR('z'.repeat(300), 'H');
        return '';
      } catch (e) {
        return e instanceof Error ? e.message : String(e);
      }
    });
    expect(errWasm).toBe(errTs);
    expect(errWasm).toContain('QR: text too long');
  });

  it('tokenize has 100% token-for-token parity across ts, js, py, bash and Unicode', () => {
    const cases: Array<[Language, string]> = [
      [
        'ts',
        [
          "import { a } from 'b';",
          'export async function café(naïve: number = 0xffn): Promise<Record<string, unknown>> {',
          '  /* multi\nline */ const tpl = `hi \\` ${naïve}`; // 👋',
          '  const arrow = (x: number) => x + 1.2a + 0o17 + 0b1010;',
          '  return { arrow, tpl };',
          '}',
        ].join('\n'),
      ],
      ['js', 'const fn = (a, b) => a === b ? 1.5e+2 : 0xDEAD_BEEF;\n// trailing\n'],
      [
        'py',
        [
          '@app.route("/v1")',
          'def länge(größe: int = 0o755):',
          '    \x22\x22\x22Doc\n    block\x22\x22\x22',
          '    raw = rf"hello {größe}" + \'world\'',
          '    return 3j if raw is not None else False # 🚀',
        ].join('\n'),
      ],
      [
        'bash',
        [
          '#!/usr/bin/env bash',
          'curl -sS --max-time=10 \\',
          '  "https://example.com/one \\',
          'two" | grep -i "$HOME" && ls -la ${PATH} 42 # comment',
          'if test -f a#b; then echo $(pwd); fi',
        ].join('\n'),
      ],
      ['ts', 'a \ud83d b'],
      ['ts', ''],
    ];
    for (const [lang, code] of cases) {
      const { wasm, ts } = runBoth(() => tokenize(code, lang));
      expect(wasm).toEqual(ts);
    }
  });

  it('parseLineRanges has 100% parity including reversed, invalid, unsafe and capped ranges', () => {
    const specs = [
      '',
      '1-3, 7, 10-11',
      '5-3,4,1,1,5-5',
      'a, 0, 2-x, 2, 9007199254740992, 1-9007199254740992',
      '99998-100003, 7, 1-200',
      '1-100000',
    ];
    for (const spec of specs) {
      const { wasm, ts } = runBoth(() => parseLineRanges(spec));
      expect(wasm).toEqual(ts);
    }
  });

  it('diffLines (Myers O(ND)) has 100% parity on edits, CRLF, Unicode and edge cases', () => {
    const pairs: Array<[string, string]> = [
      ['', ''],
      ['', 'a\nb\n'],
      ['a\nb\n', ''],
      ['same\nline\n', 'same\nline\n'],
      ['a\nb\nc\nd\n', 'a\nx\nc\ny\nd\n'],
      ['const café = 1;\r\nconst old = 2;\r\nreturn café;\r\n', 'const café = 1;\r\nconst next = 3;\r\nconst 🚀 = 4;\r\nreturn café;\r\n'],
    ];
    for (const [before, after] of pairs) {
      const { wasm, ts } = runBoth(() => diffLines(before, after));
      expect(wasm).toEqual(ts);
    }
    expect(parseUnifiedDiff('--- a/x.ts\n+++ b/x.ts\n@@ -1 +1 @@\n-old\n+new\n')).toHaveLength(2);
  });

  it('chart helpers have 100% parity on scaling, SVG paths and lengths', () => {
    const values = [0, 12.345, 50, 87.991, 100, 33.333, 0.004];
    const { wasm: ptsW, ts: ptsT } = runBoth(() => scalePoints(values, 800, 400, 0, 100));
    expect(ptsW).toHaveLength(ptsT.length);
    for (let i = 0; i < ptsW.length; i++) {
      expect(ptsW[i].x).toBeCloseTo(ptsT[i].x, 10);
      expect(ptsW[i].y).toBeCloseTo(ptsT[i].y, 10);
    }
    const { wasm: pathW, ts: pathT } = runBoth(() => buildLinePath(ptsW));
    expect(pathW).toBe(pathT);
    const { wasm: lenW, ts: lenT } = runBoth(() => pathLength(ptsW));
    expect(lenW).toBeCloseTo(lenT, 10);
  });

  it('barRace single and batch helpers have 100% parity including ties, ragged series and NaN', () => {
    const series: RaceSeries[] = [
      { label: 'Python', values: [44.1, 46.3, 48.0, 49.2, 51.0] },
      { label: 'TypeScript', values: [34.8, 38.9, 42.5, 46.1, 52.4] },
      { label: 'Rust', values: [7.1, 9.3, 13.0, 15.7, 19.2] },
      { label: 'Short', values: [20] },
      { label: 'Empty', values: [] },
    ];
    const times = [-1, 0, 0.5, 1.75, 4, 10, Number.NaN];
    for (const t of times) {
      const { wasm, ts } = runBoth(() => racePositions(series, t, (p) => p * p));
      expect(wasm).toEqual(ts);
    }
    const { wasm: batchW, ts: batchT } = runBoth(() => racePositionsBatch(series, times, (p) => p * p));
    expect(batchW).toEqual(batchT);

    const { wasm: rW, ts: rT } = runBoth(() => ranksFor([10, Number.NaN, 20, 20, Number.NaN, 5]));
    expect(rW).toEqual(rT);
    expect(rW).toEqual([2, 4, 0, 1, 5, 3]);
  });
});

describe('Ponytail audit regressions', () => {
  it('readableOn expands 3-digit #rgb hex shorthand just like withAlpha', () => {
    expect(readableOn('#fff')).toBe('#0B0D12');
    expect(readableOn('#FFF')).toBe('#0B0D12');
    expect(readableOn('#000')).toBe('#FFFFFF');
    expect(readableOn('#0f0')).toBe('#0B0D12');
  });

  it('withAlpha clamps non-finite or out-of-range alpha safely', () => {
    expect(withAlpha('#ffffff', Number.NaN)).toBe('rgba(255,255,255,0)');
    expect(withAlpha('#ffffff', 2)).toBe('rgba(255,255,255,1)');
    expect(withAlpha('#ffffff', -0.5)).toBe('rgba(255,255,255,0)');
  });

  it('niceMax, speedup and frameToKeyTime guard Infinity and NaN safely', () => {
    expect(niceMax(Infinity)).toBe(1);
    expect(niceMax(-Infinity)).toBe(1);
    expect(speedup(Infinity, 10, false)).toBe(0);
    expect(speedup(10, Infinity, true)).toBe(0);
    expect(frameToKeyTime(Number.NaN, 30)).toBe(0);
    expect(frameToKeyTime(30, Infinity)).toBe(0);
  });
});
