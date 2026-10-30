use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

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
    /// Format one file in place, or format stdin to stdout with '-'.
    Format(Input),
    /// Check formatting without writing (exit 1 if formatting would change).
    Check(Input),
}

#[derive(Args)]
struct Input {
    /// Ren'Py source file, or '-' to read stdin.
    file: PathBuf,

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
    let stdin = input.file.as_os_str() == "-";
    if !stdin && input.stdin_filename.is_some() {
        return Err("--stdin-filename requires reading stdin with '-'".into());
    }
    let name = if stdin {
        input
            .stdin_filename
            .as_deref()
            .unwrap_or(Path::new("<stdin>"))
    } else {
        &input.file
    };

    let (source, permissions) = if stdin {
        let mut source = String::new();
        io::stdin()
            .read_to_string(&mut source)
            .map_err(|error| format!("{}: {error}", name.display()))?;
        (source, None)
    } else {
        let metadata = fs::symlink_metadata(&input.file)
            .map_err(|error| format!("{}: {error}", name.display()))?;
        if !metadata.file_type().is_file() {
            return Err(format!(
                "{}: expected a regular file (symlinks are not supported)",
                name.display()
            ));
        }
        let source = fs::read_to_string(&input.file)
            .map_err(|error| format!("{}: {error}", name.display()))?;
        (source, Some(metadata.permissions()))
    };

    let formatted =
        renpyfmt_core::format(&source).map_err(|error| format!("{}:{error}", name.display()))?;
    if check {
        if formatted == source {
            return Ok(0);
        }
        writeln!(io::stdout().lock(), "Would reformat: {}", name.display())
            .map_err(|error| format!("stdout: {error}"))?;
        return Ok(1);
    }

    if stdin {
        io::stdout()
            .lock()
            .write_all(formatted.as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    } else if formatted != source {
        replace_file(
            &input.file,
            &formatted,
            permissions.expect("file permissions"),
        )
        .map_err(|error| format!("{}: {error}", name.display()))?;
    }
    Ok(0)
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
