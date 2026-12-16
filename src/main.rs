use std::path::{Path, PathBuf};
use std::process::Command;

use stacad_export::typst::{TypstOptions, render_project_typst};
use stacad_types::project::AlignmentProject;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 || args[1] != "pdf" {
        eprintln!("Usage: stacad pdf <input.stacad.json> <output.pdf> [--typ-only]");
        std::process::exit(2);
    }

    let input = PathBuf::from(&args[2]);
    let output = PathBuf::from(&args[3]);
    let typ_only = args.iter().any(|a| a == "--typ-only");

    let json = std::fs::read_to_string(&input)?;
    let project: AlignmentProject = serde_json::from_str(&json)?;

    let typ = render_project_typst(&project, &TypstOptions::default())
        .map_err(|e| -> Box<dyn std::error::Error> { e.to_string().into() })?;

    let typ_path = if typ_only {
        output.clone()
    } else {
        output.with_extension("typ")
    };
    if let Some(parent) = typ_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&typ_path, typ)?;
    println!("wrote {}", typ_path.display());

    if typ_only {
        return Ok(());
    }

    compile_typst(&typ_path, &output)?;
    println!("wrote {}", output.display());
    Ok(())
}

fn compile_typst(typ_path: &Path, output: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let status = Command::new("typst")
        .arg("compile")
        .arg(typ_path)
        .arg(output)
        .status()?;
    if !status.success() {
        return Err(format!("typst compile failed with status {status}").into());
    }
    Ok(())
}
