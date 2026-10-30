mod support;
use renpyfmt_core::parse;
use support::assert_invariants;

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
