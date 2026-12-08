use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], input: Option<&[u8]>) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_renpyfmt"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(input) = input {
        child.stdin.take().unwrap().write_all(input).unwrap();
    }
    child.wait_with_output().unwrap()
}

fn with_file(command: &str, path: &Path) -> Output {
    run(&[command, path.to_str().unwrap()], None)
}

#[test]
fn check_never_writes_and_format_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("story.rpy");
    let source = "label start:\n  \"Hello\\nworld\"  # greeting\n  jump finish   \n";
    fs::write(&path, source).unwrap();

    let output = with_file("check", &path);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(fs::read_to_string(&path).unwrap(), source);

    let output = with_file("format", &path);
    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty());
    let formatted = fs::read_to_string(&path).unwrap();
    assert_ne!(formatted, source);
    assert!(formatted.contains("    \"Hello\\nworld\""));
    assert!(formatted.contains("# greeting"));
    assert!(formatted.ends_with('\n'));
    assert_eq!(with_file("check", &path).status.code(), Some(0));
    assert!(with_file("format", &path).status.success());
    assert_eq!(fs::read_to_string(&path).unwrap(), formatted);
}

#[test]
fn directory_commands_process_root_and_nested_scripts() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("chapter/scenes");
    fs::create_dir_all(&nested).unwrap();
    let scripts = [dir.path().join("story.rpy"), nested.join("intro.rpy")];
    let ignored = nested.join("intro.rpyc");
    let source = "label start:\n  \"Hello\"   \n";
    for path in &scripts {
        fs::write(path, source).unwrap();
    }
    fs::write(&ignored, b"\xff").unwrap();

    let output = with_file("check", dir.path());
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    for path in &scripts {
        assert!(report.contains(path.to_str().unwrap()));
        assert_eq!(fs::read_to_string(path).unwrap(), source);
    }

    let output = with_file("format", dir.path());
    assert!(output.status.success(), "{output:?}");
    for path in &scripts {
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "label start:\n    \"Hello\"\n\n"
        );
    }
    assert_eq!(fs::read(ignored).unwrap(), b"\xff");
    assert!(with_file("check", dir.path()).status.success());
}

#[test]
fn directory_errors_take_precedence_and_other_files_are_processed() {
    let dir = tempfile::tempdir().unwrap();
    let invalid = dir.path().join("a-invalid.rpy");
    let valid = dir.path().join("z-valid.rpy");
    fs::write(&invalid, "define x = @\n").unwrap();
    fs::write(&valid, "pass   \n").unwrap();

    let output = with_file("check", dir.path());
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("a-invalid.rpy:")
    );
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("z-valid.rpy")
    );
    assert_eq!(fs::read_to_string(&valid).unwrap(), "pass   \n");

    let output = with_file("format", dir.path());
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(fs::read_to_string(invalid).unwrap(), "define x = @\n");
    assert_eq!(fs::read_to_string(valid).unwrap(), "pass\n");
}

#[test]
fn directory_discovery_preserves_custom_payloads_and_formats_builtin_statements() {
    let dir = tempfile::tempdir().unwrap();
    let game = dir.path().join("game");
    fs::create_dir(&game).unwrap();
    let sentinel = dir.path().join("early-python-executed");
    fs::write(
        game.join("00-statements.rpy"),
        format!(
            r#"python early:
    def parse_raw(lexer):
        return lexer.raw_rest()

    renpy.register_statement("play", parse=parse_raw)
    renpy.statements.register("play music", parse=parse_raw, block=True)
    renpy.statements.register('FIX''ME', parse=parse_raw)
    open({sentinel:?}, "w").close()
"#,
        ),
    )
    .unwrap();
    let story = game.join("story.rpy");
    let opaque = concat!(
        "   play    music    (theme,\r\n",
        "          variant)  :  # preserve this  \r\n",
        "      cue names without built-in syntax  \r\n",
        "      # preserve the body comment too  \r\n",
    );
    let inline_init = "init  1  FIXME   'initialization'  # preserve me  \n";
    let menu_item = "    FIXME   'inside a menu choice'  # preserve this too  \n";
    let source = format!(
        "{inline_init}label start :\n  if  ready :\n{opaque}   e\"Ready.\"\n   play    sound 'beep.ogg'\n  menu :\n   \"Continue.\" :\n{menu_item}    e\"Continuing.\"\n  FIXME   'note'  # preserve me  \n  pause   1\n"
    );
    fs::write(&story, &source).unwrap();

    let output = with_file("check", &game);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(fs::read_to_string(&story).unwrap(), source);

    let output = with_file("format", &game);
    assert!(output.status.success(), "{output:?}");
    let formatted = fs::read_to_string(&story).unwrap();
    assert!(formatted.contains(opaque));
    assert!(formatted.starts_with(inline_init));
    assert!(formatted.contains("label start:\n  if ready:\n"));
    assert!(formatted.contains("   e \"Ready.\"\n\n   play sound 'beep.ogg'\n"));
    assert!(formatted.contains(&format!(
        "  menu:\n   \"Continue.\":\n{menu_item}    e \"Continuing.\"\n\n"
    )));
    assert!(formatted.ends_with("  FIXME   'note'  # preserve me  \n  pause 1\n"));
    assert!(with_file("check", &game).status.success());
    assert!(!sentinel.exists());
}

