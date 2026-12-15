import { getWasm } from './wasmBridge';

export type DiffLineType = 'add' | 'remove' | 'context';

export interface DiffLine {
  type: DiffLineType;
  /** Line text without the leading marker. */
  text: string;
  /** Line number in the old file (undefined for added lines). */
  oldNumber?: number;
  /** Line number in the new file (undefined for removed lines). */
  newNumber?: number;
}

const SURROGATE_RE = /[\ud800-\udfff]/;
const DIFF_KINDS: readonly DiffLineType[] = ['context', 'add', 'remove'];

function hasLoneSurrogate(s: string): boolean {
  if (!SURROGATE_RE.test(s)) return false;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c >= 0xd800 && c <= 0xdbff) {
      if (i + 1 >= s.length) return true;
      const next = s.charCodeAt(i + 1);
      if (next < 0xdc00 || next > 0xdfff) return true;
      i++;
    } else if (c >= 0xdc00 && c <= 0xdfff) {
      return true;
    }
  }
  return false;
}

function splitDiffLines(text: string): string[] {
  if (text.length === 0) return [];
  const lines = text.replace(/\r\n/g, '\n').split('\n');
  if (lines.length > 0 && lines[lines.length - 1] === '') lines.pop();
  return lines;
}

/**
 * Computes a shortest-edit-script line diff (Myers O(ND)) between `before` and
 * `after`, returning 1-based numbered `DiffLine` records directly consumable by
 * `CodeDiffReveal` or custom diff animations.
 */
export function diffLines(before: string, after: string): DiffLine[] {
  const a = splitDiffLines(before);
  const b = splitDiffLines(after);
  if (a.length === 0 && b.length === 0) return [];

  const wasm = getWasm();
  if (wasm && !hasLoneSurrogate(before) && !hasLoneSurrogate(after)) {
    const packed = wasm.diff_lines_wasm(before, after);
    const count = packed.length / 3;
    const out = new Array<DiffLine>(count);
    for (let i = 0, p = 0; i < count; i++, p += 3) {
      const type = DIFF_KINDS[packed[p]];
      const oi = packed[p + 1];
      const ni = packed[p + 2];
      if (type === 'add') {
        out[i] = { type, text: b[ni], newNumber: ni + 1 };
      } else if (type === 'remove') {
        out[i] = { type, text: a[oi], oldNumber: oi + 1 };
      } else {
        out[i] = { type, text: a[oi], oldNumber: oi + 1, newNumber: ni + 1 };
      }
    }
    return out;
  }

  return diffLinesPure(a, b);
}

