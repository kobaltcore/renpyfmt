mod support;

use support::assert_invariants;

#[test]
fn preserves_syntax_content_across_whitespace_and_literal_variations() {
    for indent in [" ", "  ", "        "] {
        for newline in ["\n", "\r\n"] {
            for literal in [
                r#""Hello\nworld""#,
                r#"'A \'quote\' and \\ backslash'"#,
                r#"r"[name] {b}raw{/b} \n \\""#,
                "\"こんにちは 🌍 [__name]\"",
                "\"\"\"first\n    second  \n\"\"\"",
            ] {
                for expression in [
                    "Character( 'Eileen', color = '#abc' )",
                    "{'a': [1,  2], 'b': '# literal'}",
                    "(\n  1, # first\n  2, # second\n)",
                ] {
                    let source = format!(
                        "# header{newline}define   __character={expression} # declaration{newline}\
                         label  start :{newline}{indent}# scene{newline}\
                         {indent}__character   {literal} # dialogue{newline}\
                         {indent}jump .next{newline}label .next:{newline}\
                         {indent}return   [1,  2]{newline}# footer{newline}"
                    );
                    assert_invariants(&source);
                }
            }
        }
    }
}

#[test]
fn keeps_adjacent_empty_labels_and_comments_in_the_same_blocks() {
    for source in [
        "label first:\nlabel second:\n    pass\n",
        "# first\nlabel first:\n# second\nlabel second:\n",
        "label first:\n    # block comment only\nlabel second:\n    return\n",
        "label first:\n    label nested:\n        pass\n    return\n",
    ] {
        assert_invariants(source);
    }
}

#[test]
fn preserves_explicit_continuations_and_qualified_names() {
    assert_invariants(concat!(
        "\u{feff}define store.person = Character(\"Eileen\")\n",
        "default store.ready = 1 + \\\n",
        "    2\n",
        "define store.choices += [1,  2]\n",
        "define store.flags |= {'ready'}\n",
        "label start:\n",
        "  jump start.finish\n",
        "label .finish:\n",
        "  return\n",
    ));
}
