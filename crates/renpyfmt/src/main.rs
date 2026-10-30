use clap::Parser;

#[derive(Parser)]
#[command(
    version,
    about = "Ren'Py source formatter (implementation pending)",
    arg_required_else_help = true
)]
struct Cli {}

fn main() {
    Cli::parse();
}