#[test]
fn custom_registration_applies_after_its_file_and_is_available_to_project_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let game = dir.path().join("game");
    let chapters = game.join("chapters");
    fs::create_dir_all(&chapters).unwrap();
    let before = game.join("00-before.rpy");
    let registration = game.join("01-register.rpy");
    let after = chapters.join("story.rpy");
    fs::write(&before, "title   \"Ordinary dialogue\"\n").unwrap();
    fs::write(
        &registration,
        concat!(
            "python early:\n",
            "    renpy.register_statement(\"title\", parse=lambda lexer: lexer.raw_rest())\n",
            "title   \"Still dialogue in the registration file\"\n",
        ),
    )
    .unwrap();
    let source = "title   \"Chapter\"  \"Subtitle\"   # opaque\npass   \n";
    fs::write(&after, source).unwrap();
    let expected = b"title   \"Chapter\"  \"Subtitle\"   # opaque\npass\n";

    let output = with_file("check", &after);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let output = run(
        &["format", "-", "--stdin-filename", after.to_str().unwrap()],
        Some(source.as_bytes()),
    );
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, expected);
    assert_eq!(fs::read_to_string(&after).unwrap(), source);

    let output = with_file("format", &game);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(&before).unwrap(),
        "title \"Ordinary dialogue\"\n\n"
    );
    assert!(
        fs::read_to_string(&registration)
            .unwrap()
            .ends_with("title \"Still dialogue in the registration file\"\n\n")
    );
    assert_eq!(fs::read(after).unwrap(), expected);
}

#[test]
fn unresolved_registration_leaves_affected_files_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let game = dir.path().join("game");
    fs::create_dir(&game).unwrap();
    let before = game.join("00-before.rpy");
    let register = game.join("01-register.rpy");
    let affected = game.join("02-story.rpy");
    fs::write(&before, "pass   \n").unwrap();
    fs::write(
        &register,
        r#"python early:
    import os
    name = os.environ.get("CUSTOM_STATEMENT", "title")
    renpy.register_statement(name, parse=lambda lexer: lexer.raw_rest())
"#,
    )
    .unwrap();
    let source = "title   \"Could be dialogue or the custom statement\"\n";
    fs::write(&affected, source).unwrap();

    let output = with_file("format", &game);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let diagnostic = String::from_utf8(output.stderr).unwrap();
    assert!(diagnostic.contains("01-register.rpy:4:"), "{diagnostic}");
    assert_eq!(fs::read_to_string(before).unwrap(), "pass\n");
    assert_eq!(fs::read_to_string(&affected).unwrap(), source);
    let output = with_file("format", &affected);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(fs::read_to_string(affected).unwrap(), source);
}

