#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Selection {
    Alignment { id: u32 },
    AlignmentPoint { alignment_id: u32, point_id: u32 },
    Node { id: u32 },
    Edge { id: u32 },
    Port { id: u32 },
    Turnout { id: u32 },
    TrackCircuit { id: u32 },
    Signal { id: u32 },
    Route { id: u32 },
}

impl Selection {
    pub fn label(&self) -> String {
        match *self {
            Selection::Alignment { id } => format!("Alignment #{id}"),
            Selection::AlignmentPoint {
                alignment_id,
                point_id,
            } => {
                format!("IP #{point_id} (Alignment #{alignment_id})")
            }
            Selection::Node { id } => format!("Node #{id}"),
            Selection::Edge { id } => format!("Edge #{id}"),
            Selection::Port { id } => format!("Port #{id}"),
            Selection::Turnout { id } => format!("Turnout #{id}"),
            Selection::TrackCircuit { id } => format!("TrackCircuit #{id}"),
            Selection::Signal { id } => format!("Signal #{id}"),
            Selection::Route { id } => format!("Route #{id}"),
        }
    }
}
