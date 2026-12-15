use unicode_ident::{is_xid_continue, is_xid_start};

pub const TOK_PLAIN: u32 = 0;
pub const TOK_KEYWORD: u32 = 1;
pub const TOK_STRING: u32 = 2;
pub const TOK_COMMENT: u32 = 3;
pub const TOK_NUMBER: u32 = 4;
pub const TOK_FUNCTION: u32 = 5;
pub const TOK_TYPE: u32 = 6;
pub const TOK_OPERATOR: u32 = 7;
pub const TOK_PUNCTUATION: u32 = 8;
pub const NEWLINE_SENTINEL: u32 = u32::MAX;

#[inline]
fn is_js_ws(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\n' | '\r' | '\u{000b}' | '\u{000c}' | '\u{00a0}'
            | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}'
            | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

#[inline]
fn is_js_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

#[inline]
fn is_ascii_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[inline]
fn is_id_start(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_alphabetic()
    } else {
        is_xid_start(c) || matches!(c, '\u{2118}' | '\u{212E}' | '\u{309B}' | '\u{309C}')
    }
}

#[inline]
fn is_id_continue(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_alphanumeric() || c == '_'
    } else {
        is_xid_continue(c) || matches!(c, '\u{2118}' | '\u{212E}' | '\u{309B}' | '\u{309C}')
    }
}

fn is_ts_keyword(w: &str) -> bool {
    matches!(
        w,
        "abstract" | "as" | "async" | "await" | "break" | "case" | "catch" | "class" | "const"
            | "continue" | "debugger" | "declare" | "default" | "delete" | "do" | "else" | "enum"
            | "export" | "extends" | "false" | "finally" | "for" | "from" | "function" | "get"
            | "if" | "implements" | "import" | "in" | "instanceof" | "interface" | "keyof" | "let"
            | "new" | "null" | "of" | "private" | "protected" | "public" | "readonly" | "return"
            | "satisfies" | "set" | "static" | "super" | "switch" | "this" | "throw" | "true"
            | "try" | "type" | "typeof" | "undefined" | "var" | "void" | "while" | "with" | "yield"
    )
}

fn is_ts_type(w: &str) -> bool {
    matches!(
        w,
        "any" | "bigint" | "boolean" | "never" | "number" | "object" | "string" | "symbol" | "unknown"
    )
}

fn is_py_keyword(w: &str) -> bool {
    matches!(
        w,
        "False" | "None" | "True" | "and" | "as" | "assert" | "async" | "await" | "break"
            | "class" | "continue" | "def" | "del" | "elif" | "else" | "except" | "finally"
            | "for" | "from" | "global" | "if" | "import" | "in" | "is" | "lambda" | "match"
            | "case" | "nonlocal" | "not" | "or" | "pass" | "raise" | "return" | "try" | "while"
            | "with" | "yield"
    )
}

fn is_py_builtin(w: &str) -> bool {
    matches!(
        w,
        "self" | "cls" | "int" | "float" | "str" | "bool" | "list" | "dict" | "set" | "tuple"
            | "bytes" | "object" | "type"
    )
}

fn is_bash_keyword(w: &str) -> bool {
    matches!(
        w,
        "if" | "then" | "else" | "elif" | "fi" | "for" | "in" | "do" | "done" | "while" | "until"
            | "case" | "esac" | "function" | "return" | "export" | "local" | "readonly" | "set"
            | "unset"
    )
}

fn is_bash_expect_cmd_kw(w: &str) -> bool {
    matches!(w, "if" | "then" | "else" | "elif" | "do" | "while" | "until")
}

/// Checks if `code[end..]` starts with optional whitespace followed by `(` within 32 UTF-16 units.
fn is_call_ahead(code: &str, end_byte: usize) -> bool {
    let mut u16_seen = 0usize;
    for c in code[end_byte..].chars() {
        let len16 = c.len_utf16();
        if u16_seen + len16 > 32 {
            return false;
        }
        if c == '(' {
            return true;
        }
        if !is_js_ws(c) {
            return false;
        }
        u16_seen += len16;
    }
    false
}

