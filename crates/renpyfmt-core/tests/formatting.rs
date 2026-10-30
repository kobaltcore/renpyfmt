use renpyfmt_core::format;

#[test]
fn formats_a_complete_basic_story_without_rewriting_content() {
    let source = concat!(
        "# Cast\n",
        "define   e=Character( 'Eileen', color = '#fff' )   # keep this\n",
        "default __counter=0\n",
        "\n\n",
        "# Entry point\n",
        "label   start : # entry\n",
        "  e   'Hello\\n[__counter], \\'friend\\'.'   # dialogue\n",
        "  \"Narration with {i}markup{/i}.\"\n",
        "  jump   .finish\n",
        "\n\n",
        "label .finish:\n",
        "        return   1 +  2\n",
    );
    let expected = concat!(
        "# Cast\n",
        "define e = Character( 'Eileen', color = '#fff' )  # keep this\n",
        "default __counter = 0\n",
        "\n",
        "# Entry point\n",
        "label start:  # entry\n",
        "    e 'Hello\\n[__counter], \\'friend\\'.'  # dialogue\n",
        "    \"Narration with {i}markup{/i}.\"\n",
        "    jump .finish\n",
        "\n",
        "label .finish:\n",
        "    return 1 +  2\n",
    );
    assert_eq!(format(source).unwrap(), expected);
    assert_eq!(format(expected).unwrap(), expected);
}

#[test]
fn preserves_raw_and_multiline_dialogue_literal_bytes() {
    let source = concat!(
        "label start:\n",
        "  e r\"\\n \\\\ [name] {b}raw{/b}\"\n",
        "  '''First line  \n",
        "      literal indentation and trailing spaces  \n",
        "\n",
        "    Last line'''\n",
        "  pass\n",
    );
    let formatted = format(source).unwrap();
    assert!(formatted.contains("e r\"\\n \\\\ [name] {b}raw{/b}\""));
    assert!(formatted.contains(concat!(
        "'''First line  \n",
        "      literal indentation and trailing spaces  \n",
        "\n",
        "    Last line'''",
    )));
    assert_eq!(format(&formatted).unwrap(), formatted);
}

#[test]
fn keeps_multiline_python_expressions_and_their_comments_intact() {
    let expression = concat!(
        "(\n",
        "    1, # first\n",
        "    {'quoted': '# not a comment'}, # second\n",
        ")",
    );
    let source = format!("define   choices={expression} # declaration\n");
    let expected = format!("define choices = {expression}  # declaration\n");
    assert_eq!(format(&source).unwrap(), expected);
    assert_eq!(format(&expected).unwrap(), expected);
}

#[test]
fn preserves_comment_order_and_block_ownership() {
    let source = concat!(
        "# file header\n",
        "label start: # header\n",
        "  # before dialogue\n",
        "  \"# not a comment\" # after dialogue\n",
        "  # block footer\n",
        "# next label\n",
        "label end:\n",
        "  pass # done\n",
        "# file footer\n",
    );
    let expected = concat!(
        "# file header\n",
        "label start:  # header\n",
        "    # before dialogue\n",
        "    \"# not a comment\"  # after dialogue\n",
        "    # block footer\n",
        "\n",
        "# next label\n",
        "label end:\n",
        "    pass  # done\n",
        "\n",
        "# file footer\n",
    );
    assert_eq!(format(source).unwrap(), expected);
    assert_eq!(format(expected).unwrap(), expected);
}

#[test]
fn normalizes_external_line_endings_without_rewriting_literal_line_endings() {
    let source = "label start:\r\n  \"\"\"first\r\n  second\"\"\"\r\n  return\r\n\r\n";
    let expected = "label start:\n    \"\"\"first\r\n  second\"\"\"\n    return\n";
    assert_eq!(format(source).unwrap(), expected);
    assert_eq!(format(expected).unwrap(), expected);
}

#[test]
fn empty_and_comment_only_sources_have_stable_output() {
    assert_eq!(format("\n  \n").unwrap(), "");
    let expected = "# header\n# footer\n";
    assert_eq!(format("\n# header  \n\n# footer\n\n").unwrap(), expected);
    assert_eq!(format(expected).unwrap(), expected);
}

#[test]
fn unsupported_syntax_is_an_error_instead_of_partial_output() {
    for source in [
        "label start:\n    \"Valid first statement\"\n    with None\n",
        "label start(*, flag=True):\n    pass\n",
        "screen test():\n    text \"Hello\"\n",
        "label start:\n    if ready:\n        pass\n",
        "label start:\n    custom statement\n",
        "label start:\n    e happy \"Attributes are not in this MVP\"\n",
    ] {
        assert!(format(source).is_err(), "unexpectedly accepted {source:?}");
    }
}

#[test]
fn malformed_statements_and_unsupported_variants_reject_safely() {
    for source in [
        "\tpass\n",
        "define values = [1, 2)\n",
        "define values = [1, 2\n",
        "  pass\n",
        "label start\n",
        "jump expression target\n",
        "pass trailing\n",
        "define\n",
        "define store. = 1\n",
        "define value[0] = 1\n",
        "default value += 1\n",
        "define value == 1\n",
        "define value + = 1\n",
        "define value =\n",
        "label .local:\n    pass\n",
        "label start:\n    F\"unsupported dialogue prefix\"\n",
        "label start:\n    e\"missing space\"\n",
        "label start:\n    return 1 +\n",
    ] {
        assert!(format(source).is_err(), "unexpectedly accepted {source:?}");
    }
}
