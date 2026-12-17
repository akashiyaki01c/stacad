#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiMode {
    Standard,
    Detail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolMode {
    Select,
    PlaceTurnout,
    ConnectTrack,
    PlaceSignal,
    PlaceTrackCircuit,
    RouteEdit,
}

#[derive(Clone, Debug)]
pub struct DisplayOptions {
    pub show_grid: bool,
    pub grid_m: f64,
    pub show_alignments: bool,
    pub show_nodes: bool,
    pub show_edges: bool,
    pub show_turnouts: bool,
    pub show_track_circuits: bool,
    pub show_signals: bool,
    pub show_routes: bool,
    pub show_labels: bool,
    pub snap_grid_m: Option<f64>,
    pub ui_mode: UiMode,
}

impl Default for DisplayOptions {
    fn default() -> Self {
        Self {
            show_grid: true,
            grid_m: 20.0,
            show_alignments: true,
            show_nodes: false,
            show_edges: true,
            show_turnouts: true,
            show_track_circuits: true,
            show_signals: true,
            show_routes: true,
            show_labels: true,
            snap_grid_m: Some(1.0),
            ui_mode: UiMode::Standard,
        }
    }
}
