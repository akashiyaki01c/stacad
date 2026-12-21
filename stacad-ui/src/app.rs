use std::path::PathBuf;

use eframe::egui;
use stacad_types::validation::{Severity, validate_alignments, validate_station_yard};

use crate::domain::{constraints, edit, ids, resolve};
use crate::io::{export, project_file};
use crate::model::display::{DisplayOptions, ToolMode};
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EndpointPick {
    Node(u32),
    NewPoint { x_m: f64, y_m: f64 },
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
    pub dragging: Option<Selection>,
    pub pending_delete: Option<(Selection, usize)>,
    pub pending_open: Option<PathBuf>,
    pub route_edit_mode: bool,
    pub tool: ToolMode,
    pub pending_connect_from: Option<EndpointPick>,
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
            dragging: None,
            pending_delete: None,
            pending_open: None,
            route_edit_mode: false,
            tool: ToolMode::Select,
            pending_connect_from: None,
        };
        app.refresh_resolved();
        app.run_validation();
        app
    }
}

impl StacadApp {
    pub fn open_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("json", &["json"])
            .pick_file()
        {
            if self.document.dirty {
                self.pending_open = Some(path);
                self.status =
                    Some("未保存の変更があります。開く操作を確認してください".to_string());
            } else {
                self.open_path(path);
            }
        }
    }

    pub fn confirm_pending_open(&mut self) {
        if let Some(path) = self.pending_open.take() {
            self.open_path(path);
        }
    }

    pub fn cancel_pending_open(&mut self) {
        self.pending_open = None;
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
                    format!(
                        "opened {} (alignments と yard が両方あります。出力はalignments優先)",
                        path.display()
                    )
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
        let dialog = rfd::FileDialog::new()
            .add_filter("json", &["json"])
            .set_file_name("project.json");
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
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("typ", &["typ"])
            .set_file_name("out.typ")
            .save_file()
        {
            match export::export_typst(&self.document.project, &path) {
                Ok(()) => self.status = Some(format!("typst exported: {}", path.display())),
                Err(e) => self.status = Some(format!("export error: {e}")),
            }
        }
    }

    pub fn export_pdf_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("pdf", &["pdf"])
            .set_file_name("out.pdf")
            .save_file()
        {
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
                    (Some(alignment_id), Some(point_id)) => Some(Selection::AlignmentPoint {
                        alignment_id,
                        point_id,
                    }),
                    (Some(id), None) => Some(Selection::Alignment { id }),
                    _ => {
                        if let Some(id) = i.node_id {
                            Some(Selection::Node { id })
                        } else if let Some(id) = i.edge_id {
                            Some(Selection::Edge { id })
                        } else if let Some(id) = i.port_id {
                            Some(Selection::Port { id })
                        } else if let Some(id) = i.turnout_id {
                            Some(Selection::Turnout { id })
                        } else if let Some(id) = i.track_circuit_id {
                            Some(Selection::TrackCircuit { id })
                        } else if let Some(id) = i.signal_id {
                            Some(Selection::Signal { id })
                        } else if let Some(id) = i.route_id {
                            Some(Selection::Route { id })
                        } else {
                            infer_target_from_issue(&i.code, &i.message)
                        }
                    }
                },
                code: i.code.to_string(),
                severity: i.severity,
                message: i.message,
            })
            .collect();
        self.status = Some(format!(
            "validation: {} issue(s)",
            self.validation.items.len()
        ));
    }

    pub fn validation_counts(&self) -> (usize, usize) {
        let err = self
            .validation
            .items
            .iter()
            .filter(|i| matches!(i.severity, Severity::Error))
            .count();
        let warn = self.validation.items.len() - err;
        (err, warn)
    }

    pub fn refresh_resolved(&mut self) {
        self.resolved = resolve::resolve(&self.document.project, self.document.mode);
    }

    pub fn fit_view(&mut self) {
        if let Some((min_x, min_y, max_x, max_y)) =
            resolve::compute_bounds(&self.document.project, &self.resolved)
        {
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
            Selection::AlignmentPoint {
                alignment_id,
                point_id,
            } => {
                let a = resolve::alignment_by_id(&self.document.project, alignment_id)?;
                let p = a.points.iter().find(|p| p.id == point_id)?;
                Some((p.x_m, p.y_m))
            }
            Selection::Node { id } => self
                .resolved
                .node_positions
                .get(&id)
                .map(|p| resolve::point_xy(*p)),
            Selection::Turnout { id } => self
                .document
                .project
                .yard
                .as_ref()?
                .turnouts
                .iter()
                .find(|t| t.id == id)
                .map(|t| resolve::point_xy(t.position)),
            Selection::Signal { id } => self
                .resolved
                .signal_positions
                .get(&id)
                .and_then(|p| p.map(resolve::point_xy)),
            Selection::Alignment { id } => {
                let b = self
                    .resolved
                    .built_alignments
                    .iter()
                    .find(|(i, _)| *i == id)?
                    .1
                    .as_ref()
                    .ok()?;
                let seg = b.segments.first()?;
                let pts = crate::domain::resolve::sample_segment_points_pub(b, seg);
                let p = pts.first().copied()?;
                Some(resolve::point_xy(p))
            }
            Selection::Edge { id } => {
                let yard = self.document.project.yard.as_ref()?;
                let e = yard.topology.edge(id)?;
                let p1 = self.resolved.node_positions.get(&e.from_node).copied()?;
                let p2 = self.resolved.node_positions.get(&e.to_node).copied()?;
                let (x1, y1) = resolve::point_xy(p1);
                let (x2, y2) = resolve::point_xy(p2);
                Some(((x1 + x2) / 2.0, (y1 + y2) / 2.0))
            }
            Selection::Route { id } => {
                let yard = self.document.project.yard.as_ref()?;
                let r = yard.routes.iter().find(|r| r.id == id)?;
                let first = r.path.first().copied()?;
                self.selection_position(Selection::Edge { id: first })
            }
            _ => None,
        }
    }

    pub fn apply_edit(&mut self, cmd: edit::EditCommand) {
        match self.apply_edit_silent(cmd) {
            Ok(adjusted) => {
                if adjusted > 0 {
                    let (err, warn) = self.validation_counts();
                    self.status = Some(format!(
                        "分岐器境界の角度制約を自動適用 ({adjusted}箇所) / validation: {err} error, {warn} warning"
                    ));
                }
            }
            Err(e) => self.status = Some(format!("edit error: {e}")),
        }
    }

    /// Apply edit + constraints + resolve + validation. Returns adjusted count.
    pub fn apply_edit_silent(&mut self, cmd: edit::EditCommand) -> Result<usize, String> {
        edit::apply(&mut self.document, cmd)?;
        let adjusted = constraints::enforce_turnout_angles(&mut self.document).unwrap_or(0);
        self.refresh_resolved();
        self.run_validation();
        Ok(adjusted)
    }

    /// 分岐器ポートのNodeをドラッグした場合は、Nodeではなく分岐器本体を移動する。
    pub fn move_node_or_turnout(&mut self, node_id: u32, x_m: f64, y_m: f64) {
        let owner = self.document.project.yard.as_ref().and_then(|yard| {
            constraints::turnout_owner_of_node(yard, node_id).map(|id| {
                let t = yard.turnouts.iter().find(|t| t.id == id).unwrap();
                let tx = t.position.x.get::<uom::si::length::meter>();
                let ty = t.position.y.get::<uom::si::length::meter>();
                (id, tx, ty)
            })
        });
        if let Some((id, tx, ty)) = owner {
            let current = self
                .resolved
                .node_positions
                .get(&node_id)
                .copied()
                .map(|p| {
                    (
                        p.x.get::<uom::si::length::meter>(),
                        p.y.get::<uom::si::length::meter>(),
                    )
                });
            if let Some((cx, cy)) = current {
                self.apply_edit(edit::EditCommand::MoveTurnout {
                    id,
                    x_m: tx + (x_m - cx),
                    y_m: ty + (y_m - cy),
                });
                return;
            }
        }
        self.apply_edit(edit::EditCommand::MoveNode {
            id: node_id,
            x_m,
            y_m,
        });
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
        let Some(a) = resolve::alignment_by_id(&self.document.project, alignment_id).cloned()
        else {
            return;
        };
        let id = ids::next_point_id_global(&self.document.project).max(ids::next_point_id(&a));
        let (x_m, y_m) = a
            .points
            .last()
            .map(|p| (p.x_m + 20.0, p.y_m))
            .unwrap_or((self.viewport.center_x_m, self.viewport.center_y_m));
        self.apply_edit(edit::EditCommand::AddPoint {
            alignment_id,
            point: stacad_types::alignment::AlignmentPoint {
                id,
                x_m,
                y_m,
                radius_m: 0.0,
                transition_length_m: 0.0,
            },
        });
        self.selection = Some(Selection::AlignmentPoint {
            alignment_id,
            point_id: id,
        });
    }

    pub fn ensure_yard(&mut self) -> bool {
        if self.document.project.yard.is_none() {
            self.document.project.yard = Some(stacad_types::station_yard::StationYard {
                id: 1,
                name: Some("新規駅".to_string()),
                alignments: std::mem::take(&mut self.document.project.alignments),
                topology: Default::default(),
                turnouts: Vec::new(),
                track_circuits: Vec::new(),
                signals: Vec::new(),
                routes: Vec::new(),
            });
            self.document.mode = crate::model::project::ProjectMode::Yard;
            self.document.dirty = true;
            self.refresh_resolved();
        }
        self.document.project.yard.is_some()
    }

    pub fn add_node(&mut self) {
        if !self.ensure_yard() {
            return;
        }
        let yard = self.document.project.yard.as_ref().unwrap();
        let id = ids::next_node_id(yard);
        let (x, y) = (self.viewport.center_x_m, self.viewport.center_y_m);
        let node = stacad_types::topology::Node {
            id,
            kind: stacad_types::topology::NodeKind::Endpoint,
            position: Some(stacad_types::point::Point2::new(
                uom::si::f64::Length::new::<uom::si::length::meter>(x),
                uom::si::f64::Length::new::<uom::si::length::meter>(y),
            )),
            name: Some(format!("Node {id}")),
        };
        self.apply_edit(edit::EditCommand::AddNode(node));
        self.selection = Some(Selection::Node { id });
    }

    pub fn add_edge(&mut self) {
        if !self.ensure_yard() {
            return;
        }
        let yard = self.document.project.yard.as_ref().unwrap();
        let mut nodes: Vec<u32> = yard.topology.nodes.iter().map(|n| n.id).collect();
        nodes.sort();
        if nodes.len() < 2 {
            self.status = Some("Edge追加には2つ以上のNodeが必要です".to_string());
            return;
        }
        let (from_node, to_node) = (nodes[nodes.len() - 2], nodes[nodes.len() - 1]);
        let id = ids::next_edge_id(yard);
        let edge = stacad_types::topology::Edge {
            id,
            name: Some(format!("Edge {id}")),
            from_node,
            to_node,
            alignment_id: None,
            start_kp_m: 0.0,
            end_kp_m: 100.0,
            length_m: None,
        };
        self.apply_edit(edit::EditCommand::AddEdge(edge));
        self.selection = Some(Selection::Edge { id });
    }

    pub fn add_turnout(&mut self) {
        let (x, y) = (self.viewport.center_x_m, self.viewport.center_y_m);
        self.place_turnout_at(x, y);
    }

    pub fn place_turnout_at(&mut self, x_m: f64, y_m: f64) {
        if !self.ensure_yard() {
            return;
        }
        let yard = self.document.project.yard.as_ref().unwrap();
        let id = ids::next_turnout_id(yard);
        let mut next_node = ids::next_node_id(yard);
        let next_port = ids::next_port_id(yard);
        let common = next_node;
        next_node += 1;
        let normal = next_node;
        next_node += 1;
        let reverse = next_node;
        let pos = stacad_types::point::Point2::new(
            uom::si::f64::Length::new::<uom::si::length::meter>(x_m),
            uom::si::f64::Length::new::<uom::si::length::meter>(y_m),
        );
        let t = stacad_types::turnout::Turnout {
            id,
            name: Some(format!("Turnout {id}")),
            position: pos,
            angle: 0.0,
            number: 12.0,
            branch_ratio: 1.0,
            ports: Some(stacad_types::turnout::TurnoutPorts {
                common,
                normal,
                reverse,
            }),
            branch_side: Some(1.0),
        };
        // derive node positions from turnout geometry for initial placement
        let geom = t.geometry(stacad_types::turnout::JAPANESE_GAUGE_M, 1.0);
        let nodes = vec![
            stacad_types::topology::Node {
                id: common,
                kind: stacad_types::topology::NodeKind::Junction,
                position: Some(geom.common),
                name: Some(format!("T{id} common")),
            },
            stacad_types::topology::Node {
                id: normal,
                kind: stacad_types::topology::NodeKind::Junction,
                position: Some(geom.normal),
                name: Some(format!("T{id} normal")),
            },
            stacad_types::topology::Node {
                id: reverse,
                kind: stacad_types::topology::NodeKind::Junction,
                position: Some(geom.reverse),
                name: Some(format!("T{id} reverse")),
            },
        ];
        let ports = vec![
            stacad_types::topology::Port {
                id: next_port,
                owner_kind: stacad_types::topology::PortOwnerKind::Turnout,
                owner_id: id,
                name: "common".to_string(),
                node_id: common,
            },
            stacad_types::topology::Port {
                id: next_port + 1,
                owner_kind: stacad_types::topology::PortOwnerKind::Turnout,
                owner_id: id,
                name: "normal".to_string(),
                node_id: normal,
            },
            stacad_types::topology::Port {
                id: next_port + 2,
                owner_kind: stacad_types::topology::PortOwnerKind::Turnout,
                owner_id: id,
                name: "reverse".to_string(),
                node_id: reverse,
            },
        ];
        self.apply_edit(edit::EditCommand::AddTurnout(t));
        for node in nodes {
            let _ = self.apply_edit_silent(edit::EditCommand::AddNode(node));
        }
        for port in ports {
            let _ = self.apply_edit_silent(edit::EditCommand::AddPort(port));
        }
        self.refresh_resolved();
        self.run_validation();
        self.selection = Some(Selection::Turnout { id });
        self.status = Some(format!(
            "分岐器 #{id} を配置しました（ポートNode/Portを自動生成）"
        ));
    }

    pub fn add_signal(&mut self) {
        if !self.ensure_yard() {
            return;
        }
        let yard = self.document.project.yard.as_ref().unwrap();
        let Some(edge) = yard.topology.edges.first().cloned() else {
            self.status = Some("Signal追加には線路(Edge)が必要です".to_string());
            return;
        };
        let (x, y) = (self.viewport.center_x_m, self.viewport.center_y_m);
        self.place_signal_on_edge(edge.id, x, y);
    }

    pub fn place_signal_on_edge(&mut self, edge_id: u32, world_x_m: f64, world_y_m: f64) {
        if !self.ensure_yard() {
            return;
        }
        let yard = self.document.project.yard.as_ref().unwrap();
        let Some(edge) = yard.topology.edge(edge_id).cloned() else {
            return;
        };
        let id = ids::next_signal_id(yard);
        let offset_m = self
            .offset_on_edge(&edge, world_x_m, world_y_m)
            .unwrap_or(0.0)
            .clamp(0.0, edge.length_m().max(0.0));
        let s = stacad_types::signal::Signal {
            id,
            name: Some(format!("Signal {id}")),
            kind: stacad_types::signal::SignalKind::Home,
            location: stacad_types::signal::TrackLocation { edge_id, offset_m },
            direction: stacad_types::signal::Direction::Forward,
            aspects: vec![
                stacad_types::signal::SignalAspect::G,
                stacad_types::signal::SignalAspect::R,
            ],
        };
        self.apply_edit(edit::EditCommand::AddSignal(s));
        self.selection = Some(Selection::Signal { id });
        self.status = Some(format!(
            "信号 #{id} を Edge #{edge_id} 上 offset {:.1}m に配置しました",
            offset_m
        ));
    }

    pub fn add_track_circuit(&mut self) {
        if !self.ensure_yard() {
            return;
        }
        let yard = self.document.project.yard.as_ref().unwrap();
        let Some(edge) = yard.topology.edges.first().cloned() else {
            self.status = Some("TrackCircuit追加には線路(Edge)が必要です".to_string());
            return;
        };
        self.place_track_circuit_on_edge(edge.id);
    }

    pub fn place_track_circuit_on_edge(&mut self, edge_id: u32) {
        if !self.ensure_yard() {
            return;
        }
        let yard = self.document.project.yard.as_ref().unwrap();
        let Some(edge) = yard.topology.edge(edge_id).cloned() else {
            self.status = Some("線路が見つかりません".to_string());
            return;
        };
        let id = ids::next_track_circuit_id(yard);
        let len = edge.length_m();
        let tc = stacad_types::track_circuit::TrackCircuit {
            id,
            name: Some(format!("TC {id}")),
            kind: stacad_types::track_circuit::TrackCircuitKind::Berth,
            ranges: vec![stacad_types::track_circuit::TrackCircuitSegment::Edge(
                stacad_types::track_circuit::TrackRange {
                    edge_id: edge.id,
                    from_m: 0.0,
                    to_m: len.max(1.0),
                },
            )],
        };
        self.apply_edit(edit::EditCommand::AddTrackCircuit(tc));
        self.selection = Some(Selection::TrackCircuit { id });
        self.status = Some(format!("軌道回路 #{id} を Edge #{edge_id} に配置しました"));
    }

    pub fn add_route(&mut self) {
        if !self.ensure_yard() {
            return;
        }
        let yard = self.document.project.yard.as_ref().unwrap();
        let Some(signal) = yard.signals.first() else {
            self.status = Some("Route追加にはSignalが必要です".to_string());
            return;
        };
        let id = ids::next_route_id(yard);
        let path = yard
            .topology
            .edges
            .first()
            .map(|e| vec![e.id])
            .unwrap_or_default();
        let route = stacad_types::route::Route {
            id,
            name: format!("R{id}"),
            kind: stacad_types::route::RouteKind::Home,
            start_signal: signal.id,
            end: stacad_types::route::RouteEnd::TrackEnd {
                node_id: yard.topology.nodes.last().map(|n| n.id).unwrap_or(0),
            },
            path,
            turnout_positions: Vec::new(),
            signal_controls: Vec::new(),
            conflicts: Vec::new(),
            approach_lock: None,
        };
        self.apply_edit(edit::EditCommand::AddRoute(route));
        self.selection = Some(Selection::Route { id });
    }

    pub fn request_delete_selection(&mut self) {
        let Some(sel) = self.selection else {
            return;
        };
        let refs = self.reference_count(sel);
        if refs > 0 {
            self.pending_delete = Some((sel, refs));
            self.status = Some(format!(
                "{} は {} 件から参照されています",
                sel.label(),
                refs
            ));
        } else {
            self.delete_selection_confirmed(sel);
        }
    }

    pub fn confirm_pending_delete(&mut self) {
        if let Some((sel, _)) = self.pending_delete.take() {
            self.delete_selection_confirmed(sel);
        }
    }

    pub fn cancel_pending_delete(&mut self) {
        self.pending_delete = None;
    }

    fn delete_selection_confirmed(&mut self, sel: Selection) {
        let cmd = match sel {
            Selection::Alignment { id } => edit::EditCommand::RemoveAlignment { id },
            Selection::AlignmentPoint {
                alignment_id,
                point_id,
            } => edit::EditCommand::RemovePoint {
                alignment_id,
                point_id,
            },
            Selection::Node { id } => edit::EditCommand::RemoveNode { id },
            Selection::Edge { id } => edit::EditCommand::RemoveEdge { id },
            Selection::Turnout { id } => edit::EditCommand::RemoveTurnout { id },
            Selection::TrackCircuit { id } => edit::EditCommand::RemoveTrackCircuit { id },
            Selection::Signal { id } => edit::EditCommand::RemoveSignal { id },
            Selection::Route { id } => edit::EditCommand::RemoveRoute { id },
            Selection::Port { .. } => return,
        };
        self.apply_edit(cmd);
        self.selection = None;
        self.status = Some("削除しました".to_string());
    }

    fn reference_count(&self, sel: Selection) -> usize {
        let Some(yard) = &self.document.project.yard else {
            return 0;
        };
        match sel {
            Selection::Node { id } => {
                yard.topology
                    .edges
                    .iter()
                    .filter(|e| e.from_node == id || e.to_node == id)
                    .count()
                    + yard
                        .topology
                        .ports
                        .iter()
                        .filter(|p| p.node_id == id)
                        .count()
            }
            Selection::Edge { id } => {
                yard.track_circuits
                    .iter()
                    .flat_map(|t| &t.ranges)
                    .filter(|r| matches!(r, stacad_types::track_circuit::TrackCircuitSegment::Edge(e) if e.edge_id == id))
                    .count()
                    + yard
                        .signals
                        .iter()
                        .filter(|s| s.location.edge_id == id)
                        .count()
                    + yard.routes.iter().filter(|r| r.path.contains(&id)).count()
            }
            Selection::Alignment { id } => yard
                .topology
                .edges
                .iter()
                .filter(|e| e.alignment_id == Some(id))
                .count(),
            Selection::Turnout { id } => {
                yard.topology
                    .ports
                    .iter()
                    .filter(|p| p.owner_id == id)
                    .count()
                    + yard
                        .routes
                        .iter()
                        .flat_map(|r| &r.turnout_positions)
                        .filter(|tp| tp.turnout_id == id)
                        .count()
            }
            _ => 0,
        }
    }

    pub fn append_edge_to_route(&mut self, route_id: u32, edge_id: u32) {
        let Some(yard) = &self.document.project.yard else {
            return;
        };
        let Some(mut route) = yard.routes.iter().find(|r| r.id == route_id).cloned() else {
            return;
        };
        if route.path.last().copied() == Some(edge_id) {
            return;
        }
        route.path.push(edge_id);
        self.apply_edit(edit::EditCommand::SetRoute {
            id: route.id,
            route,
        });
        self.selection = Some(Selection::Route { id: route_id });
        self.status = Some(format!(
            "Route #{route_id} に Edge #{edge_id} を追加しました"
        ));
    }

    pub fn snap(&self, v: f64) -> f64 {
        if let Some(s) = self.display.snap_grid_m {
            if s > 0.0 {
                return (v / s).round() * s;
            }
        }
        v
    }

    fn offset_on_edge(
        &self,
        edge: &stacad_types::topology::Edge,
        world_x_m: f64,
        world_y_m: f64,
    ) -> Option<f64> {
        let yard = self.document.project.yard.as_ref()?;
        let p1 = self
            .resolved
            .node_positions
            .get(&edge.from_node)
            .copied()
            .or_else(|| yard.topology.node(edge.from_node).and_then(|n| n.position))?;
        let p2 = self
            .resolved
            .node_positions
            .get(&edge.to_node)
            .copied()
            .or_else(|| yard.topology.node(edge.to_node).and_then(|n| n.position))?;
        let (x1, y1) = resolve::point_xy(p1);
        let (x2, y2) = resolve::point_xy(p2);
        let vx = x2 - x1;
        let vy = y2 - y1;
        let len2 = vx * vx + vy * vy;
        if len2 <= 1e-9 {
            return Some(0.0);
        }
        let t = (((world_x_m - x1) * vx + (world_y_m - y1) * vy) / len2).clamp(0.0, 1.0);
        Some(edge.length_m() * t)
    }

    pub fn handle_connect_click(&mut self, hit: Option<Selection>, x_m: f64, y_m: f64) {
        if !self.ensure_yard() {
            return;
        }
        let endpoint = self.pick_endpoint(hit, x_m, y_m);
        match self.pending_connect_from {
            None => {
                self.pending_connect_from = Some(endpoint);
                self.status = Some(
                    "線路作成: 終点をクリックしてください（分岐器ポート/端点/空白）".to_string(),
                );
            }
            Some(from) => {
                self.pending_connect_from = None;
                if let Err(e) = self.create_connected_track(from, endpoint) {
                    self.status = Some(format!("線路作成エラー: {e}"));
                }
            }
        }
    }

    fn pick_endpoint(&self, hit: Option<Selection>, x_m: f64, y_m: f64) -> EndpointPick {
        if let Some(Selection::Node { id }) = hit {
            return EndpointPick::Node(id);
        }
        if let Some(Selection::Turnout { id }) = hit {
            if let Some(node_id) = self.nearest_turnout_port_node(id, x_m, y_m) {
                return EndpointPick::Node(node_id);
            }
        }
        if let Some(node_id) =
            self.nearest_node(x_m, y_m, 8.0 / self.viewport.scale_px_per_m.max(0.001))
        {
            return EndpointPick::Node(node_id);
        }
        EndpointPick::NewPoint { x_m, y_m }
    }

    fn nearest_turnout_port_node(&self, turnout_id: u32, x_m: f64, y_m: f64) -> Option<u32> {
        let yard = self.document.project.yard.as_ref()?;
        let t = yard.turnouts.iter().find(|t| t.id == turnout_id)?;
        let ports = t.ports.as_ref()?;
        [ports.common, ports.normal, ports.reverse]
            .into_iter()
            .min_by(|a, b| {
                let da = self.node_distance2(*a, x_m, y_m).unwrap_or(f64::INFINITY);
                let db = self.node_distance2(*b, x_m, y_m).unwrap_or(f64::INFINITY);
                da.total_cmp(&db)
            })
    }

    fn nearest_node(&self, x_m: f64, y_m: f64, max_dist_m: f64) -> Option<u32> {
        let mut best: Option<(f64, u32)> = None;
        for (id, p) in &self.resolved.node_positions {
            let (nx, ny) = resolve::point_xy(*p);
            let d2 = (nx - x_m).powi(2) + (ny - y_m).powi(2);
            if d2.sqrt() <= max_dist_m && best.map(|(bd, _)| d2 < bd).unwrap_or(true) {
                best = Some((d2, *id));
            }
        }
        best.map(|(_, id)| id)
    }

    fn node_distance2(&self, node_id: u32, x_m: f64, y_m: f64) -> Option<f64> {
        let p = self.resolved.node_positions.get(&node_id).copied()?;
        let (nx, ny) = resolve::point_xy(p);
        Some((nx - x_m).powi(2) + (ny - y_m).powi(2))
    }

    fn create_connected_track(
        &mut self,
        from: EndpointPick,
        to: EndpointPick,
    ) -> Result<(), String> {
        if !self.ensure_yard() {
            return Err("yard required".into());
        }
        let mut created_nodes: Vec<stacad_types::topology::Node> = Vec::new();
        let (from_node, x1, y1) = self.resolve_or_create_endpoint(from, &mut created_nodes)?;
        let (to_node, x2, y2) = self.resolve_or_create_endpoint(to, &mut created_nodes)?;
        if from_node == to_node {
            return Err("始点と終点が同じNodeです".into());
        }
        let yard = self.document.project.yard.as_ref().unwrap();
        let edge_id = ids::next_edge_id(yard);
        let alignment_id = ids::next_alignment_id(&self.document.project);
        let len = ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt().max(1.0);

        for node in created_nodes {
            edit::apply(&mut self.document, edit::EditCommand::AddNode(node))?;
        }
        edit::apply(
            &mut self.document,
            edit::EditCommand::AddAlignment { id: alignment_id },
        )?;
        edit::apply(
            &mut self.document,
            edit::EditCommand::SetAlignmentName {
                id: alignment_id,
                name: Some(format!("線路 {alignment_id}")),
            },
        )?;
        // 端点2点の直線ジオメトリを与える（詳細モードで後からIP追加可能）
        {
            let aligns = if let Some(yard) = &mut self.document.project.yard {
                if yard.alignments.is_empty() && !self.document.project.alignments.is_empty() {
                    &mut self.document.project.alignments
                } else {
                    &mut yard.alignments
                }
            } else {
                &mut self.document.project.alignments
            };
            if let Some(dst) = aligns.iter_mut().find(|x| x.id == alignment_id) {
                dst.start_kp_m = 0.0;
                dst.points = vec![
                    stacad_types::alignment::AlignmentPoint {
                        id: 1,
                        x_m: x1,
                        y_m: y1,
                        radius_m: 0.0,
                        transition_length_m: 0.0,
                    },
                    stacad_types::alignment::AlignmentPoint {
                        id: 2,
                        x_m: x2,
                        y_m: y2,
                        radius_m: 0.0,
                        transition_length_m: 0.0,
                    },
                ];
            }
        }
        let edge = stacad_types::topology::Edge {
            id: edge_id,
            name: Some(format!("Edge {edge_id}")),
            from_node,
            to_node,
            alignment_id: Some(alignment_id),
            start_kp_m: 0.0,
            end_kp_m: len,
            length_m: Some(len),
        };
        edit::apply(&mut self.document, edit::EditCommand::AddEdge(edge))?;
        let adjusted = constraints::enforce_turnout_angles(&mut self.document).unwrap_or(0);
        self.document.dirty = true;
        self.refresh_resolved();
        self.run_validation();
        self.selection = Some(Selection::Edge { id: edge_id });
        let (err, warn) = self.validation_counts();
        self.status = Some(format!(
            "線路を作成しました (Edge #{edge_id}, Alignment #{alignment_id}, {:.1}m) / validation: {err} error, {warn} warning{}",
            len,
            if adjusted > 0 {
                format!(", 角度制約{adjusted}件")
            } else {
                String::new()
            }
        ));
        Ok(())
    }

    fn resolve_or_create_endpoint(
        &self,
        ep: EndpointPick,
        created: &mut Vec<stacad_types::topology::Node>,
    ) -> Result<(u32, f64, f64), String> {
        match ep {
            EndpointPick::Node(id) => {
                let (x, y) = self
                    .node_xy(id)
                    .ok_or("選択したNodeの座標が解決できません")?;
                Ok((id, x, y))
            }
            EndpointPick::NewPoint { x_m, y_m } => {
                let yard = self.document.project.yard.as_ref().ok_or("yard required")?;
                let mut id = ids::next_node_id(yard);
                while yard.topology.nodes.iter().any(|n| n.id == id)
                    || created.iter().any(|n| n.id == id)
                {
                    id += 1;
                }
                created.push(stacad_types::topology::Node {
                    id,
                    kind: stacad_types::topology::NodeKind::Endpoint,
                    position: Some(stacad_types::point::Point2::new(
                        uom::si::f64::Length::new::<uom::si::length::meter>(x_m),
                        uom::si::f64::Length::new::<uom::si::length::meter>(y_m),
                    )),
                    name: Some(format!("Node {id}")),
                });
                Ok((id, x_m, y_m))
            }
        }
    }

    fn node_xy(&self, node_id: u32) -> Option<(f64, f64)> {
        self.resolved
            .node_positions
            .get(&node_id)
            .copied()
            .map(resolve::point_xy)
            .or_else(|| {
                let yard = self.document.project.yard.as_ref()?;
                yard.topology
                    .node(node_id)
                    .and_then(|n| n.position)
                    .map(resolve::point_xy)
            })
    }
}

