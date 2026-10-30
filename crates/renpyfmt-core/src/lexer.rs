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
            ' ' | '\x0c' => {
                pos += 1;
                while matches!(bytes.get(pos), Some(b' ' | b'\x0c')) {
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
                    "r" | "u"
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
                    pos = string_end(source, pos)?;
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
    ch.is_ascii_alphabetic() || ch == '_' || ('\u{a0}'..='\u{fffd}').contains(&ch)
}
pub(crate) fn is_word_continue(ch: char) -> bool {
    is_word_start(ch) || ch.is_ascii_digit()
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