fn match_number(bytes: &[u8], pos: usize) -> Option<usize> {
    if pos >= bytes.len() || !bytes[pos].is_ascii_digit() {
        return None;
    }
    if pos > 0 && is_ascii_word(bytes[pos - 1]) {
        return None;
    }
    let end_ok = |idx: usize| idx >= bytes.len() || !is_ascii_word(bytes[idx]);

    // Branch 1: 0x / 0b / 0o
    if bytes[pos] == b'0' && pos + 2 < bytes.len() {
        let prefix = bytes[pos + 1];
        let pred: Option<fn(u8) -> bool> = match prefix {
            b'x' | b'X' => Some(|b| b.is_ascii_hexdigit() || b == b'_'),
            b'b' | b'B' => Some(|b| b == b'0' || b == b'1' || b == b'_'),
            b'o' | b'O' => Some(|b| matches!(b, b'0'..=b'7' | b'_')),
            _ => None,
        };
        if let Some(is_dig) = pred {
            let mut i = pos + 2;
            while i < bytes.len() && is_dig(bytes[i]) {
                i += 1;
            }
            if i > pos + 2 {
                if i < bytes.len() && bytes[i] == b'n' && end_ok(i + 1) {
                    return Some(i + 1);
                }
                if end_ok(i) {
                    return Some(i);
                }
            }
        }
    }

    // Branch 2: decimal with optional frac, exp, [nj]
    let mut i = pos + 1;
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
        i += 1;
    }
    let after_int = i;

    let mut after_frac = None;
    if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
        let mut j = i + 2;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        after_frac = Some(j);
        i = j;
    }

    let mut after_exp = None;
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
            j += 1;
        }
        let d_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > d_start {
            after_exp = Some(j);
        }
    }

    let candidates = [after_exp, after_frac, Some(after_int)];
    for cand in candidates.into_iter().flatten() {
        if cand < bytes.len() && (bytes[cand] == b'n' || bytes[cand] == b'j') && end_ok(cand + 1) {
            return Some(cand + 1);
        }
        if end_ok(cand) {
            return Some(cand);
        }
    }
    None
}

fn match_ws(code: &str, pos: usize) -> Option<usize> {
    let mut end = pos;
    for (rel, c) in code[pos..].char_indices() {
        if is_js_ws(c) {
            end = pos + rel + c.len_utf8();
        } else {
            break;
        }
    }
    if end > pos { Some(end) } else { None }
}

fn match_single_line_string(code: &str, pos: usize, quote: u8) -> usize {
    let bytes = code.as_bytes();
    let mut i = pos + 1;
    while i < bytes.len() {
        let b = bytes[i];
        if b == quote {
            return i + 1;
        }
        if b == b'\n' {
            return i;
        }
        if b == b'\\' {
            if i + 1 >= bytes.len() {
                return i;
            }
            let next_c = code[i + 1..].chars().next().unwrap();
            if is_js_line_terminator(next_c) {
                return i;
            }
            i += 1 + next_c.len_utf8();
        } else {
            let c = code[i..].chars().next().unwrap();
            i += c.len_utf8();
        }
    }
    i
}

fn match_multiline_escaped_string(code: &str, pos: usize, quote: u8) -> usize {
    let bytes = code.as_bytes();
    let mut i = pos + 1;
    while i < bytes.len() {
        let b = bytes[i];
        if b == quote {
            return i + 1;
        }
        if b == b'\\' {
            if i + 1 >= bytes.len() {
                return i;
            }
            let next_c = code[i + 1..].chars().next().unwrap();
            i += 1 + next_c.len_utf8();
        } else {
            let c = code[i..].chars().next().unwrap();
            i += c.len_utf8();
        }
    }
    i
}

