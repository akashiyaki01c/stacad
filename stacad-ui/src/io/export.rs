use std::path::Path;
use std::process::Command;

use stacad_export::typst::{TypstOptions, render_project_typst};
use stacad_types::project::AlignmentProject;

pub fn export_typst(project: &AlignmentProject, out_typ: &Path) -> Result<(), String> {
    let typ = render_project_typst(project, &TypstOptions::default()).map_err(|e| e.to_string())?;
    if let Some(parent) = out_typ.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(out_typ, typ).map_err(|e| format!("{}: {e}", out_typ.display()))
}

pub fn export_pdf(project: &AlignmentProject, out_pdf: &Path) -> Result<(), String> {
    let typ_path = out_pdf.with_extension("typ");
    export_typst(project, &typ_path)?;
    let status = Command::new("typst")
        .arg("compile")
        .arg(&typ_path)
        .arg(out_pdf)
        .status()
        .map_err(|e| format!("typstの実行に失敗しました: {e}"))?;
    if !status.success() {
        return Err(format!("typst compile failed: {status}"));
    }
    Ok(())
}
