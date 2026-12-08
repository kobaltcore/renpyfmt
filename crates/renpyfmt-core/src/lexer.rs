//! Lossless tokenization. Strings and comments are opaque source slices.
use crate::Diagnostic;
use crate::syntax::{Token, TokenKind};

pub fn lex(source: &str) -> Result<Vec<Token>, Diagnostic> {
    let mut tokens = Vec::new();
    let mut pos = 0;
    let bytes = source.as_bytes();
    while pos < source.len() {
        let start = pos;
        let ch = source[pos..].chars().next().unwrap();
        let kind = match ch {
            '\u{feff}' if pos == 0 => {
                pos += ch.len_utf8();
                TokenKind::Whitespace
            }
            ' ' => {
                pos += 1;
                while matches!(bytes.get(pos), Some(b' ')) {
                    pos += 1;
                }
                TokenKind::Whitespace
            }
            '\t' => {
                return Err(Diagnostic::at(
                    source,
                    pos,
                    "tabs are not allowed in Ren'Py scripts",
                ));
            }
            '\r' | '\n' => {
                pos = newline_end(bytes, pos);
                TokenKind::Newline
            }
            '\\' if matches!(bytes.get(pos + 1), Some(b'\r' | b'\n')) => {
                pos = newline_end(bytes, pos + 1);
                TokenKind::Continuation
            }
            '#' => {
                while pos < source.len() && !matches!(bytes[pos], b'\r' | b'\n') {
                    pos += 1;
                }
                TokenKind::Comment
            }
            '\'' | '"' | '`' => {
                pos = string_end(source, pos)?;
                TokenKind::String
            }
            _ if ch.is_ascii_control() => {
                return Err(Diagnostic::at(
                    source,
                    pos,
                    "ASCII control characters are not allowed in Ren'Py scripts",
                ));
            }
            _ if is_word_start(ch) => {
                pos += ch.len_utf8();
                while pos < source.len() {
                    let next = source[pos..].chars().next().unwrap();
                    if !is_word_continue(next) {
                        break;
                    }
                    pos += next.len_utf8();
                }
                // Python prefixes are retained with their literal. The script parser
                // separately restricts dialogue to Ren'Py's optional lowercase r.
                let word = &source[start..pos];
                if matches!(
                    word,
                    "t" | "T"
                        | "tr"
                        | "tR"
                        | "Tr"
                        | "TR"
                        | "rt"
                        | "rT"
                        | "Rt"
                        | "RT"
                        | "r"
                        | "u"
                        | "b"
                        | "f"
                        | "R"
                        | "U"
                        | "B"
                        | "F"
                        | "br"
                        | "rb"
                        | "fr"
                        | "rf"
                        | "Br"
                        | "bR"
                        | "BR"
                        | "Rb"
                        | "rB"
                        | "RB"
                        | "Fr"
                        | "fR"
                        | "FR"
                        | "Rf"
                        | "rF"
                        | "RF"
                ) && matches!(bytes.get(pos), Some(b'\'' | b'"' | b'`'))
                {
                    pos = if word.contains(['f', 'F', 't', 'T']) && bytes[pos] != b'`' {
                        interpolated_string_end(source, start)?
                    } else {
                        string_end(source, pos)?
                    };
                    TokenKind::String
                } else {
                    TokenKind::Word
                }
            }
            _ => {
                pos += ch.len_utf8();
                TokenKind::Symbol
            }
        };
        tokens.push(Token {
            kind,
            span: start..pos,
        });
    }
    Ok(tokens)
}

pub(crate) fn is_word_start(ch: char) -> bool {
    ch == '_' || unicode_ident::is_xid_start(ch)
}
pub(crate) fn is_word_continue(ch: char) -> bool {
    unicode_ident::is_xid_continue(ch)
}

pub(crate) fn decimal_value(ch: char) -> Option<u32> {
    // Starts of the Unicode 15.0 decimal digit runs used by the SDK's Python
    // 3.12 lexer. Ren'Py's script integers use Python's Unicode \d.
    const ZEROS: &[u32] = &[
        0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66,
        0x0CE6, 0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946,
        0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0,
        0xA9F0, 0xAA50, 0xABF0, 0xFF10, 0x104A0, 0x10D30, 0x11066, 0x110F0, 0x11136, 0x111D0,
        0x112F0, 0x11450, 0x114D0, 0x11650, 0x116C0, 0x11730, 0x118E0, 0x11950, 0x11C50, 0x11D50,
        0x11DA0, 0x11F50, 0x16A60, 0x16AC0, 0x16B50, 0x1D7CE, 0x1D7D8, 0x1D7E2, 0x1D7EC, 0x1D7F6,
        0x1E140, 0x1E2F0, 0x1E4F0, 0x1E950, 0x1FBF0,
    ];
    let code = u32::from(ch);
    let index = ZEROS.partition_point(|zero| *zero <= code).checked_sub(1)?;
    let digit = code - ZEROS[index];
    (digit < 10).then_some(digit)
}

fn newline_end(bytes: &[u8], pos: usize) -> usize {
    if bytes[pos] == b'\r' && bytes.get(pos + 1) == Some(&b'\n') {
        pos + 2
    } else {
        pos + 1
    }
}

fn string_end(source: &str, start: usize) -> Result<usize, Diagnostic> {
    let bytes = source.as_bytes();
    let quote = bytes[start];
    let triple = bytes.get(start + 1) == Some(&quote) && bytes.get(start + 2) == Some(&quote);
    let width = if triple { 3 } else { 1 };
    let mut pos = start + width;
    while pos < bytes.len() {
        if bytes[pos] == b'\\' {
            pos += 1;
            if pos < bytes.len() {
                pos += source[pos..].chars().next().unwrap().len_utf8();
            }
            continue;
        }
        if bytes[pos] == quote
            && (!triple
                || (bytes.get(pos + 1) == Some(&quote) && bytes.get(pos + 2) == Some(&quote)))
        {
            return Ok(pos + width);
        }
        pos += source[pos..].chars().next().unwrap().len_utf8();
    }
    Err(Diagnostic::at(source, start, "unterminated string literal"))
}

// Ruff owns Python interpolation syntax, including nested literals, comments,
// and same-quote expressions. Treat the complete result as one opaque token.
fn interpolated_string_end(source: &str, start: usize) -> Result<usize, Diagnostic> {
    use ruff_python_ast::token::TokenKind as PythonToken;
    let mut lexer =
        ruff_python_parser::lexer::lex(&source[start..], ruff_python_parser::Mode::Expression);
    let mut depth = 0;
    loop {
        match lexer.next_token() {
            PythonToken::FStringStart | PythonToken::TStringStart => depth += 1,
            PythonToken::FStringEnd | PythonToken::TStringEnd => {
                depth -= 1;
                if depth == 0 {
                    return Ok(start + usize::from(lexer.current_range().end()));
                }
            }
            PythonToken::EndOfFile | PythonToken::Unknown => {
                return Err(Diagnostic::at(
                    source,
                    start,
                    "invalid or unterminated Python interpolated string",
                ));
            }
            _ => {}
        }
    }
}
