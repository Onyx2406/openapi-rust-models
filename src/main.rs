mod codegen;
mod parser;
mod type_mapper;

use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "openapi-rust-models")]
#[command(about = "Generate idiomatic Rust structs from OpenAPI 3.x schemas")]
#[command(version)]
struct Cli {
    /// Path to an OpenAPI 3.x YAML or JSON file
    input: PathBuf,

    /// Output file path (defaults to stdout)
    #[arg(short, long)]
    output: Option<PathBuf>,
}

fn main() {
    let cli = Cli::parse();

    let content = std::fs::read_to_string(&cli.input).unwrap_or_else(|e| {
        eprintln!("Error reading {}: {}", cli.input.display(), e);
        std::process::exit(1);
    });

    let api = parser::parse_openapi(&content).unwrap_or_else(|e| {
        eprintln!("Error parsing OpenAPI document: {}", e);
        std::process::exit(1);
    });

    let generated = codegen::generate(&api);

    match cli.output {
        Some(path) => {
            std::fs::write(&path, &generated).unwrap_or_else(|e| {
                eprintln!("Error writing to {}: {}", path.display(), e);
                std::process::exit(1);
            });
            eprintln!("Generated Rust models written to {}", path.display());
        }
        None => {
            print!("{}", generated);
        }
    }
}
