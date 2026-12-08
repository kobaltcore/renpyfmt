use renpyfmt_core::{
    parse,
    syntax::{Item, StatementKind, TokenKind},
};

#[test]
fn lossless_tokens_cover_every_byte() {
    let source = "\u{feff}# heading\r\ndefine 名 = (\r\n    1, # first\r\n    r'raw\\n',\r\n) # tail\r\nlabel start:\r\n  e \"hello\\nworld\" # greeting\r\n";
    let document = parse(source).unwrap();
    let mut end = 0;
    for token in &document.tokens {
        assert_eq!(token.span.start, end);
        end = token.span.end;
    }
    assert_eq!(end, source.len());
    let reconstructed: String = document
        .tokens
        .iter()
        .map(|token| &source[token.span.clone()])
        .collect();
    assert_eq!(reconstructed, source);
    assert!(
        document
            .tokens
            .iter()
            .any(|token| token.kind == TokenKind::Comment)
    );
}

#[test]
fn literal_spelling_and_python_fragments_stay_opaque() {
    let source = "define __counter = (\n  1, # first\n  2, # second\n) # end\nlabel start:\n  e r'\\n' # dialogue\n  return (1 +\n    2)\n";
    let document = parse(source).unwrap();
    let Item::Statement(declaration) = &document.items[0] else {
        panic!()
    };
    let StatementKind::Init(renpyfmt_core::syntax::init::InitStatement::Declaration {
        target,
        expression,
        ..
    }) = &declaration.kind
    else {
        panic!()
    };
    assert_eq!(&source[target.clone()], "__counter");
    assert_eq!(
        &source[expression.clone()],
        "(\n  1, # first\n  2, # second\n)"
    );
    assert_eq!(
        &source[declaration.trailing_comment.as_ref().unwrap().span.clone()],
        "# end"
    );
}

#[test]
fn supports_reference_label_names_and_empty_blocks() {
    for source in [
        "label start:\n",
        "label start:\n  # comment only\n",
        "label start:\nlabel .next:\n  jump .next\n",
        "label start.next:\n  jump start.next\n",
    ] {
        parse(source).unwrap();
    }
    for source in [
        "label .orphan:\n",
        "jump .orphan\n",
        "label a.b.c:\n",
        "label if:\n",
        "jump return\n",
    ] {
        assert!(parse(source).is_err(), "accepted {source:?}");
    }
}

#[test]
fn rejects_invalid_and_unsupported_inputs() {
    for source in [
        "define x = @\n",
        "return 1 +\n",
        "define x = [1, 2\n",
        "define x = (1]\n",
        "define x =\n",
        "default x += 2\n",
        "pass extra\n",
        "screen test():\n    text\n",
        "    pass\n",
        "label start:\n  pass\n    pass\n",
        "\tpass\n",
        "\"unterminated\n",
        "f\"unsupported dialogue\"\n",
        "custom thing:\n    pass\n",
    ] {
        assert!(parse(source).is_err(), "accepted {source:?}");
    }
}

#[test]
fn comments_are_owned_by_their_enclosing_label() {
    let source = "# intro\nlabel first:\n  # body\n  pass # inline\n  # final body\n# between\nlabel second:\n  pass\n";
    let document = parse(source).unwrap();
    let Item::Statement(first) = &document.items[1] else {
        panic!()
    };
    let StatementKind::Label { body, .. } = &first.kind else {
        panic!()
    };
    assert_eq!(body.len(), 3);
    assert!(matches!(body[0], Item::Comment(_)));
    assert!(matches!(body[2], Item::Comment(_)));
    assert!(matches!(document.items[2], Item::Comment(_)));
}

#[test]
fn reports_unicode_character_location() {
    let error = parse("# naïve\nlabel start:\n  return 名 +\n").unwrap_err();
    assert_eq!(error.line, 3);
    assert!(error.column >= 10);
}

#[test]
fn rejects_ascii_controls_outside_opaque_source_regions() {
    for source in [
        "\x0cpass\n",
        "define\x0cx = 1\n",
        "pass\x00\n",
        "\x7fpass\n",
    ] {
        assert!(parse(source).is_err(), "accepted {source:?}");
    }
    // Literal contents and comment spelling remain opaque and lossless.
    parse("# comment\x0c\n\"literal\x0c\"\n").unwrap();
}

#[test]
fn python_interpolated_strings_keep_their_complete_source_ranges() {
    for source in [
        "define x = f\"{\"#\"}\"\n",
        "define x = f\"{\"[\"}\"\n",
        "define x = f\"{\"}\"}\"\n",
        "define x = f\"{f\"{\"#\"}\"}\"\n",
        "define x = f\"\"\"{\n    \"#\" # expression comment\n}\"\"\"\n",
        "return rf\"{\"\\n\"}\"\n",
    ] {
        let document = parse(source).unwrap();
        assert_eq!(
            document
                .tokens
                .iter()
                .filter(|token| token.kind == TokenKind::String)
                .count(),
            1
        );
        assert_eq!(renpyfmt_core::format(source).unwrap(), source);
    }
    for source in ["define x = f\"{\n", "return f\"{1\"\n"] {
        assert!(parse(source).is_err());
    }
}

#[test]
fn identifiers_follow_python_unicode_identifier_rules() {
    for name in ["€", "\u{a0}", "©", "🙂", "x€", "1name"] {
        for source in [
            format!("label {name}:\n"),
            format!("define {name} = 1\n"),
            format!("{name} \"Hello\"\n"),
        ] {
            // Ren'Py permits an integer priority directly adjacent to the
            // declaration name (`define 1name` means priority 1, name `name`).
            // In dialogue, float() consumes 1 and name becomes an image
            // attribute: `1name "Hello"` is speaker 1, attribute name.
            if name == "1name"
                && (source.starts_with("define ") || source.ends_with(" \"Hello\"\n"))
            {
                parse(&source).unwrap();
            } else {
                assert!(parse(&source).is_err(), "accepted {source:?}");
            }
        }
    }
    for name in ["𐐀name", "名前", "a\u{301}", "__private", "_alone"] {
        for source in [
            format!("label {name}:\n"),
            format!("define {name} = 1\n"),
            format!("{name} \"Hello\"\n\n"),
        ] {
            parse(&source).unwrap();
            assert_eq!(renpyfmt_core::format(&source).unwrap(), source);
        }
    }
    // Declaration word() accepts Ren'Py keywords; label/speaker name() does not.
    parse("define with = 1\n").unwrap();
    assert!(parse("label with:\n").is_err());
}

#[test]
fn diagnostic_locations_handle_cr_lf_and_crlf() {
    for newline in ["\n", "\r", "\r\n"] {
        let error = parse(&format!("label start:{newline}  return 名 +{newline}")).unwrap_err();
        assert_eq!(error.line, 2, "{newline:?}: {error}");
        assert_eq!(error.column, 13, "{newline:?}: {error}");
    }
}
