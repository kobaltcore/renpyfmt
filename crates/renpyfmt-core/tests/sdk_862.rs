mod support;

use renpyfmt_core::parse;
use support::assert_invariants;

#[test]
fn test_actions_keep_expression_operands_and_nested_for_blocks() {
    assert_invariants(
        r#"testcase navigation:
  for key, value in items:
    if eval (not value):
      continue
    click text value raw button (key + 1)
    drag button btn steps count pos (0, 0) to pos (1, 1)
    keysym keybinding
    scroll amount wheel
    type typed_value
    assert label ("story." + destination)
    break
"#,
    );
    assert!(parse("testcase navigation:\n    for key, in items:\n        pass\n").is_err());
}

#[test]
fn script_integer_fields_keep_the_sdks_unicode_decimal_spelling() {
    assert_invariants("init -٢:\n  screen +０٢ test:\n    pass\n");
    assert!(parse("screen ٣ test:\n    pass\n").is_err());
}

#[test]
fn layered_images_allow_one_nested_conditional_in_place_of_a_displayable() {
    assert_invariants(
        r#"layeredimage sky:
  if is_day:
    at Transform()
    if morning:
      "sunrise"
    elif evening:
      "sunset"
    else:
      image:
        "noon"
        alpha .8
  else:
    "night"
"#,
    );
    for contents in [
        "        'sunrise'\n        if morning:\n            'noon'",
        "        if morning:\n            'sunrise'\n        'noon'",
        "        elif morning:\n            'sunrise'",
    ] {
        let source = format!("layeredimage sky:\n    if is_day:\n{contents}\n");
        assert!(parse(&source).is_err(), "accepted {source}");
    }
}

#[test]
fn atl_texture_properties_and_the_ime_container_use_builtin_grammar() {
    assert_invariants(
        r#"transform textures:
  gl_texture_scaling_tex0 (1.0, 1.0)
  gl_texture_wrap_map ("repeat", "repeat")
  gl_texture_scaling_map (0.5, 0.5)
screen candidates():
  _ime_candidates_placer:
    add "candidate" gl_texture_scaling_tex1 (1.0, 1.0)
"#,
    );
}

#[test]
fn translation_strings_require_python_string_literals() {
    assert_invariants(
        r#"translate english strings:
  old ("The " "first line")
  new r"literal spellings"
  old ""
"#,
    );
    for value in ["2", "b'bytes'", "'a' + 'b'", "f'{name}'", "character_name"] {
        let source = format!("translate english strings:\n    old 'hello'\n    new {value}\n");
        assert!(parse(&source).is_err(), "accepted {source}");
    }
}

#[test]
fn sdk_python_validation_preserves_source_and_joins_multiline_expressions() {
    assert_invariants(
        r#"define mask = 0755
define value = `flags`
define different = a <> b
label start(value=1 + # defaults use Python implicit line joining
    2):
  $ print "legacy print"
  call next(value=1 + # so do arguments
      2)
python:
  raise ValueError, "legacy raise"
python hide:
  return 7
"#,
    );

    for source in [
        "define t_string = t'Hello {name}'\n",
        "python:\n    type Alias[T = int] = list[T]\n",
        "$ return 7\n",
        "python:\n    while True:\n        def inner():\n            break\n",
        "$ continue\n",
    ] {
        assert!(parse(source).is_err(), "accepted {source}");
    }
}