fn infer_target_from_issue(code: &str, message: &str) -> Option<Selection> {
    let lower = message.to_lowercase();
    let id = |key: &str| -> Option<u32> {
        let idx = lower.find(key)?;
        let rest = &lower[idx + key.len()..];
        let digits: String = rest
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        digits.parse().ok()
    };
    match code {
        "E_TOPO_DUPLICATE_NODE"
        | "E_TOPO_MISSING_FROM_NODE"
        | "E_TOPO_MISSING_TO_NODE"
        | "E_TOPO_SAME_END_NODE"
        | "E_TURNOUT_PORT_NODE_NOT_FOUND" => id("node ").map(|id| Selection::Node { id }),
        "E_TOPO_DUPLICATE_EDGE" | "E_TOPO_INVALID_LENGTH" => {
            id("edge ").map(|id| Selection::Edge { id })
        }
        "E_TOPO_DUPLICATE_PORT" | "E_TOPO_MISSING_PORT_NODE" => {
            id("port ").map(|id| Selection::Port { id })
        }
        "E_TURNOUT_ID_DUPLICATE"
        | "E_TURNOUT_NUMBER_INVALID"
        | "E_TURNOUT_BRANCH_RATIO_INVALID"
        | "E_TURNOUT_PORT_DUP_NODE"
        | "E_TURNOUT_PORT_MISMATCH" => id("turnout ").map(|id| Selection::Turnout { id }),
        "E_SIGNAL_EDGE_NOT_FOUND" | "E_SIGNAL_OFFSET_OUT_OF_RANGE" => {
            id("signal ").map(|id| Selection::Signal { id })
        }
        "E_TC_EDGE_NOT_FOUND" => id("track circuit ")
            .or_else(|| id("trackcircuit "))
            .map(|id| Selection::TrackCircuit { id }),
        "E_ROUTE_SIGNAL_NOT_FOUND" | "E_ROUTE_EDGE_NOT_FOUND" | "E_ROUTE_EMPTY_PATH" => {
            id("route ").map(|id| Selection::Route { id })
        }
        _ => {
            if let Some(id) = id("turnout ") {
                return Some(Selection::Turnout { id });
            }
            if let Some(id) = id("edge ") {
                return Some(Selection::Edge { id });
            }
            if let Some(id) = id("node ") {
                return Some(Selection::Node { id });
            }
            None
        }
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
        egui::SidePanel::left("nav")
            .resizable(true)
            .default_width(260.0)
            .show(ctx, |ui| {
                view::nav::show(ui, self);
            });
        egui::SidePanel::right("inspector")
            .resizable(true)
            .default_width(340.0)
            .show(ctx, |ui| {
                view::inspector::show(ui, self);
                ui.separator();
                view::validation_panel::show(ui, self);
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            view::canvas::show(ui, self);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app() -> StacadApp {
        let mut app = StacadApp::default();
        app.open_path(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../examples/station-yard.json"
        )));
        app
    }

    fn has_angle_error(app: &StacadApp) -> bool {
        app.validation
            .items
            .iter()
            .any(|i| i.code == "E_TURNOUT_ALIGNMENT_ANGLE_MISMATCH")
    }

    #[test]
    fn dragging_turnout_port_node_moves_turnout_and_keeps_angle() {
        let mut app = sample_app();
        assert!(!has_angle_error(&app));

        let before = app.resolved.node_positions[&2];
        let (x, y) = resolve::point_xy(before);
        app.move_node_or_turnout(2, x + 5.0, y + 10.0);

        assert!(!has_angle_error(&app));
        let t = &app.document.project.yard.as_ref().unwrap().turnouts[0];
        assert!((t.position.x.get::<uom::si::length::meter>() - 5.0).abs() < 1e-6);
        assert!((t.position.y.get::<uom::si::length::meter>() - 10.0).abs() < 1e-6);
    }
}
