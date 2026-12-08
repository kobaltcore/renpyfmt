mod support;
use renpyfmt_core::parse;
use support::assert_invariants;

#[test]
fn inserts_one_blank_line_after_dialogue() {
    let source = concat!(
        "label start:\r\n",
        "  e   'Hello.' # greeting\r\n",
        "  \r\n\r",
        "  # A beat before the reply.\n",
        "  'Narration.'\n",
        "  e \"\"\"A multiline\r\n",
        "literal.\"\"\" with dissolve\r\n",
        "\n",
        "  return\n",
        "label end:\n",
        "  'Fin.'\n\n",
    );
    let expected = concat!(
        "label start:\n",
        "    e 'Hello.'  # greeting\n\n",
        "    # A beat before the reply.\n",
        "    'Narration.'\n\n",
        "    e \"\"\"A multiline\r\n",
        "literal.\"\"\" with dissolve\n\n",
        "    return\n\n",
        "label end:\n",
        "    'Fin.'\n\n",
    );
    assert_eq!(assert_invariants(source), expected);
}

#[test]
fn inserts_one_blank_line_after_menu_captions() {
    let source = concat!(
        "menu:\n",
        "  e   'Pick one.'\n",
        "  'First':\n",
        "    pass\n",
        "menu:\n",
        "  'Pick again.'\n\n\n",
        "  'Second':\n",
        "    pass\n",
    );
    let expected = concat!(
        "menu:\n",
        "    e 'Pick one.'\n\n",
        "    'First':\n",
        "        pass\n",
        "menu:\n",
        "    'Pick again.'\n\n",
        "    'Second':\n",
        "        pass\n",
    );
    assert_eq!(assert_invariants(source), expected);
}

#[test]
fn formats_dialogue_whose_literal_touches_the_speaker_or_attributes() {
    let source = r#"label start:
    extend"Line."
    rachel"Another line."
    speakers["lead"]"From an expression."
    e happy'An image attribute.'
    e @ worried"A temporary attribute."
"#;
    let expected = r#"label start:
    extend "Line."

    rachel "Another line."

    speakers["lead"] "From an expression."

    e happy 'An image attribute.'

    e @ worried "A temporary attribute."

"#;
    assert_eq!(assert_invariants(source), expected);
}

#[test]
fn conditional_branches_and_loops_preserve_conditions_comments_and_ownership() {
    let source = "label start:\n  if ready and (score > 1): # first\n    while running:\n      pass\n  # branch note\n  elif retry:\n    jump .again\n  else: # final\n    return result\nlabel .again:\n  IF platform == 'web':\n    pass\n  ELIF other:\n    pass\n  ELSE:\n    return\n";
    let formatted = assert_invariants(source);
    assert!(formatted.contains("    elif retry:\n"));
    assert!(formatted.contains("    else:  # final\n"));
}

#[test]
fn label_signatures_and_call_syntax_retain_separators_and_source_forms() {
    assert_invariants(
        "label start(a, /, b=2, *, flag=True, **kwargs) hide:\n  call child(1, flag=True) from .return_here\n  call expression target pass (*args, **kwargs) from .again\n  call expression factory(1)\n  jump expression (destination + suffix)\n  jump .local\nlabel .local:\n  return\n",
    );
}

#[test]
fn menus_keep_choice_headers_captions_arguments_and_nested_blocks() {
    let source = "label start:\n  menu named(screen='choice'):\n    # Prompt\n    e \"Choose.\"\n    set seen\n    with dissolve\n    \"First\"(1, enabled=True) if ready: # choice\n      if flag:\n        jump done\n      else:\n        pass\n    \"Second\":\n      return\nlabel done:\n  return\n";
    assert_invariants(source);
    assert_invariants("menu:\n  \"A caption\"\n  \"Choice\":\n    pass\n");
}

#[test]
fn malformed_blocks_and_call_signatures_fail_without_partial_acceptance() {
    for source in [
        "if flag:\npass\n",
        "if flag:\n # only comment\n",
        "else:\n    pass\n",
        "if flag:\n    pass\nelif:\n    pass\n",
        "label bad(*):\n    pass\n",
        "call target(,)",
        "menu:\n    \"Only a caption\"\n",
        "menu:\n    \"Choice\":\n    pass\n",
    ] {
        assert!(parse(source).is_err(), "accepted {source:?}");
    }
}

#[test]
fn extended_dialogue_preserves_attributes_arguments_and_clause_order() {
    for source in [
        "e happy -sad @ blush \"Hello\\nworld\" (pause=2) with dissolve nointeract id greeting\n",
        "Character('Eileen') happy \"Hello\" id first with (fade if ready else dissolve)\n",
        "\"Narrator\" nointeract with dissolve (interact=False)\n",
        "extend \"Continuing.\"\n",
        "e @ \"Temporary marker without attributes\"\n",
        "\"speaker\" \"Hello\"\n",
        "label start:\n  e \"\"\"First paragraph.\n\nSecond paragraph.\"\"\"\n",
    ] {
        assert_invariants(source);
    }
    for source in [
        "e happy @ @ \"Hi\"\n",
        "e \"Hi\" with fade with dissolve\n",
        "e \"Hi\" () ()\n",
        "e \"Hi\" id\n",
        "e - \"Hi\"\n",
        "e \"Hi\" garbage\n",
        "jump expression target if cond else other\n",
        "call expression target if cond else other\n",
        "label annotated(x: int):\n    pass\n",
        "label duplicate(x, x):\n    pass\n",
        "call target() + 1\n",
        "if flag:\n    pass\nELSE:\n    pass\n",
        "if flag:\n    pass\nelse:\n    pass\nelse:\n    pass\n",
    ] {
        assert!(parse(source).is_err(), "accepted {source:?}");
    }
}