#[test]
fn library_and_mod_registrations_follow_sdk_order() {
    let dir = tempfile::tempdir().unwrap();
    let game = dir.path().join("game");
    let library = game.join("libs/z-package");
    let library_consumer = game.join("libs/a-package");
    let mod_dir = game.join("mods/package");
    for path in [&library, &library_consumer, &mod_dir] {
        fs::create_dir_all(path).unwrap();
    }
    fs::write(game.join("libs/libs.txt"), "").unwrap();
    fs::write(game.join("mods/mods.txt"), "").unwrap();
    fs::write(
        library.join("01-register.rpy"),
        "python early:\n    renpy.register_statement(\"lib command\", parse=lambda lexer: lexer.raw_rest())\n",
    )
    .unwrap();
    let library_script = library_consumer.join("02-story.rpy");
    let library_source = "lib    command   source syntax\n";
    fs::write(&library_script, library_source).unwrap();
    let base_script = game.join("z-story.rpy");
    fs::write(
        &base_script,
        "lib    command   source syntax\nmodtitle   \"Before mods\"\n",
    )
    .unwrap();
    fs::write(
        mod_dir.join("01-register.rpy"),
        "python early:\n    renpy.register_statement(\"modtitle\", parse=lambda lexer: lexer.raw_rest())\n",
    )
    .unwrap();
    let mod_script = mod_dir.join("02-story.rpy");
    let mod_source = "modtitle   \"Chapter\" \"Subtitle\"\n";
    fs::write(&mod_script, mod_source).unwrap();

    let output = with_file("format", &game);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(library_script).unwrap(), library_source);
    assert_eq!(fs::read_to_string(mod_script).unwrap(), mod_source);
    assert_eq!(
        fs::read_to_string(base_script).unwrap(),
        "lib    command   source syntax\nmodtitle \"Before mods\"\n\n"
    );
}

#[test]
fn stdin_formats_to_stdout_and_check_has_same_status_contract() {
    let source = b"label start:\n  \"Hello\"   \n";
    let formatted = run(&["format", "-"], Some(source));
    assert!(formatted.status.success(), "{formatted:?}");
    assert_eq!(formatted.stdout, b"label start:\n    \"Hello\"\n\n");
    assert!(formatted.stderr.is_empty());
    assert_eq!(run(&["check", "-"], Some(source)).status.code(), Some(1));
    assert_eq!(
        run(&["check", "-"], Some(&formatted.stdout)).status.code(),
        Some(0)
    );
}

#[test]
fn invalid_and_unsupported_files_are_left_byte_identical() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("story.rpy");
    for source in [
        b"label start:\n    \"unterminated\n".as_slice(),
        b"screen test():\n    custom_widget \"Hello\"\n".as_slice(),
        b"define x = @\n".as_slice(),
        b"\xff\xfe\n".as_slice(),
    ] {
        fs::write(&path, source).unwrap();
        for command in ["format", "check"] {
            let output = with_file(command, &path);
            assert_eq!(output.status.code(), Some(2), "{output:?}");
            assert!(output.stdout.is_empty());
            assert!(!output.stderr.is_empty());
            assert_eq!(fs::read(&path).unwrap(), source);
        }
    }
}

#[test]
fn stdin_failures_report_the_filename_and_emit_no_source() {
    let output = run(
        &["format", "-", "--stdin-filename", "story.rpy"],
        Some(b"screen test():\n    text\n"),
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("story.rpy:")
    );
}

#[test]
fn usage_and_io_failures_exit_two() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(run(&[], None).status.code(), Some(2));
    assert_eq!(run(&["format"], None).status.code(), Some(2));
    assert_eq!(run(&["format", "--unknown"], None).status.code(), Some(2));
    assert_eq!(
        with_file("format", &dir.path().join("missing.rpy"))
            .status
            .code(),
        Some(2)
    );
    let path = dir.path().join("story.rpy");
    fs::write(&path, "pass   \n").unwrap();
    let output = run(
        &[
            "format",
            path.to_str().unwrap(),
            "--stdin-filename",
            "other.rpy",
        ],
        None,
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read_to_string(path).unwrap(), "pass   \n");
}

#[cfg(unix)]
#[test]
fn directory_discovery_skips_symlinks() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let outside_script = outside.path().join("external.rpy");
    fs::write(&outside_script, "pass   \n").unwrap();
    symlink(&outside_script, dir.path().join("linked.rpy")).unwrap();
    let linked_directory = dir.path().join("linked-directory");
    symlink(outside.path(), &linked_directory).unwrap();
    symlink(dir.path(), dir.path().join("cycle")).unwrap();

    assert!(with_file("check", dir.path()).status.success());
    assert!(with_file("format", dir.path()).status.success());
    let output = run(
        &["format", &format!("{}/", linked_directory.display())],
        None,
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(fs::read_to_string(outside_script).unwrap(), "pass   \n");
}

#[cfg(unix)]
#[test]
fn formatting_retains_permissions_and_rejects_symlinks() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("story.rpy");
    let link = dir.path().join("link.rpy");
    fs::write(&path, "pass   \n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    symlink(&path, &link).unwrap();

    let original = fs::read(&path).unwrap();
    assert_eq!(with_file("format", &link).status.code(), Some(2));
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    let output = with_file("format", &path);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o640
    );
}
