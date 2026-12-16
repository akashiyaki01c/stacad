use std::path::PathBuf;

use eframe::egui;
use stacad_types::validation::{validate_alignments, validate_station_yard, Severity};

use crate::domain::{edit, ids, resolve};
use crate::io::{export, project_file};
use crate::model::display::DisplayOptions;
use crate::model::project::ProjectDocument;
use crate::model::selection::Selection;
use crate::model::viewport::Viewport;
use crate::view;

#[derive(Clone, Debug)]
pub struct UiValidationItem {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub target: Option<Selection>,
}

#[derive(Default)]
pub struct ValidationState {
    pub items: Vec<UiValidationItem>,
}

pub struct StacadApp {
    pub document: ProjectDocument,
    pub selection: Option<Selection>,
    pub selected_validation: Option<usize>,
    pub viewport: Viewport,
    pub display: DisplayOptions,
    pub validation: ValidationState,
    pub status: Option<String>,
    pub resolved: resolve::ResolvedProject,
    pub mouse_world: Option<(f64, f64)>,
    pub needs_fit: bool,
    pub pending_fit: Option<(f64, f64, f64, f64)>,
}

impl Default for StacadApp {
    fn default() -> Self {
        let mut app = Self {
            document: ProjectDocument::default(),
            selection: None,
            selected_validation: None,
            viewport: Viewport::default(),
            display: DisplayOptions::default(),
            validation: ValidationState::default(),
            status: Some("JSONファイルを開いてください".to_string()),
            resolved: resolve::ResolvedProject::default(),
            mouse_world: None,
            needs_fit: true,
            pending_fit: None,
        };
        app.refresh_resolved();
        app.run_validation();
        app
    }
}