#[test]
fn signatures_follow_renpy_names_and_reject_wrapper_injection() {
    for source in [
        "label test(async=1, /, await=2, *, yield=3):\n    pass\n",
        "call test(if=1, await=2)\n",
        "menu(if=1):\n    \"Choice\"(await=2):\n        pass\n",
        "e \"Hello\" (if=1, await=2)\n",
    ] {
        assert_invariants(source);
    }
    for source in [
        "label test() -> int:\n    pass\n",
        "label test(a: int):\n    pass\n",
        "label test(a,a):\n    pass\n",
        "call test(a=1,a=2)\n",
        "call test(a=1,2)\n",
        "call test() or (1)\n",
        "label test(*, **kw):\n    pass\n",
        "label test(a, **kw, b):\n    pass\n",
    ] {
        assert!(parse(source).is_err(), "accepted {source:?}");
    }
}

#[test]
fn monologue_delimiter_scope_and_menu_caption_rules_match_reference() {
    for source in [
        "rpy monologue none\ne \"\"\"First.\n\nSecond.\"\"\" id single\n",
        "rpy monologue single\ne \"\"\"First.\"\"\" id single\n",
        "e r\"\"\"First.\n\nSecond.\"\"\" id raw\n",
        "menu:\n    \"\"\n    e \"Caption\"\n    \"Choice\":\n        pass\n",
        "menu:\n    e \"Caption\"\n    r\"\"\n    \"Choice\":\n        pass\n",
        "e \"\"\"First.\n\nSecond.\"\"\" (id=1)\n",
    ] {
        assert_invariants(source);
    }
    for source in [
        "e \"\"\"First.\n\nSecond.\"\"\" id multi\n",
        "rpy monologue single\ne \"\"\"First.\nSecond.\"\"\" id multi\n",
        "label start:\n    rpy monologue none\n    e \"\"\"First.\n\nSecond.\"\"\" id okay\ne \"\"\"First.\n\nSecond.\"\"\" id invalid\n",
        "menu:\n    e \"\"\"First.\n\nSecond.\"\"\"\n    \"Choice\":\n        pass\n",
        "menu:\n    \"Nonempty\"\n    e \"Caption\"\n    \"Choice\":\n        pass\n",
    ] {
        assert!(parse(source).is_err(), "accepted {source:?}");
    }
}

#[test]
fn menu_speaker_expressions_and_single_literal_choices_follow_reference() {
    for source in [
        "menu:\n    \"speaker\" \"Caption\"\n    \"Choice\":\n        pass\n",
        "menu:\n    speakers[\"eileen\"] happy \"Caption\" nointeract\n    \"Choice\":\n        pass\n",
        "e[\"speaker\"] @ -sad \"Hello\"\n",
    ] {
        assert_invariants(source);
    }
    for source in [
        "menu:\n    \"\"\"Choice\"\"\":\n        pass\n",
        "menu:\n    \"\"\"Caption\"\"\"\n    \"Choice\":\n        pass\n",
        "menu:\n    \"Caption\" nointeract\n    \"Choice\":\n        pass\n",
    ] {
        assert!(parse(source).is_err(), "accepted {source:?}");
    }
}

#[test]
fn nested_label_scope_does_not_escape_its_block_lexer() {
    assert_invariants(
        "if ready:\n    label nested:\n        jump .local\n    label .local:\n        pass\n",
    );
    assert!(parse("if ready:\n    label nested:\n        pass\njump .orphan\n").is_err());
}

#[test]
fn label_and_call_clause_words_can_be_target_names() {
    // Reference name() reserves only as/if/in/return/with/while. Clauses are
    // recognized only after consuming the target, parameters, and arguments.
    for source in [
        "label hide:\n    call from\n    call pass\nlabel from:\n    return\nlabel pass:\n    return\n",
        "label parent.hide:\n    call parent.from from parent.from\nlabel .hide:\n    call .pass pass (if=1) from .from\n",
        "label hide() hide:\n    call expression target pass (if=1) from hide\n",
        "call expression target.from_method()\n",
    ] {
        assert_invariants(source);
    }
}

#[test]
fn dialogue_attributes_follow_image_components_not_python_identifiers() {
    // Unmodified reference image_name_component() accepts BMP nonidentifiers.
    for source in [
        "e € \"Hi\"\n",
        "e happy\u{a0}sad \"Hi\"\n",
        "e side-happy -old @ at-new \"Hi\"\n",
    ] {
        assert_invariants(source);
    }
    assert!(parse("e 😺 \"Hi\"\n").is_err());
}

#[test]
fn whitespace_caption_is_nonempty_after_reference_string_decoding() {
    for literal in ["\" \"", "\"\n\"", "r\" \"", "\"\\n\""] {
        let source =
            format!("menu:\n    {literal}\n    e \"Caption\"\n    \"Choice\":\n        pass\n");
        assert!(parse(&source).is_err(), "accepted {source:?}");
    }
    assert_invariants("menu:\n    \"\"\n    e \"Caption\"\n    \"Choice\":\n        pass\n");
}
