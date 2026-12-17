use std::path::Path;

use stacad_types::project::AlignmentProject;

pub fn load(path: &Path) -> Result<AlignmentProject, String> {
    let json = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str::<AlignmentProject>(&json)
        .map_err(|e| format!("{}: JSON parse error: {e}", path.display()))
}

pub fn save(path: &Path, project: &AlignmentProject) -> Result<(), String> {
    let mut json = serde_json::to_string_pretty(project).map_err(|e| e.to_string())?;
    json.push('\n');
    std::fs::write(path, json).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn roundtrip() {
        let p = AlignmentProject::new(Vec::new());
        let mut path = std::env::temp_dir();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        path.push(format!("stacad-ui-{nanos}.json"));
        save(&path, &p).unwrap();
        let loaded = load(&path).unwrap();
        assert_eq!(loaded, p);
        let _ = std::fs::remove_file(path);
    }
}