impl StacadApp {
    pub fn open_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("json", &["json"]).pick_file() {
            self.open_path(path);
        }
    }

    pub fn open_path(&mut self, path: PathBuf) {
        match project_file::load(&path) {
            Ok(project) => {
                let both = !project.alignments.is_empty() && project.yard.is_some();
                self.document = ProjectDocument::from_project(Some(path.clone()), project);
                self.selection = None;
                self.selected_validation = None;
                self.refresh_resolved();
                self.run_validation();
                self.needs_fit = true;
                self.status = Some(if both {
                    format!("opened {} (alignments と yard が両方あります。出力はalignments優先)", path.display())
                } else {
                    format!("opened {}", path.display())
                });
            }
            Err(e) => self.status = Some(format!("open error: {e}")),
        }
    }

    pub fn save(&mut self) {
        if let Some(path) = self.document.path.clone() {
            match project_file::save(&path, &self.document.project) {
                Ok(()) => {
                    self.document.dirty = false;
                    self.status = Some(format!("saved {}", path.display()));
                }
                Err(e) => self.status = Some(format!("save error: {e}")),
            }
        } else {
            self.save_as();
        }
    }

    pub fn save_as(&mut self) {
        let dialog = rfd::FileDialog::new().add_filter("json", &["json"]).set_file_name("project.json");
        if let Some(path) = dialog.save_file() {
            match project_file::save(&path, &self.document.project) {
                Ok(()) => {
                    self.document.path = Some(path.clone());
                    self.document.dirty = false;
                    self.status = Some(format!("saved {}", path.display()));
                }
                Err(e) => self.status = Some(format!("save error: {e}")),
            }
        }
    }

    pub fn export_typst_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("typ", &["typ"]).set_file_name("out.typ").save_file() {
            match export::export_typst(&self.document.project, &path) {
                Ok(()) => self.status = Some(format!("typst exported: {}", path.display())),
                Err(e) => self.status = Some(format!("export error: {e}")),
            }
        }
    }

    pub fn export_pdf_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("pdf", &["pdf"]).set_file_name("out.pdf").save_file() {
            match export::export_pdf(&self.document.project, &path) {
                Ok(()) => self.status = Some(format!("pdf exported: {}", path.display())),
                Err(e) => self.status = Some(format!("export error: {e}")),
            }
        }
    }

    pub fn run_validation(&mut self) {
        let issues = if let Some(yard) = &self.document.project.yard {
            validate_station_yard(yard)
        } else {
            validate_alignments(&self.document.project.alignments)
        };
        self.validation.items = issues
            .into_iter()
            .map(|i| UiValidationItem {
                target: match (i.alignment_id, i.point_id) {
                    (Some(alignment_id), Some(point_id)) => Some(Selection::AlignmentPoint { alignment_id, point_id }),
                    (Some(id), None) => Some(Selection::Alignment { id }),
                    _ => None,
                },
                code: i.code.to_string(),
                severity: i.severity,
                message: i.message,
            })
            .collect();
        self.status = Some(format!("validation: {} issue(s)", self.validation.items.len()));
    }

    pub fn validation_counts(&self) -> (usize, usize) {
        let err = self.validation.items.iter().filter(|i| matches!(i.severity, Severity::Error)).count();
        let warn = self.validation.items.len() - err;
        (err, warn)
    }

    pub fn refresh_resolved(&mut self) {
        self.resolved = resolve::resolve(&self.document.project, self.document.mode);
    }

    pub fn fit_view(&mut self) {
        if let Some((min_x, min_y, max_x, max_y)) = resolve::compute_bounds(&self.document.project, &self.resolved) {
            // we don't know rect here; store request
            self.pending_fit = Some((min_x, min_y, max_x, max_y));
            self.needs_fit = true;
        }
    }

    pub fn focus_selection(&mut self) {
        // simple: fit to selected object bounds if possible
        if let Some(sel) = self.selection {
            if let Some((x, y)) = self.selection_position(sel) {
                self.viewport.center_x_m = x;
                self.viewport.center_y_m = y;
            }
        }
    }

    fn selection_position(&self, sel: Selection) -> Option<(f64, f64)> {
        match sel {
            Selection::AlignmentPoint { alignment_id, point_id } => {
                let a = resolve::alignment_by_id(&self.document.project, alignment_id)?;
                let p = a.points.iter().find(|p| p.id == point_id)?;
                Some((p.x_m, p.y_m))
            }
            Selection::Node { id } => self.resolved.node_positions.get(&id).map(|p| resolve::point_xy(*p)),
            Selection::Turnout { id } => self.document.project.yard.as_ref()?.turnouts.iter().find(|t| t.id == id).map(|t| resolve::point_xy(t.position)),
            Selection::Signal { id } => self.resolved.signal_positions.get(&id).and_then(|p| p.map(resolve::point_xy)),
            Selection::Alignment { id } => {
                let b = self.resolved.built_alignments.iter().find(|(i, _)| *i == id)?.1.as_ref().ok()?;
                let seg = b.segments.first()?;
                let pts = crate::domain::resolve::sample_segment_points_pub(b, seg);
                let p = pts.first().copied()?;
                Some(resolve::point_xy(p))
            }
            _ => None,
        }
    }

    pub fn apply_edit(&mut self, cmd: edit::EditCommand) {
        match edit::apply(&mut self.document, cmd) {
            Ok(()) => {
                self.refresh_resolved();
                self.run_validation();
            }
            Err(e) => self.status = Some(format!("edit error: {e}")),
        }
    }

    pub fn add_alignment(&mut self) {
        let id = ids::next_alignment_id(&self.document.project);
        self.apply_edit(edit::EditCommand::AddAlignment { id });
        self.selection = Some(Selection::Alignment { id });
    }

    pub fn add_point_to_selected_alignment(&mut self) {
        let alignment_id = match self.selection {
            Some(Selection::Alignment { id }) => id,
            Some(Selection::AlignmentPoint { alignment_id, .. }) => alignment_id,
            _ => return,
        };
        let Some(a) = resolve::alignment_by_id(&self.document.project, alignment_id).cloned() else { return; };
        let id = ids::next_point_id(&a);
        let (x_m, y_m) = a.points.last().map(|p| (p.x_m + 20.0, p.y_m)).unwrap_or((self.viewport.center_x_m, self.viewport.center_y_m));
        self.apply_edit(edit::EditCommand::AddPoint {
            alignment_id,
            point: stacad_types::alignment::AlignmentPoint { id, x_m, y_m, radius_m: 0.0, transition_length_m: 0.0 },
        });
        self.selection = Some(Selection::AlignmentPoint { alignment_id, point_id: id });
    }

    pub fn delete_selection(&mut self) {
        let Some(sel) = self.selection else { return; };
        let cmd = match sel {
            Selection::Alignment { id } => edit::EditCommand::RemoveAlignment { id },
            Selection::AlignmentPoint { alignment_id, point_id } => edit::EditCommand::RemovePoint { alignment_id, point_id },
            Selection::Node { id } => edit::EditCommand::RemoveNode { id },
            Selection::Edge { id } => edit::EditCommand::RemoveEdge { id },
            Selection::Turnout { id } => edit::EditCommand::RemoveTurnout { id },
            Selection::TrackCircuit { id } => edit::EditCommand::RemoveTrackCircuit { id },
            Selection::Signal { id } => edit::EditCommand::RemoveSignal { id },
            Selection::Port { .. } | Selection::Route { .. } => return,
        };
        self.apply_edit(cmd);
        self.selection = None;
    }

    pub fn snap(&self, v: f64) -> f64 {
        if let Some(s) = self.display.snap_grid_m {
            if s > 0.0 { return (v / s).round() * s; }
        }
        v
    }
}

impl eframe::App for StacadApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            view::toolbar::show(ui, self);
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            view::status::show(ui, self, self.mouse_world);
        });
        egui::SidePanel::left("nav").resizable(true).default_width(260.0).show(ctx, |ui| {
            view::nav::show(ui, self);
        });
        egui::SidePanel::right("inspector").resizable(true).default_width(340.0).show(ctx, |ui| {
            view::inspector::show(ui, self);
            ui.separator();
            view::validation_panel::show(ui, self);
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            view::canvas::show(ui, self);
        });
    }
}