fn match_py_string(code: &str, pos: usize) -> Option<usize> {
    let bytes = code.as_bytes();
    let mut qpos = pos;
    let is_prefix = |b: u8| matches!(b, b'r' | b'R' | b'b' | b'B' | b'f' | b'F' | b'u' | b'U');
    if qpos < bytes.len() && is_prefix(bytes[qpos]) {
        if qpos + 1 < bytes.len() && (bytes[qpos + 1] == b'"' || bytes[qpos + 1] == b'\'') {
            qpos += 1;
        } else if qpos + 2 < bytes.len()
            && is_prefix(bytes[qpos + 1])
            && (bytes[qpos + 2] == b'"' || bytes[qpos + 2] == b'\'')
        {
            qpos += 2;
        } else {
            return None;
        }
    }
    if qpos >= bytes.len() || (bytes[qpos] != b'"' && bytes[qpos] != b'\'') {
        return None;
    }
    let q = bytes[qpos];
    if qpos + 2 < bytes.len() && bytes[qpos + 1] == q && bytes[qpos + 2] == q {
        let needle = if q == b'"' { "\"\"\"" } else { "'''" };
        if let Some(rel) = code[qpos + 3..].find(needle) {
            return Some(qpos + 3 + rel + 3);
        }
        return Some(bytes.len());
    }
    Some(match_single_line_string(code, qpos, q))
}

fn is_ts_op_byte(b: u8) -> bool {
    matches!(
        b,
        b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'<' | b'>' | b'!' | b'&' | b'|' | b'^' | b'~' | b'?' | b':'
    )
}

fn is_py_op_byte(b: u8) -> bool {
    matches!(
        b,
        b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'<' | b'>' | b'!' | b'&' | b'|' | b'^' | b'~' | b':'
    )
}

fn is_bash_word_char(c: char) -> bool {
    !is_js_ws(c)
        && !matches!(
            c,
            '"' | '\'' | '$' | '|' | '&' | ';' | '(' | ')' | '<' | '>' | '#' | '\\' | '[' | ']' | '{' | '}'
        )
}

fn emit_token(out: &mut Vec<u32>, tok_type: u32, slice: &str, start_u16: u32) -> u32 {
    if slice.is_ascii() {
        let bytes = slice.as_bytes();
        let mut seg_start = 0usize;
        for (i, &b) in bytes.iter().enumerate() {
            if b == b'\n' {
                if i > seg_start {
                    out.push(tok_type);
                    out.push(start_u16 + seg_start as u32);
                    out.push(start_u16 + i as u32);
                }
                out.push(NEWLINE_SENTINEL);
                seg_start = i + 1;
            }
        }
        if bytes.len() > seg_start {
            out.push(tok_type);
            out.push(start_u16 + seg_start as u32);
            out.push(start_u16 + bytes.len() as u32);
        }
        return start_u16 + bytes.len() as u32;
    }

    let mut cur = start_u16;
    let mut seg_start_u16 = start_u16;
    for c in slice.chars() {
        if c == '\n' {
            if cur > seg_start_u16 {
                out.push(tok_type);
                out.push(seg_start_u16);
                out.push(cur);
            }
            out.push(NEWLINE_SENTINEL);
            cur += 1;
            seg_start_u16 = cur;
        } else {
            cur += c.len_utf16() as u32;
        }
    }
    if cur > seg_start_u16 {
        out.push(tok_type);
        out.push(seg_start_u16);
        out.push(cur);
    }
    cur
}

fn continues_line(trailing_backslashes: usize, ws: &str) -> bool {
    if trailing_backslashes.is_multiple_of(2) {
        return false;
    }
    let rest = if let Some(r) = ws.strip_prefix("\r\n") {
        r
    } else if let Some(r) = ws.strip_prefix('\n') {
        r
    } else {
        return false;
    };
    !rest.contains('\n')
}

