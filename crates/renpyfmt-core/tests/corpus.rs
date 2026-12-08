mod support;

use std::fs;
use std::path::{Path, PathBuf};

use renpyfmt_core::parse;
use support::assert_invariants;

fn collect_scripts(path: &Path, scripts: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(path).expect("read corpus directory") {
        let entry = entry.expect("read corpus entry");
        let kind = entry.file_type().expect("read corpus entry type");
        if kind.is_dir() {
            collect_scripts(&entry.path(), scripts);
        } else if kind.is_file()
            && entry
                .path()
                .extension()
                .is_some_and(|ext| ext == "rpy" || ext == "rpym")
        {
            scripts.push(entry.path());
        }
    }
}

/// Exercises complete scripts and script modules without modifying the corpus.
/// Accepted single-statement excerpts also exercise supported syntax in files
/// that contain project-defined statements.
#[test]
#[ignore = "set RENPYFMT_CORPUS to an external Ren'Py project and run with --ignored --nocapture"]
fn external_corpus_preserves_supported_files_and_statement_excerpts() {
    let root = std::env::var_os("RENPYFMT_CORPUS").expect("set RENPYFMT_CORPUS");
    let mut scripts = Vec::new();
    collect_scripts(Path::new(&root), &mut scripts);
    scripts.sort();
    assert!(
        !scripts.is_empty(),
        "corpus contains no .rpy or .rpym files"
    );

    let mut supported_files = 0;
    let mut rejected_files = 0;
    let mut excerpts = 0;
    for path in &scripts {
        let source = fs::read_to_string(path).expect("read UTF-8 corpus script");
        if parse(&source).is_ok() {
            assert_invariants(&source);
            supported_files += 1;
        } else {
            rejected_files += 1;
        }

        let mut accepted_in_file = 0;
        for candidate in source
            .lines()
            .map(str::trim)
            .filter(|line| {
                !line.is_empty() && !line.starts_with('#') && !line.starts_with("label ")
            })
            .take(256)
        {
            // A fresh global label provides a valid scope for local jump targets.
            let excerpt = format!("label corpus:\n    {candidate}\n");
            if parse(&excerpt).is_ok() {
                assert_invariants(&excerpt);
                excerpts += 1;
                accepted_in_file += 1;
                if accepted_in_file == 32 {
                    break;
                }
            }
        }
    }
    assert!(excerpts > 0, "corpus contains no supported excerpts");
    eprintln!(
        "Corpus: {} files, {supported_files} supported, {rejected_files} rejected; \
         {excerpts} supported statement excerpts checked",
        scripts.len()
    );
}
