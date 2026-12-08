mod support;

use renpyfmt_core::syntax::testlang::{ActionClause, ActionKind, Condition, TestStatement, Wait};
use renpyfmt_core::syntax::{Item, StatementKind};
use renpyfmt_core::{format, parse};
use support::assert_invariants;

#[test]
fn formats_nested_testsuites_hooks_and_test_commands() {
    let source = r#"testsuite navigation: # suite
  description "The main menu"
  enabled config.developer
  only False
  xfail False
  parameter (name, count) = [("start", 2)]
  setup:
    run ShowMenu(name)
  before testsuite:
    depth 0
    pass
  before testcase:
    xfail False
    $ visits = 0
  after testcase:
    assert eval (visits > 0) timeout 0.5 xfail False
  after testsuite:
    exit
  teardown:
    run Return()
  testsuite nested:
    testcase full:
      python hide:
        visits += 1
        note = """visit
        this line is part of the string"""
      if screen "main" id "start" focused and not "Busy": # branching
        click button +1 pos (0.25, 0.5) always screen "main" id "start" repeat count timeout 2
      # between branches
      elif label story.local:
        keysym "K_ESCAPE" pos (1, 2) until screen "main"
      else:
        type r"hello" expression name raw
      while not (True or False):
        move pos (0, 0) until "Ready"
        drag button 1 steps 4 id "item" to screen "main" id "target" pos (0.5, 0.5)
        scroll amount -3 screen "main" until not id "target"
        skip fast until label end
        advance repeat 2
        pause 0.1 until True timeout 1
        pause until expression waiting_text
        screenshot f"{name}.png" crop (0, 0, 4, 4) max_pixel_difference 0.1
"#;
    let formatted = assert_invariants(source);
    assert!(formatted.contains("\n    before testcase:\n        xfail False\n"));
    assert!(formatted.contains("\n            # between branches\n"));
    assert!(
        formatted.contains("note = \"\"\"visit\n        this line is part of the string\"\"\"")
    );
}

#[test]
fn keeps_condition_structure_and_selectors_in_the_action_tree() {
    let source = "testcase nav:\n    click screen 'nav' id 'button' until (label start or 'Ready') timeout 5\n";
    let document = parse(source).unwrap();
    let Item::Statement(case) = &document.items[0] else {
        panic!("expected testcase");
    };
    let StatementKind::Test(TestStatement::Case { body, .. }) = &case.kind else {
        panic!("expected testcase kind");
    };
    let Item::Statement(action) = &body[0] else {
        panic!("expected click action");
    };
    let StatementKind::Test(TestStatement::Action {
        kind: ActionKind::Click,
        clauses,
        wait:
            Some(Wait::Until {
                condition: Condition::Group(group),
                timeout: Some(timeout),
            }),
        ..
    }) = &action.kind
    else {
        panic!("expected a click action with selector and grouped until condition");
    };
    let [ActionClause::Selector(selector)] = clauses.as_slice() else {
        panic!("expected click selector");
    };
    assert_eq!(selector.clauses.len(), 2);
    assert!(matches!(group.as_ref(), Condition::Or(_, _)));
    assert_eq!(&source[timeout.clone()], "5");
}

#[test]
fn rejects_malformed_test_blocks_and_actions() {
    for source in [
        "testcase no_body:\n",
        "testcase bad(name):\n    pass\n",
        "testcase dotted.name:\n    pass\n",
        "testsuite dotted.name:\n    pass\n",
        "testsuite bad:\n    click 'only testcases can do this'\n",
        "testsuite bad:\n    before testcase:\n        pass\n    before testcase:\n        pass\n",
        "testcase bad:\n    testcase nested:\n        pass\n",
        "testcase bad:\n    pass\n    enabled True\n",
        "testcase bad:\n    parameter (a, a) = [(1, 2)]\n",
        "testcase bad:\n    else:\n        pass\n",
        "testcase bad:\n    if True:\n        pass\n    pass\n    elif True:\n        pass\n",
        "testcase bad:\n    click 'text' id 'item'\n",
        "testcase bad:\n    click 'text' expression another\n",
        "testcase bad:\n    click until timeout\n",
        "testcase bad:\n    advance:\n        pass\n",
        "testcase bad:\n    drag screen 'a' screen 'b'\n",
        "testcase bad:\n    python in store:\n        pass\n",
        "testcase bad:\n    assert eval (1 +)\n",
    ] {
        assert!(format(source).is_err(), "unexpected acceptance: {source}");
    }
}