pub fn tokenize_packed(code: &str, lang: u8) -> Vec<u32> {
    let bytes = code.as_bytes();
    let len = bytes.len();
    let mut out = Vec::with_capacity((len / 2).max(16));
    let mut pos = 0usize;
    let mut cur_u16 = 0u32;

    match lang {
        2 => {
            while pos < len {
                let b = bytes[pos];
                if let Some(end) = match_ws(code, pos) {
                    cur_u16 = emit_token(&mut out, TOK_PLAIN, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                if b == b'#' {
                    let end = bytes[pos..]
                        .iter()
                        .position(|&c| c == b'\n')
                        .map_or(len, |rel| pos + rel);
                    cur_u16 = emit_token(&mut out, TOK_COMMENT, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                if let Some(end) = match_py_string(code, pos) {
                    cur_u16 = emit_token(&mut out, TOK_STRING, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                if b == b'@' && pos + 1 < len {
                    let next_c = code[pos + 1..].chars().next().unwrap();
                    if is_id_start(next_c) || next_c == '_' {
                        let mut end = pos + 1 + next_c.len_utf8();
                        for (rel, c) in code[end..].char_indices() {
                            if is_id_continue(c) || c == '.' {
                                end = pos + 1 + next_c.len_utf8() + rel + c.len_utf8();
                            } else {
                                break;
                            }
                        }
                        cur_u16 = emit_token(&mut out, TOK_FUNCTION, &code[pos..end], cur_u16);
                        pos = end;
                        continue;
                    }
                }
                if let Some(end) = match_number(bytes, pos) {
                    cur_u16 = emit_token(&mut out, TOK_NUMBER, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                let first_c = code[pos..].chars().next().unwrap();
                if is_id_start(first_c) || first_c == '_' {
                    let mut end = pos + first_c.len_utf8();
                    for (rel, c) in code[end..].char_indices() {
                        if is_id_continue(c) {
                            end = pos + first_c.len_utf8() + rel + c.len_utf8();
                        } else {
                            break;
                        }
                    }
                    let word = &code[pos..end];
                    let ttype = if is_py_keyword(word) {
                        TOK_KEYWORD
                    } else if is_call_ahead(code, end) {
                        TOK_FUNCTION
                    } else if is_py_builtin(word) || first_c.is_ascii_uppercase() {
                        TOK_TYPE
                    } else {
                        TOK_PLAIN
                    };
                    cur_u16 = emit_token(&mut out, ttype, word, cur_u16);
                    pos = end;
                    continue;
                }
                if b == b'-' && pos + 1 < len && bytes[pos + 1] == b'>' {
                    cur_u16 = emit_token(&mut out, TOK_OPERATOR, &code[pos..pos + 2], cur_u16);
                    pos += 2;
                    continue;
                }
                if is_py_op_byte(b) {
                    let mut end = pos + 1;
                    while end < len && is_py_op_byte(bytes[end]) {
                        end += 1;
                    }
                    cur_u16 = emit_token(&mut out, TOK_OPERATOR, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                if matches!(b, b'{' | b'}' | b'(' | b')' | b'[' | b']' | b';' | b',' | b'.') {
                    cur_u16 = emit_token(&mut out, TOK_PUNCTUATION, &code[pos..pos + 1], cur_u16);
                    pos += 1;
                    continue;
                }
                let end = pos + first_c.len_utf8();
                cur_u16 = emit_token(&mut out, TOK_PLAIN, &code[pos..end], cur_u16);
                pos = end;
            }
        }
        3 => {
            let mut expect_command = true;
            let mut trailing_backslashes = 0usize;
            let mut prev_char: Option<char> = None;

            while pos < len {
                let b = bytes[pos];
                let after_ws_or_start = prev_char.is_none_or(is_js_ws);

                let (ttype, end) = if let Some(end) = match_ws(code, pos) {
                    (TOK_PLAIN, end)
                } else if b == b'#' && after_ws_or_start {
                    let end = bytes[pos..]
                        .iter()
                        .position(|&c| c == b'\n')
                        .map_or(len, |rel| pos + rel);
                    (TOK_COMMENT, end)
                } else if b == b'"' {
                    (TOK_STRING, match_multiline_escaped_string(code, pos, b'"'))
                } else if b == b'\'' {
                    let end = bytes[pos + 1..]
                        .iter()
                        .position(|&c| c == b'\'')
                        .map_or(len, |rel| pos + 1 + rel + 1);
                    (TOK_STRING, end)
                } else if b == b'$' && pos + 1 < len && bytes[pos + 1] == b'{' {
                    let mut end = pos + 2;
                    while end < len && bytes[end] != b'}' && bytes[end] != b'\n' {
                        end += 1;
                    }
                    if end < len && bytes[end] == b'}' {
                        end += 1;
                    }
                    (TOK_TYPE, end)
                } else if b == b'$'
                    && pos + 1 < len
                    && (bytes[pos + 1].is_ascii_alphabetic() || bytes[pos + 1] == b'_')
                {
                    let mut end = pos + 2;
                    while end < len && is_ascii_word(bytes[end]) {
                        end += 1;
                    }
                    (TOK_TYPE, end)
                } else if b == b'$'
                    && pos + 1 < len
                    && matches!(
                        bytes[pos + 1],
                        b'0'..=b'9' | b'@' | b'#' | b'?' | b'$' | b'!' | b'*' | b'-'
                    )
                {
                    (TOK_TYPE, pos + 2)
                } else if b == b'-'
                    && after_ws_or_start
                    && ((pos + 1 < len && bytes[pos + 1].is_ascii_alphanumeric())
                        || (pos + 2 < len && bytes[pos + 1] == b'-' && bytes[pos + 2].is_ascii_alphanumeric()))
                {
                    let mut end = if bytes[pos + 1] == b'-' { pos + 3 } else { pos + 2 };
                    while end < len && (is_ascii_word(bytes[end]) || bytes[end] == b'-') {
                        end += 1;
                    }
                    if end < len && bytes[end] == b'=' {
                        end += 1;
                        while end < len {
                            let c = code[end..].chars().next().unwrap();
                            if is_js_ws(c) || matches!(c, ';' | '|' | '&') {
                                break;
                            }
                            end += c.len_utf8();
                        }
                    }
                    (TOK_OPERATOR, end)
                } else if b.is_ascii_digit() && {
                    let mut d_end = pos + 1;
                    while d_end < len && bytes[d_end].is_ascii_digit() {
                        d_end += 1;
                    }
                    d_end == len || {
                        let nc = code[d_end..].chars().next().unwrap();
                        is_js_ws(nc) || matches!(nc, ';' | '|' | '&' | ')')
                    }
                } {
                    let mut d_end = pos + 1;
                    while d_end < len && bytes[d_end].is_ascii_digit() {
                        d_end += 1;
                    }
                    (TOK_NUMBER, d_end)
                } else if (b == b'&' && pos + 1 < len && bytes[pos + 1] == b'&')
                    || (b == b'|' && pos + 1 < len && bytes[pos + 1] == b'|')
                {
                    (TOK_OPERATOR, pos + 2)
                } else if b == b'|' || b == b';' {
                    (TOK_OPERATOR, pos + 1)
                } else if b == b'<' || b == b'>' || b == b'&' {
                    let mut end = pos + 1;
                    while end < len && matches!(bytes[end], b'<' | b'>' | b'&') {
                        end += 1;
                    }
                    (TOK_OPERATOR, end)
                } else if b == b'\\' {
                    (TOK_OPERATOR, pos + 1)
                } else if b == b'$' && pos + 1 < len && bytes[pos + 1] == b'(' {
                    (TOK_PUNCTUATION, pos + 2)
                } else if matches!(b, b'(' | b')' | b'{' | b'}' | b'[' | b']') {
                    (TOK_PUNCTUATION, pos + 1)
                } else {
                    let first_c = code[pos..].chars().next().unwrap();
                    if is_bash_word_char(first_c) {
                        let mut end = pos + first_c.len_utf8();
                        for (rel, c) in code[end..].char_indices() {
                            if is_bash_word_char(c) {
                                end = pos + first_c.len_utf8() + rel + c.len_utf8();
                            } else {
                                break;
                            }
                        }
                        let word = &code[pos..end];
                        let t = if is_bash_keyword(word) {
                            expect_command = is_bash_expect_cmd_kw(word);
                            TOK_KEYWORD
                        } else if expect_command && !word.contains('=') {
                            expect_command = false;
                            TOK_FUNCTION
                        } else {
                            TOK_PLAIN
                        };
                        (t, end)
                    } else {
                        (TOK_PLAIN, pos + first_c.len_utf8())
                    }
                };

                let text = &code[pos..end];
                if ttype == TOK_PLAIN && text.contains('\n') && !continues_line(trailing_backslashes, text) {
                    expect_command = true;
                }
                if ttype == TOK_OPERATOR && matches!(text, "&&" | "||" | "|" | ";") {
                    expect_command = true;
                }
                if ttype == TOK_PUNCTUATION && text == "$(" {
                    expect_command = true;
                }
                if text == "\\" {
                    trailing_backslashes += 1;
                } else {
                    trailing_backslashes = 0;
                }

                prev_char = text.chars().next_back();
                cur_u16 = emit_token(&mut out, ttype, text, cur_u16);
                pos = end;
            }
        }
        _ => {
            while pos < len {
                let b = bytes[pos];
                if let Some(end) = match_ws(code, pos) {
                    cur_u16 = emit_token(&mut out, TOK_PLAIN, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                if b == b'/' && pos + 1 < len && bytes[pos + 1] == b'/' {
                    let end = bytes[pos..]
                        .iter()
                        .position(|&c| c == b'\n')
                        .map_or(len, |rel| pos + rel);
                    cur_u16 = emit_token(&mut out, TOK_COMMENT, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                if b == b'/' && pos + 1 < len && bytes[pos + 1] == b'*' {
                    let end = code[pos + 2..]
                        .find("*/")
                        .map_or(len, |rel| pos + 2 + rel + 2);
                    cur_u16 = emit_token(&mut out, TOK_COMMENT, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                if b == b'`' {
                    let end = match_multiline_escaped_string(code, pos, b'`');
                    cur_u16 = emit_token(&mut out, TOK_STRING, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                if b == b'"' {
                    let end = match_single_line_string(code, pos, b'"');
                    cur_u16 = emit_token(&mut out, TOK_STRING, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                if b == b'\'' {
                    let end = match_single_line_string(code, pos, b'\'');
                    cur_u16 = emit_token(&mut out, TOK_STRING, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                if let Some(end) = match_number(bytes, pos) {
                    cur_u16 = emit_token(&mut out, TOK_NUMBER, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                let first_c = code[pos..].chars().next().unwrap();
                if is_id_start(first_c) || first_c == '_' || first_c == '$' {
                    let mut end = pos + first_c.len_utf8();
                    for (rel, c) in code[end..].char_indices() {
                        if is_id_continue(c) || c == '$' || c == '\u{200c}' || c == '\u{200d}' {
                            end = pos + first_c.len_utf8() + rel + c.len_utf8();
                        } else {
                            break;
                        }
                    }
                    let word = &code[pos..end];
                    let ttype = if is_ts_keyword(word) {
                        TOK_KEYWORD
                    } else if is_ts_type(word) {
                        TOK_TYPE
                    } else if is_call_ahead(code, end) {
                        TOK_FUNCTION
                    } else if first_c.is_ascii_uppercase() {
                        TOK_TYPE
                    } else {
                        TOK_PLAIN
                    };
                    cur_u16 = emit_token(&mut out, ttype, word, cur_u16);
                    pos = end;
                    continue;
                }
                if b == b'=' && pos + 1 < len && bytes[pos + 1] == b'>' {
                    cur_u16 = emit_token(&mut out, TOK_OPERATOR, &code[pos..pos + 2], cur_u16);
                    pos += 2;
                    continue;
                }
                if is_ts_op_byte(b) {
                    let mut end = pos + 1;
                    while end < len && is_ts_op_byte(bytes[end]) {
                        end += 1;
                    }
                    cur_u16 = emit_token(&mut out, TOK_OPERATOR, &code[pos..end], cur_u16);
                    pos = end;
                    continue;
                }
                if matches!(b, b'{' | b'}' | b'(' | b')' | b'[' | b']' | b';' | b',' | b'.' | b'@') {
                    cur_u16 = emit_token(&mut out, TOK_PUNCTUATION, &code[pos..pos + 1], cur_u16);
                    pos += 1;
                    continue;
                }
                let end = pos + first_c.len_utf8();
                cur_u16 = emit_token(&mut out, TOK_PLAIN, &code[pos..end], cur_u16);
                pos = end;
            }
        }
    }
    out
}