function diffLinesPure(a: readonly string[], b: readonly string[]): DiffLine[] {
  const n = a.length;
  const m = b.length;
  if (n === 0) return b.map((text, j) => ({ type: 'add', text, newNumber: j + 1 }));
  if (m === 0) return a.map((text, i) => ({ type: 'remove', text, oldNumber: i + 1 }));

  let prefix = 0;
  const minLen = Math.min(n, m);
  while (prefix < minLen && a[prefix] === b[prefix]) prefix++;
  let suffix = 0;
  while (suffix < minLen - prefix && a[n - 1 - suffix] === b[m - 1 - suffix]) suffix++;

  const aMid = a.slice(prefix, n - suffix);
  const bMid = b.slice(prefix, m - suffix);
  const nn = aMid.length;
  const mm = bMid.length;

  const out: DiffLine[] = [];
  for (let i = 0; i < prefix; i++) {
    out.push({ type: 'context', text: a[i], oldNumber: i + 1, newNumber: i + 1 });
  }

  if (nn === 0) {
    for (let j = 0; j < mm; j++) {
      out.push({ type: 'add', text: bMid[j], newNumber: prefix + j + 1 });
    }
  } else if (mm === 0) {
    for (let i = 0; i < nn; i++) {
      out.push({ type: 'remove', text: aMid[i], oldNumber: prefix + i + 1 });
    }
  } else {
    const maxD = nn + mm;
    const offset = maxD;
    const v = new Int32Array(2 * maxD + 1);
    const trace: Int32Array[] = [];
    let foundD = maxD;

    outer: for (let d = 0; d <= maxD; d++) {
      trace.push(v.slice(offset - d, offset + d + 1));
      for (let k = -d; k <= d; k += 2) {
        const kIdx = k + offset;
        let x = k === -d || (k !== d && v[kIdx - 1] < v[kIdx + 1]) ? v[kIdx + 1] : v[kIdx - 1] + 1;
        let y = x - k;
        while (x < nn && y < mm && aMid[x] === bMid[y]) {
          x++;
          y++;
        }
        v[kIdx] = x;
        if (x >= nn && y >= mm) {
          foundD = d;
          break outer;
        }
      }
    }

    const midOps: DiffLine[] = [];
    let x = nn;
    let y = mm;
    for (let d = foundD; d >= 1; d--) {
      const snap = trace[d];
      const k = x - y;
      const getV = (kk: number) => snap[kk + d];
      const prevK = k === -d || (k !== d && getV(k - 1) < getV(k + 1)) ? k + 1 : k - 1;
      const prevX = getV(prevK);
      const prevY = prevX - prevK;

      while (x > prevX && y > prevY) {
        x--;
        y--;
        midOps.push({ type: 'context', text: aMid[x], oldNumber: prefix + x + 1, newNumber: prefix + y + 1 });
      }
      if (x === prevX) {
        y--;
        midOps.push({ type: 'add', text: bMid[y], newNumber: prefix + y + 1 });
      } else {
        x--;
        midOps.push({ type: 'remove', text: aMid[x], oldNumber: prefix + x + 1 });
      }
    }
    while (x > 0 && y > 0) {
      x--;
      y--;
      midOps.push({ type: 'context', text: aMid[x], oldNumber: prefix + x + 1, newNumber: prefix + y + 1 });
    }
    midOps.reverse();
    for (const op of midOps) out.push(op);
  }

  for (let s = 0; s < suffix; s++) {
    const oi = n - suffix + s;
    const ni = m - suffix + s;
    out.push({ type: 'context', text: a[oi], oldNumber: oi + 1, newNumber: ni + 1 });
  }
  return out;
}

/**
 * Parses a minimal unified diff body: each line starts with "+", "-" or " ".
 * File/hunk headers and git metadata are skipped. Inside a hunk, leading
 * "+"/"-" characters belong to the changed line. Unmarked lines are treated
 * as context so hand-written diffs stay forgiving.
 *
 * Without a hunk header, "--- x" is only a file header when the next line is
 * "+++ y" (headers always come as a pair); otherwise it is a removed line
 * whose text starts with "-- ", such as an SQL comment.
 */
export function parseUnifiedDiff(text: string): DiffLine[] {
  const lines = text.replace(/\r\n/g, '\n').split('\n');
  if (lines.length > 0 && lines[lines.length - 1] === '') lines.pop();
  const out: DiffLine[] = [];
  let oldNo = 1;
  let newNo = 1;
  let inHunk = false;
  // True between a "diff --git" line and its first hunk: everything there
  // (index, file modes, renames, ---/+++, "Binary files ...") is metadata.
  let inGitHeader = false;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (line.startsWith('diff --git ')) {
      inHunk = false;
      inGitHeader = true;
      continue;
    }
    if (line === '\\ No newline at end of file') continue;
    if (line.startsWith('@@')) {
      const m = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(line);
      if (m) {
        oldNo = Number(m[1]);
        newNo = Number(m[2]);
        inHunk = true;
      }
      inGitHeader = false;
      continue;
    }
    if (inGitHeader) continue;
    if (!inHunk) {
      if (/^index [0-9a-f]{4,}\.\.[0-9a-f]{4,}/.test(line)) continue;
      if (/^---[ \t]/.test(line) && /^\+\+\+[ \t]/.test(lines[i + 1] ?? '')) {
        i += 1; // skip the "+++" half of the header pair too
        continue;
      }
    }
    if (line.startsWith('+')) {
      out.push({ type: 'add', text: line.slice(1), newNumber: newNo++ });
    } else if (line.startsWith('-')) {
      out.push({ type: 'remove', text: line.slice(1), oldNumber: oldNo++ });
    } else {
      const body = line.startsWith(' ') ? line.slice(1) : line;
      out.push({ type: 'context', text: body, oldNumber: oldNo++, newNumber: newNo++ });
    }
  }
  return out;
}
