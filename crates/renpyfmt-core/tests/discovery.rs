use renpyfmt_core::custom::Block;
use renpyfmt_core::discovery::discover;

#[test]
fn discovers_literal_registrations_only_in_early_python() {
    let source = r#"python early:
    text = "renpy.register_statement('inside_string')"
    renpy.statements.register('play music', parse=parse_music)
    renpy.register_statement('FIX''ME', parse_message)
init -7 python early in hooks:
    renpy.register_statement(name='nested script', parse=parse_nested, block='script')
    renpy.register_statement('maybe atl', parse_nested, None, None, None, None, None, 'atl-possible')
python:
    renpy.register_statement('too_late', parse_message)
"#;
    let result = discover(source);
    assert!(result.unresolved.is_empty(), "{:?}", result.unresolved);
    assert_eq!(
        result
            .registrations
            .iter()
            .map(|registration| (registration.name.as_str(), registration.block))
            .collect::<Vec<_>>(),
        [
            ("play music", Block::Forbidden),
            ("FIXME", Block::Forbidden),
            ("nested script", Block::Required),
            ("maybe atl", Block::Optional),
        ]
    );
}

#[test]
fn marks_possible_overrides_with_unknown_behavior_unresolved() {
    let source = r#"python early:
    renpy.register_statement(computed_name(), parse_message)
    renpy.register_statement('dynamic_block', parse_message, block=mode)
    renpy.register_statement('', parse_dialogue)
    if condition:
        renpy.statements.register('sometimes', parse_message)
    register = renpy.register_statement
    renpy.register_statement('unpacked', **options)
    renpy.register_statement('known', parse_message)
IF feature:
    python early:
        renpy.register_statement('from_script_conditional', parse_message)
"#;
    let result = discover(source);
    assert_eq!(result.registrations.len(), 1);
    assert_eq!(result.registrations[0].name, "known");
    assert_eq!(
        result
            .unresolved
            .iter()
            .map(|error| error.line)
            .collect::<Vec<_>>(),
        [2, 3, 4, 6, 7, 8, 12]
    );
}

#[test]
fn declines_a_callback_that_obviously_consumes_sibling_statements() {
    let source = r#"python early:
    def parse_multiline(lexer):
        lexer.advance()
        lexer.rest()
    def parse_child(lexer):
        child = lexer.subblock_lexer()
        child.advance()
        return child.rest()
    renpy.register_statement('multiple lines', parse_multiline)
    renpy.register_statement('with child', parse_child, block=True)
"#;
    let result = discover(source);
    assert_eq!(result.registrations.len(), 1);
    assert_eq!(result.registrations[0].name, "with child");
    assert_eq!(result.unresolved.len(), 1);
    assert_eq!(result.unresolved[0].line, 9);
}
