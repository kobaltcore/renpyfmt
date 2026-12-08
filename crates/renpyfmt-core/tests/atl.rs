mod support;

use renpyfmt_core::syntax::atl::{AtlClause, AtlCommand, AtlStatement, Warper};
use renpyfmt_core::syntax::media::MediaStatement;
use renpyfmt_core::syntax::{Item, StatementKind};
use renpyfmt_core::{format, parse};
use support::assert_invariants;

#[test]
fn transforms_preserve_interpolation_splines_and_atl_blocks() {
    let source = r#"transform +10 store.motion(delay=.5, /, *, opacity=1.0):
  # The animation uses an explicit warper function.
  animation
  warp callback delay: # A multiline interpolation.
    alpha opacity
    xpos 0 knot 12 knot 6
    u_amount 0.5
  easein_quad .75 clockwise circles 2 alpha .8
  parallel:
    choice 0.25:
      contains child
    choice:
      contains:
        "sprite.png" with Dissolve(.4)
      block:
        hold pass position
        repeat
  on show, replace,:
    event end
  function prepare
  instant 0, pause 1, time 3, repeat 2,
"#;
    let formatted = assert_invariants(source);
    assert!(formatted.contains("    warp callback delay:  # A multiline interpolation."));
    assert!(formatted.contains("        xpos 0 knot 12 knot 6"));
    let document = parse(source).unwrap();
    let Item::Statement(statement) = &document.items[0] else {
        panic!("expected transform statement");
    };
    let StatementKind::Atl(AtlStatement::Transform {
        name,
        priority,
        body,
        ..
    }) = &statement.kind
    else {
        panic!("expected named transform");
    };
    assert_eq!(&source[name.clone()], "store.motion");
    assert_eq!(&source[priority.clone().unwrap()], "+10");
    let Item::Statement(interpolation) = &body[2] else {
        panic!("expected interpolation");
    };
    let StatementKind::Atl(AtlStatement::Commands {
        commands,
        body: Some(lines),
    }) = &interpolation.kind
    else {
        panic!("expected interpolation block");
    };
    assert!(matches!(
        commands.as_slice(),
        [AtlCommand::Interpolate {
            warper: Some(Warper::Function { .. }),
            ..
        }]
    ));
    let Item::Statement(line) = &lines[1] else {
        panic!("expected spline property");
    };
    let StatementKind::Atl(AtlStatement::InterpolationLine(clauses)) = &line.kind else {
        panic!("expected interpolation line");
    };
    assert!(matches!(clauses.as_slice(), [AtlClause::Property { knots, .. }] if knots.len() == 2));
}

#[test]
fn media_attachments_keep_their_script_headers_and_following_statements() {
    let source = r#"init image sparkle red:
  "sparkle.png"
init transform idle():
  pass
label demo:
  scene bg room with dissolve:
    alpha 0
    linear 1 alpha 1
  show expression Text("Hi") as title at center onlayer overlay:
    ypos 100
  show layer master at center:
    zoom 1.1
  camera:
    zpos -20
  camera overlay at center:
    xoffset 30
  "done"
"#;
    let formatted = assert_invariants(source);
    assert!(formatted.contains("    camera:\n        zpos -20"));
    assert!(formatted.contains("    \"done\""));
    let document = parse(&formatted).unwrap();
    let Item::Statement(label) = &document.items[2] else {
        panic!("expected label");
    };
    let StatementKind::Label { body, .. } = &label.kind else {
        panic!("expected label");
    };
    let Item::Statement(scene) = &body[0] else {
        panic!("expected scene");
    };
    assert!(matches!(
        scene.kind,
        StatementKind::Atl(AtlStatement::Display {
            header: MediaStatement::Display {
                transition: Some(_),
                ..
            },
            ..
        })
    ));
}

#[test]
fn malformed_atl_rejects_before_formatting() {
    for input in [
        "transform bad:\n",
        "transform bad(*args):\n    pass\n",
        "transform bad(**kwargs):\n    pass\n",
        "transform bad(*, missing):\n    pass\n",
        "transform bad:\n    unknown_property 1\n",
        "transform bad:\n    linear:\n        alpha 1\n",
        "transform bad:\n    time\n",
        "transform bad:\n    contains child:\n        pass\n",
        "transform bad:\n    function callback extra\n",
        "transform bad:\n    linear 1:\n        xpos 1\n            alpha 1\n",
        "transform bad:\n    orientation (0, 0, 0) knot (1, 1, 1)\n",
        "scene onlayer master:\n    pass\n",
        "show screen dialogue:\n    pass\n",
        "hide sprite:\n    pass\n",
        "init show sprite with fade:\n    pass\n",
    ] {
        assert!(format(input).is_err(), "accepted malformed ATL: {input}");
    }
}
