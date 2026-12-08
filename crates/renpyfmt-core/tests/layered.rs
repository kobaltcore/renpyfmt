mod support;

use renpyfmt_core::syntax::layered::{LayerClause, LayeredStatement, PropertyValue, When};
use renpyfmt_core::syntax::{Item, StatementKind};
use renpyfmt_core::{format, parse};
use support::assert_invariants;

#[test]
fn layered_images_preserve_properties_conditions_and_attached_atl() {
    let source = r#"init -2 layeredimage avatar base:
  image_format "avatars/{image}.webp"  # lookup
  at centered,
  at transform:
   alpha 0.9
  always "base"
  attribute off default null
  attribute helmet:
   when visor-1 and not (sad or asleep)
   image:
    "helmet.webp"
    linear .3 alpha .8
  group face auto:
   pos (15, 20)
   attribute smile default
  group multiple:
   attribute glow
  if lighting == "night":
   "night.webp"
  # branch comment
  elif lighting == "dusk":
   at dissolve
   "dusk.webp"
  else:
   image:
    "day.webp"
label start:
  show avatar base
"#;
    let formatted = assert_invariants(source);
    assert!(formatted.contains("\n        image:\n            \"helmet.webp\""));
    assert!(formatted.contains("\n    # branch comment\n    elif"));
    assert!(formatted.contains("\n        at dissolve\n        \"dusk.webp\""));
    assert!(formatted.ends_with("label start:\n    show avatar base\n"));
}

#[test]
fn when_uses_attribute_components_and_preserves_operator_precedence() {
    let document =
        parse("layeredimage test:\n    attribute enabled when mask-1 or hat and not boots\n")
            .expect("layered image must parse");
    let [Item::Statement(image)] = document.items.as_slice() else {
        panic!("expected layered image");
    };
    let StatementKind::Layered(LayeredStatement::Image { body, .. }) = &image.kind else {
        panic!("expected layered image syntax");
    };
    let [Item::Statement(attribute)] = body.as_slice() else {
        panic!("expected an attribute");
    };
    let StatementKind::Layered(LayeredStatement::Attribute { clauses, .. }) = &attribute.kind
    else {
        panic!("expected layered image attribute");
    };
    let [
        LayerClause::Property {
            value: PropertyValue::When(When::Or(left, right)),
            ..
        },
    ] = clauses.as_slice()
    else {
        panic!("expected when disjunction");
    };
    assert!(
        matches!(left.as_ref(), When::Attribute(span) if &document.source[span.clone()] == "mask-1")
    );
    assert!(
        matches!(right.as_ref(), When::And(_, negation) if matches!(negation.as_ref(), When::Not(_)))
    );
}

#[test]
fn layered_images_reject_invalid_properties_and_block_ownership() {
    for source in [
        "layeredimage x:",
        "layeredimage x:\n    unknown_property 1\n",
        "layeredimage x:\n    image_format 'a'\n    image_format 'b'\n",
        "layeredimage x:\n    attribute thing \"a\" \"b\"\n",
        "layeredimage x:\n    attribute thing when red and (blue or)\n",
        "layeredimage x:\n    attribute thing at transform:\n",
        "layeredimage x:\n    attribute thing variant hi:\n        \"img\"\n",
        "layeredimage x:\n    group face variant hi:\n        attribute smile variant lo\n",
        "layeredimage x:\n    group multiple auto\n",
        "layeredimage x:\n    elif ready:\n        \"img\"\n",
        "layeredimage x:\n    if ready:\n        alpha .5\n",
        "layeredimage x:\n    always:\n        pass\n",
    ] {
        assert!(format(source).is_err(), "unexpectedly accepted {source:?}");
    }
}
