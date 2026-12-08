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
            "label start:\n    \"Hello\"\n"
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
fn stdin_formats_to_stdout_and_check_has_same_status_contract() {
    let source = b"label start:\n  \"Hello\"   \n";
    let formatted = run(&["format", "-"], Some(source));
    assert!(formatted.status.success(), "{formatted:?}");
    assert_eq!(formatted.stdout, b"label start:\n    \"Hello\"\n");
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
