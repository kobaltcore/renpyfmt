mod support;

use renpyfmt_core::format;
use support::assert_invariants;

#[test]
fn display_statements_preserve_source_constructs_and_clause_order() {
    let source = concat!(
        "label start:\n",
        "  scene\n",
        "  scene   onlayer master\n",
        "  show  eileen happy   at left, Move((0, 0), (1, 1)) as e onlayer master zorder 3 behind a,b with dissolve # same statement\n",
        "  show image  \"bg room.png\"\n",
        "  hide expression  actors[index] with None\n",
        "  with   None  # must survive\n",
        "  show layer master at reset, camera_pan(1.5)\n",
        "  camera\n",
        "  camera screens at reset\n",
        "  image bg room =  Image(\"foo.png\", xalign=.5)\n",
    );
    let formatted = assert_invariants(source);
    assert!(formatted.contains("    with None  # must survive\n"));
    assert!(formatted.contains("behind a, b with dissolve  # same statement"));
    assert!(formatted.contains("image bg room = Image(\"foo.png\", xalign=.5)"));
}

#[test]
fn audio_window_voice_pause_and_nvl_cover_registered_variants() {
    let statements = [
        "play music [\"one.ogg\", \"two.ogg\"] fadein 1.0 fadeout .5 loop if_changed volume 0.3 channel channel_name",
        "play sound filename noloop volume gain * 0.5",
        "play ambience get_track() fadein 2 channel 'alternate' loop noloop",
        "queue music track fadein 1.0 volume .25 channel 'other' noloop",
        "queue sound [track] loop",
        "queue ambience 'forest.ogg'",
        "stop music fadeout 2 channel 'music'",
        "stop sound",
        "stop ambience fadeout .5",
        "voice 'line.ogg'",
        "voice sustain",
        "pause",
        "pause 1.5",
        "pause (1 if flag else 2)",
        "window show dissolve",
        "window hide",
        "window auto",
        "window auto False",
        "window auto show dissolve",
        "window auto hide",
        "nvl clear",
        "nvl show dissolve",
        "nvl hide",
    ];
    for statement in statements {
        assert_invariants(&format!("label start:\n  {statement} # trailing\n"));
    }
}

#[test]
fn screen_invocations_preserve_expression_pass_and_python_arguments() {
    for statement in [
        "show screen inventory(items, selected=2, *extra, **options) nopredict onlayer screens zorder 5 as inventory_tag with dissolve",
        "call screen expression target pass (items, action=Return(1)) with None",
        "show screen expression choose_screen()",
        "hide screen inventory with dissolve onlayer screens",
        "hide screen expression target onlayer screens",
    ] {
        assert_invariants(&format!("label start:\n  {statement}\n"));
    }
}

#[test]
fn malformed_media_and_deferred_atl_are_rejected() {
    for source in [
        "show\n",
        "hide\n",
        "scene onlayer\n",
        "show eileen at\n",
        "show eileen at left at right\n",
        "show eileen as e as other\n",
        "show eileen zorder 1 zorder 2\n",
        "show eileen behind a behind b\n",
        "show eileen onlayer master onlayer screens\n",
        "with\n",
        "show layer\n",
        "camera master nonsense\n",
        "play music\n",
        "queue music track fadeout 1\n",
        "stop music loop\n",
        "voice sustain unexpected\n",
        "pause 1 if flag else 2\n",
        "window unknown\n",
        "nvl clear dissolve\n",
        "nvl unknown\n",
        "show screen inventory(thing=)\n",
        "hide screen inventory()\n",
        "show screen inventory unknown\n",
        "image -invalid name = thing\n",
        "image bg =\n",
        "show eileen:\n    xalign .5\n",
        "camera:\n    xalign .5\n",
        "image bg:\n    xalign .5\n",
    ] {
        assert!(format(source).is_err(), "accepted {source:?}");
    }
}

#[test]
fn expression_lists_and_image_names_keep_multiline_and_non_identifier_components() {
    assert_invariants(concat!(
        "label start:\n",
        "   show bg-room 123 at (\n",
        "        transform(\"a\"), # expression comment\n",
        "        other,\n",
        "    ), reset, with dissolve\n",
        "   show bg (variant)\n",
        "   show expression assets[\"background\"] onlayer master\n",
    ));
}

#[test]
fn reference_image_components_and_decimal_simple_expression_boundaries() {
    // lexer.py:image_name_component checks the complete component against
    // keywords; lexer.py:float permits decimal/scientific syntax only.
    for source in [
        "show at-left onlayer master\n",
        "show as-alias at left\n",
        "image at-left = Image('left.png')\n",
        "pause -1.25e-3\n",
        "pause 1e3\n",
        "pause inf\n",
        "pause nan\n",
        "with (.5 + 0x20)\n",
        "pause (0x20)\n",
        "pause (1j)\n",
        "pause (1_000)\n",
        "show screen inventory(if=1, await=2)\n",
        "call screen expression target pass (if=1)\n",
    ] {
        assert_invariants(source);
    }
    for source in ["pause 0x20\n", "pause 1j\n", "with 1_000\n", "pause 1e\n"] {
        assert!(format(source).is_err(), "accepted {source:?}");
    }
}
