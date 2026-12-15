/**
 * A small, dependency-free syntax tokenizer for TypeScript/JavaScript,
 * Python and Bash. It is intentionally simple (regex rules, no grammar) but
 * good enough for colouring short snippets in videos.
 *
 * Guarantee: concatenating the `text` of every token of every line, joined
 * with "\n", reproduces the input exactly.
 */

import { getWasm } from './wasmBridge';

export type Language = 'ts' | 'js' | 'py' | 'bash';

const LANG_CODE: Record<Language, number> = { ts: 0, js: 1, py: 2, bash: 3 };
const TOKEN_TYPES: readonly TokenType[] = [
  'plain',
  'keyword',
  'string',
  'comment',
  'number',
  'function',
  'type',
  'operator',
  'punctuation',
];
const NEWLINE_SENTINEL = 0xffffffff;
const TOK_SURROGATE_RE = /[\ud800-\udfff]/;

function hasUnpairedSurrogate(s: string): boolean {
  if (!TOK_SURROGATE_RE.test(s)) return false;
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

export type TokenType =
  | 'plain'
  | 'keyword'
  | 'string'
  | 'comment'
  | 'number'
  | 'function'
  | 'type'
  | 'operator'
  | 'punctuation';

export interface Token {
  type: TokenType;
  text: string;
}

const TS_KEYWORDS = new Set([
  'abstract', 'as', 'async', 'await', 'break', 'case', 'catch', 'class', 'const', 'continue', 'debugger',
  'declare', 'default', 'delete', 'do', 'else', 'enum', 'export', 'extends', 'false', 'finally', 'for',
  'from', 'function', 'get', 'if', 'implements', 'import', 'in', 'instanceof', 'interface', 'keyof', 'let',
  'new', 'null', 'of', 'private', 'protected', 'public', 'readonly', 'return', 'satisfies', 'set', 'static',
  'super', 'switch', 'this', 'throw', 'true', 'try', 'type', 'typeof', 'undefined', 'var', 'void', 'while',
  'with', 'yield',
]);

const TS_TYPES = new Set([
  'any', 'bigint', 'boolean', 'never', 'number', 'object', 'string', 'symbol', 'unknown',
]);

const PY_KEYWORDS = new Set([
  'False', 'None', 'True', 'and', 'as', 'assert', 'async', 'await', 'break', 'class', 'continue', 'def',
  'del', 'elif', 'else', 'except', 'finally', 'for', 'from', 'global', 'if', 'import', 'in', 'is', 'lambda',
  'match', 'case', 'nonlocal', 'not', 'or', 'pass', 'raise', 'return', 'try', 'while', 'with', 'yield',
]);

const PY_BUILTINS = new Set([
  'self', 'cls', 'int', 'float', 'str', 'bool', 'list', 'dict', 'set', 'tuple', 'bytes', 'object', 'type',
]);

const BASH_KEYWORDS = new Set([
  'if', 'then', 'else', 'elif', 'fi', 'for', 'in', 'do', 'done', 'while', 'until', 'case', 'esac',
  'function', 'return', 'export', 'local', 'readonly', 'set', 'unset',
]);

type Classifier = (match: string, code: string, end: number, state: ScanState) => TokenType;

interface Rule {
  re: RegExp;
  type: TokenType | Classifier;
  /** Optional guard on the character before the match. */
  guard?: (code: string, pos: number) => boolean;
}

interface ScanState {
  /** Bash: true when the next word is in command position. */
  expectCommand: boolean;
}

const afterSpaceOrStart = (code: string, pos: number) => pos === 0 || /\s/.test(code[pos - 1]);

function isCallAhead(code: string, end: number): boolean {
  return /^\s*\(/.test(code.slice(end, end + 32));
}

const tsIdentifier: Classifier = (word, code, end) => {
  if (TS_KEYWORDS.has(word)) return 'keyword';
  if (TS_TYPES.has(word)) return 'type';
  if (isCallAhead(code, end)) return 'function';
  if (/^[A-Z]/.test(word)) return 'type';
  return 'plain';
};

const pyIdentifier: Classifier = (word, code, end) => {
  if (PY_KEYWORDS.has(word)) return 'keyword';
  if (isCallAhead(code, end)) return 'function';
  if (PY_BUILTINS.has(word)) return 'type';
  if (/^[A-Z]/.test(word)) return 'type';
  return 'plain';
};

const bashWord: Classifier = (word, _code, _end, state) => {
  if (BASH_KEYWORDS.has(word)) {
    state.expectCommand = ['if', 'then', 'else', 'elif', 'do', 'while', 'until'].includes(word);
    return 'keyword';
  }
  if (state.expectCommand && !word.includes('=')) {
    state.expectCommand = false;
    return 'function';
  }
  return 'plain';
};

// Hex, binary and octal (optionally BigInt), then decimals with an optional
// BigInt "n" or Python complex "j" suffix.
const NUMBER =
  /\b(?:(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|0[oO][0-7_]+)n?|\d[\d_]*(?:\.\d+)?(?:[eE][+-]?\d+)?[nj]?)\b/y;

const RULES: Record<Language, Rule[]> = {
  ts: [
    { re: /\s+/y, type: 'plain' },
    { re: /\/\/[^\n]*/y, type: 'comment' },
    { re: /\/\*[\s\S]*?(?:\*\/|$)/y, type: 'comment' },
    { re: /`(?:\\[\s\S]|[^\\`])*`?/y, type: 'string' },
    { re: /"(?:\\.|[^"\\\n])*"?/y, type: 'string' },
    { re: /'(?:\\.|[^'\\\n])*'?/y, type: 'string' },
    { re: NUMBER, type: 'number' },
    { re: /[\p{ID_Start}_$][\p{ID_Continue}$\u200c\u200d]*/yu, type: tsIdentifier },
    { re: /=>|[+\-*/%=<>!&|^~?:]+/y, type: 'operator' },
    { re: /[{}()[\];,.@]/y, type: 'punctuation' },
  ],
  js: [],
  py: [
    { re: /\s+/y, type: 'plain' },
    { re: /#[^\n]*/y, type: 'comment' },
    { re: /(?:[rRbBfFuU]{1,2})?(?:"""[\s\S]*?(?:"""|$)|'''[\s\S]*?(?:'''|$))/y, type: 'string' },
    { re: /(?:[rRbBfFuU]{1,2})?"(?:\\.|[^"\\\n])*"?/y, type: 'string' },
    { re: /(?:[rRbBfFuU]{1,2})?'(?:\\.|[^'\\\n])*'?/y, type: 'string' },
    { re: /@[\p{ID_Start}_][\p{ID_Continue}.]*/yu, type: 'function' },
    { re: NUMBER, type: 'number' },
    { re: /[\p{ID_Start}_]\p{ID_Continue}*/yu, type: pyIdentifier },
    { re: /->|[+\-*/%=<>!&|^~:]+/y, type: 'operator' },
    { re: /[{}()[\];,.]/y, type: 'punctuation' },
  ],
  bash: [
    { re: /\s+/y, type: 'plain' },
    { re: /#[^\n]*/y, type: 'comment', guard: afterSpaceOrStart },
    // "\\[\s\S]" so a backslash-newline inside the quotes stays in the string.
    { re: /"(?:\\[\s\S]|[^"\\])*"?/y, type: 'string' },
    { re: /'[^']*'?/y, type: 'string' },
    { re: /\$\{[^}\n]*\}?|\$[A-Za-z_]\w*|\$[0-9@#?$!*-]/y, type: 'type' },
    { re: /--?[A-Za-z0-9][\w-]*(?:=[^\s;|&]*)?/y, type: 'operator', guard: afterSpaceOrStart },
    { re: /\d+(?![^\s;|&)])/y, type: 'number' },
    { re: /&&|\|\||[|;]/y, type: 'operator' },
    { re: /[<>&]+|\\/y, type: 'operator' },
    { re: /\$\(|[(){}[\]]/y, type: 'punctuation' },
    { re: /[^\s"'$|&;()<>#\\[\]{}]+/y, type: bashWord },
  ],
};
RULES.js = RULES.ts;

/**
 * Bash: true when `whitespace` is the newline of a line continuation, i.e. it
 * starts with a single newline that directly follows an unescaped backslash.
 */
function continuesLine(previous: readonly Token[], whitespace: string): boolean {
  if (!/^\r?\n[^\n]*$/.test(whitespace)) return false;
  let backslashes = 0;
  for (let i = previous.length - 1; i >= 0 && previous[i].text === '\\'; i--) backslashes++;
  return backslashes % 2 === 1;
}

/** Tokenizes `code` into lines of tokens. Always returns `code.split("\n").length` lines. */
export function tokenize(code: string, language: Language = 'ts'): Token[][] {
  const wasm = getWasm();
  if (wasm && !hasUnpairedSurrogate(code)) {
    const langCode = LANG_CODE[language] ?? 0;
    const packed = wasm.tokenize_wasm(code, langCode);
    const lines: Token[][] = [[]];
    let cur = lines[0];
    let i = 0;
    const n = packed.length;
    while (i < n) {
      const tag = packed[i];
      if (tag === NEWLINE_SENTINEL) {
        cur = [];
        lines.push(cur);
        i += 1;
      } else {
        cur.push({ type: TOKEN_TYPES[tag], text: code.slice(packed[i + 1], packed[i + 2]) });
        i += 3;
      }
    }
    return lines;
  }
  const rules = RULES[language] ?? RULES.ts;
  const state: ScanState = { expectCommand: true };
  const flat: Token[] = [];
  let pos = 0;

  const push = (type: TokenType, text: string) => {
    flat.push({ type, text });
  };

  while (pos < code.length) {
    let matched = false;
    for (const rule of rules) {
      if (rule.guard && !rule.guard(code, pos)) continue;
      rule.re.lastIndex = pos;
      const m = rule.re.exec(code);
      if (!m || m[0].length === 0) continue;
      const text = m[0];
      const end = pos + text.length;
      const type = typeof rule.type === 'function' ? rule.type(text, code, end, state) : rule.type;
      if (language === 'bash') {
        if (type === 'plain' && text.includes('\n') && !continuesLine(flat, text)) state.expectCommand = true;
        if (type === 'operator' && /^(?:&&|\|\||\||;)$/.test(text)) state.expectCommand = true;
        if (type === 'punctuation' && text === '$(') state.expectCommand = true;
      }
      push(type, text);
      pos = end;
      matched = true;
      break;
    }
    if (!matched) {
      // Take a whole code point so an astral character is never split into
      // two lone surrogates (an unpaired surrogate is still one unit).
      const ch = String.fromCodePoint(code.codePointAt(pos) as number);
      push('plain', ch);
      pos += ch.length;
    }
  }

  // Split tokens that contain newlines into per-line arrays.
  const lines: Token[][] = [[]];
  for (const token of flat) {
    const parts = token.text.split('\n');
    parts.forEach((part, i) => {
      if (i > 0) lines.push([]);
      if (part.length > 0) lines[lines.length - 1].push({ type: token.type, text: part });
    });
  }
  return lines;
}
