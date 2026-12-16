use std::path::PathBuf;

use stacad_types::project::AlignmentProject;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectMode {
    AlignmentsOnly,
    Yard,
}

#[derive(Clone, Debug)]
pub struct ProjectDocument {
    pub path: Option<PathBuf>,
    pub project: AlignmentProject,
    pub dirty: bool,
    pub mode: ProjectMode,
}

impl Default for ProjectDocument {
    fn default() -> Self {
        Self::from_project(None, AlignmentProject::new(Vec::new()))
    }
}

impl ProjectDocument {
    pub fn from_project(path: Option<PathBuf>, project: AlignmentProject) -> Self {
        let mode = if project.yard.is_some() {
            ProjectMode::Yard
        } else {
            ProjectMode::AlignmentsOnly
        };
        Self {
            path,
            project,
            dirty: false,
            mode,
        }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn title(&self) -> String {
        let base = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("untitled.json")
            .to_string();
        if self.dirty { format!("*{base}") } else { base }
    }
}
