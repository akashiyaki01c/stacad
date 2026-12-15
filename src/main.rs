use std::path::{Path, PathBuf};
use std::process::Command;

use stacad_export::typst::{TypstOptions, render_alignments_typst, render_station_yard_typst};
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

    let alignments = if !project.alignments.is_empty() {
        project.alignments.clone()
    } else if let Some(yard) = &project.yard {
        yard.alignments.clone()
    } else {
        Vec::new()
    };

    if alignments.is_empty() {
        return Err("no alignments found in project".into());
    }

    let title = project
        .yard
        .as_ref()
        .and_then(|y| y.name.as_deref())
        .unwrap_or("駅構内線形図");
    let typ = if let Some(yard) = &project.yard {
        render_station_yard_typst(title, yard, &TypstOptions::default())?
    } else {
        render_alignments_typst(title, &alignments, &TypstOptions::default())?
    };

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
