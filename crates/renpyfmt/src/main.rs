mod project;

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use renpyfmt_core::custom::Registration;

use project::Project;

#[derive(Parser)]
#[command(
    version,
    about = "A source-preserving formatter for basic Ren'Py story scripts"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Format a file or a directory of .rpy files in place, or format stdin to stdout with '-'.
    Format(Input),
    /// Check formatting without writing (exit 1 if formatting would change).
    Check(Input),
}

#[derive(Args)]
struct Input {
    /// Ren'Py source file, directory to scan recursively, or '-' to read stdin.
    path: PathBuf,

    /// Name used in diagnostics when reading stdin.
    #[arg(long, value_name = "PATH")]
    stdin_filename: Option<PathBuf>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let (input, check) = match cli.command {
        Command::Format(input) => (input, false),
        Command::Check(input) => (input, true),
    };
    match run(input, check) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

fn run(input: Input, check: bool) -> Result<u8, String> {
    if input.path.as_os_str() == "-" {
        return run_stdin(input.stdin_filename.as_deref(), check);
    }
    if input.stdin_filename.is_some() {
        return Err("--stdin-filename requires reading stdin with '-'".into());
    }

    let path = &input.path;
    let metadata = path_metadata(path)?;
    if !metadata.is_dir() {
        require_regular_file(path, &metadata)?;
        return run_file(path, metadata, &file_registrations(path)?, check);
    }

    let absolute =
        fs::canonicalize(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let project = Project::load(project::directory_root(&absolute))?;
    let mut status = 0;
    for file in discover_files(path)? {
        let relative = file
            .strip_prefix(path)
            .expect("discovered under selected directory");
        let result = project
            .registrations_for(&absolute.join(relative), &file)
            .and_then(|registrations| {
                let metadata = path_metadata(&file)?;
                require_regular_file(&file, &metadata)?;
                run_file(&file, metadata, &registrations, check)
            });
        match result {
            Ok(code) => status = status.max(code),
            Err(message) => {
                eprintln!("{message}");
                status = 2;
            }
        }
    }
    Ok(status)
}

fn path_metadata(path: &Path) -> Result<fs::Metadata, String> {
    // Keep trailing slashes or dots from making metadata follow a directory symlink.
    fs::symlink_metadata(path.components().as_path())
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn discover_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut directories = vec![root.to_path_buf()];
    let mut files = Vec::new();
    while let Some(directory) = directories.pop() {
        let entries = fs::read_dir(&directory)
            .map_err(|error| format!("{}: {error}", directory.display()))?;
        for entry in entries {
            let entry = entry.map_err(|error| format!("{}: {error}", directory.display()))?;
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|error| format!("{}: {error}", path.display()))?;
            if kind.is_dir() {
                directories.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "rpy") {
                files.push(path);
            }
        }
    }
    files.sort_unstable();
    Ok(files)
}

fn run_stdin(name: Option<&Path>, check: bool) -> Result<u8, String> {
    let registrations = name
        .map(file_registrations)
        .transpose()?
        .unwrap_or_default();
    let name = name.unwrap_or(Path::new("<stdin>"));
    let mut source = String::new();
    io::stdin()
        .read_to_string(&mut source)
        .map_err(|error| format!("{}: {error}", name.display()))?;
    let formatted = format_source(name, &source, &registrations)?;
    if check {
        return check_source(name, &source, &formatted);
    }
    io::stdout()
        .lock()
        .write_all(formatted.as_bytes())
        .map_err(|error| format!("stdout: {error}"))?;
    Ok(0)
}

fn file_registrations(path: &Path) -> Result<Vec<Registration>, String> {
    if path.extension().is_none_or(|ext| ext != "rpy") {
        return Ok(Vec::new());
    }
    let parent = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let absolute = match fs::canonicalize(parent) {
        Ok(absolute) => absolute,
        // A filename supplied to stdin can be a diagnostic label for a path
        // that does not exist.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("{}: {error}", parent.display())),
    };
    let root = project::game_root(&absolute).or_else(|| {
        path_metadata(path)
            .is_ok_and(|metadata| metadata.is_file())
            .then_some(absolute.as_path())
    });
    let Some(root) = root else {
        return Ok(Vec::new());
    };
    let file = absolute.join(path.file_name().expect(".rpy suffix checked"));
    Project::load(root.to_path_buf())?.registrations_for(&file, path)
}

fn require_regular_file(path: &Path, metadata: &fs::Metadata) -> Result<(), String> {
    if !metadata.is_file() {
        return Err(format!(
            "{}: expected a regular file (symlinks are not supported)",
            path.display()
        ));
    }
    Ok(())
}

fn run_file(
    path: &Path,
    metadata: fs::Metadata,
    registrations: &[Registration],
    check: bool,
) -> Result<u8, String> {
    let source =
        fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let formatted = format_source(path, &source, registrations)?;
    if check {
        return check_source(path, &source, &formatted);
    }
    if formatted != source {
        replace_file(path, &formatted, metadata.permissions())
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(0)
}

fn format_source(
    name: &Path,
    source: &str,
    registrations: &[Registration],
) -> Result<String, String> {
    renpyfmt_core::format_with_custom(source, registrations)
        .map_err(|error| format!("{}:{error}", name.display()))
}

fn check_source(name: &Path, source: &str, formatted: &str) -> Result<u8, String> {
    if formatted == source {
        return Ok(0);
    }
    writeln!(io::stdout().lock(), "Would reformat: {}", name.display())
        .map_err(|error| format!("stdout: {error}"))?;
    Ok(1)
}

fn replace_file(path: &Path, source: &str, permissions: fs::Permissions) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(source.as_bytes())?;
    temporary.as_file().set_permissions(permissions)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path).map_err(|error| error.error)?;
    Ok(())
}
