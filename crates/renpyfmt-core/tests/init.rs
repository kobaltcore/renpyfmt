mod support;

use renpyfmt_core::{format, parse};
use support::assert_invariants;

#[test]
fn declarations_preserve_priorities_store_targets_and_index_operators() {
    let source = "define   -10  persistent.name[\"key\"] += (1 + 2) # note\ndefault +20 persistent.ready=True\ninit offset = -3\n";
    let output = assert_invariants(source);
    assert!(output.contains("define -10 persistent.name[\"key\"] += (1 + 2)  # note"));
    assert!(output.contains("default +20 persistent.ready = True"));
    assert_invariants("define matrix[1, 3] = 5\n");
}

#[test]
fn explicit_init_wrappers_and_labels_remain_explicit() {
    let source = "init -5:\n  define x = 1\n  python hide in config.store:\n    value = 2\ninit 10 python early:\n  values = [1, 2]\ninit label setup(x=1, *, mode=True) hide:\n  pass\ninit 20 image beach = \"beach.png\" # asset\n";
    let output = assert_invariants(source);
    assert!(output.contains("init 10 python early:"));
    assert!(output.contains("init label setup(x=1, *, mode=True) hide:"));
    assert!(output.contains("init 20 image beach = \"beach.png\"  # asset"));
    assert_invariants("init 10 init -20 python:\n  value = 1\n");
}

#[test]
fn python_suites_preserve_literal_values_comments_and_continuations() {
    for newline in ["\n", "\r\n", "\r"] {
        let source = format!(
            "label start:{newline}  python hide in state:{newline}    # python comment{newline}    message = \"\"\"First{newline}      literal indentation{newline}    \"\"\"{newline}    values = ({newline}        1, # retained{newline}        2,{newline}    ){newline}    if values:{newline}      value = f\"{{\"#\"}}\"{newline}  $ count += 1 # inline{newline}  return{newline}"
        );
        let formatted = assert_invariants(&source);
        assert!(formatted.contains(&format!(
            "\"\"\"First{newline}      literal indentation{newline}    \"\"\""
        )));
        assert!(formatted.contains("# retained"));
        assert!(formatted.contains("$ count += 1  # inline"));
    }
}

#[test]
fn styles_validate_property_metadata_and_preserve_clause_order() {
    let source = "style menu_button is button clear take base del hover_color variant \"small\" xalign 0.5:\n  # body\n  hover_background None selected_hover_color \"#fff\"\n  properties {\"size\": 20}\ntranslate japanese style menu_button:\n  font \"jp.ttf\" # font\n";
    assert_invariants(source);
    assert_invariants(
        "style bare\nstyle inline size 20 # inline\nstyle block:\n  size 20\n# next\nlabel next:\n  pass\n",
    );
}

#[test]
fn translation_blocks_and_string_pairs_retain_source_forms() {
    let source = "translate german 123abc:\n  e \"Hello\"\ntranslate german strings:\n  # translator note\n  old \"Hello\" # source\n  new \"Hallo\" # translation\ntranslate None python early hide in translations:\n  language = \"German\"\nrpy python 3, unicode_literals\nrpy monologue single\n";
    assert_invariants(source);
}

#[test]
fn invalid_python_styles_and_translations_reject_before_output() {
    for source in [
        "python:\n  value =\n",
        "python early early:\n  pass\n",
        "python in:\n  pass\n",
        "$ value =\n",
        "init offset = 2 extra\n",
        "init:\n",
        "init call target\n",
        "init menu:\n    \"Choice\":\n        pass\n",
        "init IF True:\n    pass\n",
        "init show eileen with dissolve\n",
        "init init offset = 5\n",
        "init rpy monologue single\n",
        "init translate german strings:\n    old \"a\"\n    new \"b\"\n",
        "init translate german greeting:\n    \"Hello\"\n",
        "init \"\"\"Monologue\"\"\"\n",
        "style x:\n",
        "style x imaginary_property 1\n",
        "style x size 10 size 20\n",
        "style x is a is b\n",
        "style x take with\n",
        "translate german strings:\n  old \"x\"\n",
        "translate german strings:\n  new \"x\"\n",
        "translate german strings:\n  old \"x\"\n  old \"y\"\n",
        "translate german strings:\n  pass\n",
        "translate german strings:\n  old\n  new \"x\"\n",
        "rpy python\n",
        "rpy monologue invalid\n",
        "default x[0] = 1\n",
        "define x[0] =\n",
        "define x + = 2\n",
    ] {
        assert!(parse(source).is_err(), "accepted {source:?}");
        assert!(format(source).is_err(), "formatted {source:?}");
    }
}

#[test]
fn python_diagnostics_refer_to_original_suite_positions() {
    let source = "label start:\n  python:\n    # retained\n    value = 1\n    other = )\n";
    let error = parse(source).unwrap_err();
    assert_eq!(error.line, 5);
    let source = "python:\n  first = 1\n  second = @\n";
    let error = parse(source).unwrap_err();
    assert_eq!(error.line, 3);
    assert!(error.column >= 10);
    let error = parse("$ value = @\n").unwrap_err();
    assert_eq!(error.line, 1);
    assert!(error.column >= 10);
}

#[test]
fn python_suite_boundaries_preserve_blank_lines_and_final_unterminated_line() {
    for newline in ["\n", "\r\n", "\r"] {
        let source = format!(
            "python:{newline}  first = 1{newline}  {newline}  # suite end{newline}# outside{newline}label next:{newline}  pass{newline}"
        );
        let output = assert_invariants(&source);
        assert!(output.contains(&format!("first = 1{newline}{newline}")));
        assert!(output.contains("# outside\nlabel next:"));
        let source = format!("python:{newline}  value = 1");
        assert_eq!(assert_invariants(&source), "python:\n    value = 1\n");
    }
}
