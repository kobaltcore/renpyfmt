mod support;

use renpyfmt_core::syntax::screen::{ScreenBranch, ScreenProperty, ScreenStatement};
use renpyfmt_core::syntax::{Item, StatementKind};
use renpyfmt_core::{format, parse};
use support::assert_invariants;

#[test]
fn parses_screen_properties_layout_and_interleaved_languages() {
    let source = r##"screen +02 example(who=None) modal True: # main
  "A screen docstring."
  tag example
  default count = 0
  python:
     text = '''keep
  this indentation'''
  frame:
    xalign 0.5 yalign 0.8
    has vbox:
      style_prefix "example"
    # These siblings in the source are part of the vbox layout.
    spacing 12
    text who:
      if who:
        textalign 0.5
      else:
        textalign 1.0
    add "picture" at base at transform:
      alpha 0.0
      linear 0.25 alpha 1.0
  textbutton "Continue" action Return():
    text_selected_hover_color "#ffeeaa"
    at transform:
      xoffset 1
    as button_widget
"##;
    let output = assert_invariants(source);
    assert!(output.contains("\n        has vbox:\n            style_prefix \"example\"\n"));
    assert!(output.contains("\n        spacing 12\n        text who:\n"));
    assert!(output.contains("'''keep\n  this indentation'''"));
    assert!(output.contains("linear 0.25 alpha 1.0"));

    let parsed = parse(source).unwrap();
    let Item::Statement(definition) = &parsed.items[0] else {
        panic!("expected screen definition");
    };
    let StatementKind::Screen(ScreenStatement::Definition {
        version,
        name,
        parameters,
        properties,
        body,
    }) = &definition.kind
    else {
        panic!("expected typed definition");
    };
    assert_eq!(&source[version.clone().unwrap()], "+02");
    assert_eq!(&source[name.clone()], "example");
    assert_eq!(&source[parameters.clone().unwrap()], "(who=None)");
    assert_eq!(properties.len(), 1);
    let Item::Statement(button) = body.last().unwrap() else {
        panic!("expected displayable");
    };
    let StatementKind::Screen(ScreenStatement::Displayable(button)) = &button.kind else {
        panic!("expected typed displayable");
    };
    let Item::Statement(transform) = &button.body.as_ref().unwrap()[1] else {
        panic!("expected transformation property");
    };
    let StatementKind::Screen(ScreenStatement::Transform { properties, body }) = &transform.kind
    else {
        panic!("expected nested ATL");
    };
    assert_eq!(properties, &[ScreenProperty::Atl]);
    assert!(
        matches!(&body[0], Item::Statement(command) if matches!(command.kind, StatementKind::Atl(_)))
    );
}

#[test]
fn preserves_loop_index_use_targets_and_conditional_scopes() {
    let source = r#"screen display(entries, target):
  for (key, (name, value)) index key in entries.items():
    if key == 0:
      continue
    elif key == 1:
      use expression target pass(name, value=value) id key as child:
        style_prefix "primary"
        transclude
    else:
      break
  showif entries:
    text "Present"
  else:
    pass
"#;
    assert_invariants(source);
    let parsed = parse(source).unwrap();
    let Item::Statement(screen) = &parsed.items[0] else {
        panic!("expected screen");
    };
    let StatementKind::Screen(ScreenStatement::Definition { body, .. }) = &screen.kind else {
        panic!("expected typed screen");
    };
    let Item::Statement(loop_statement) = &body[0] else {
        panic!("expected screen loop");
    };
    let StatementKind::Screen(ScreenStatement::For {
        pattern,
        index,
        iterable,
        body,
    }) = &loop_statement.kind
    else {
        panic!("expected typed loop");
    };
    assert_eq!(&source[pattern.clone()], "(key, (name, value))");
    assert_eq!(&source[index.clone().unwrap()], "key");
    assert_eq!(&source[iterable.clone()], "entries.items()");
    assert!(
        matches!(&body[1], Item::Statement(statement) if matches!(statement.kind, StatementKind::Screen(ScreenStatement::Conditional { branch: ScreenBranch::Elif, .. })))
    );
}

#[test]
fn rejects_invalid_structure_and_unknown_extensions() {
    for (source, reason) in [
        (
            "screen missing:\nlabel next:\n    pass\n",
            "empty definition",
        ),
        ("screen 3 future:\n    pass\n", "unsupported version"),
        ("screen test:\n    break\n", "break outside loop"),
        (
            "screen test:\n    for item in values:\n        vbox:\n            break\n",
            "break inside displayable",
        ),
        (
            "screen test:\n    elif True:\n        pass\n",
            "orphan branch",
        ),
        (
            "screen test:\n    text \"hello\":\n        hbox\n",
            "child of leaf",
        ),
        (
            "screen test:\n    text \"hello\" color \"#ff0\":\n        color \"#f0f\"\n",
            "duplicate property",
        ),
        (
            "screen test:\n    vbox:\n        has hbox\n",
            "has inside multi-child container",
        ),
        (
            "screen test:\n    frame:\n        text \"hello\"\n        has vbox\n",
            "has after child",
        ),
        (
            "screen test:\n    frame:\n        if condition:\n            text \"hello\"\n        has vbox\n",
            "has after conditional child",
        ),
        (
            "screen test:\n    add \"image\":\n        at transform:\n            pass\n        at other\n",
            "at property after ATL",
        ),
        ("screen test:\n    grid 2\n", "missing positional"),
        (
            "screen test:\n    custom_displayable \"hello\"\n",
            "project extension",
        ),
    ] {
        assert!(format(source).is_err(), "accepted {reason}: {source}");
    }
}
