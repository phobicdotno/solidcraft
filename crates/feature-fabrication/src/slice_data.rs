//! The data of Slice for Laser / CNC: a flat part's outline, the settings of a slicing and of the
//! sheets, the parts and warnings a slicing answers with, and the limits of the settings.
//!
//! Choices and tables only: no geometry is computed here.

use serde::{Deserialize, Serialize};

/// A point in a flat part's own 2D frame (mm).
pub type P2 = [f64; 2];

/// A closed ring of points (the closing point not repeated) or an open polyline.
pub type Ring = Vec<P2>;

/// One connected piece of material: its outline (counter-clockwise) and its holes (clockwise).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    /// The outline, counter-clockwise.
    pub outer: Ring,
    /// The holes, clockwise.
    pub holes: Vec<Ring>,
}

impl Shape {
    /// The outline, then the holes.
    pub fn rings(&self) -> impl Iterator<Item = &Ring> {
        std::iter::once(&self.outer).chain(&self.holes)
    }
}

/// Material in a plane: disjoint shapes.
pub type Region = Vec<Shape>;

/// How the model is built back up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// Glued layers.
    #[default]
    Stacked,
    /// Slices on a rod with spacer rings.
    Rod,
    /// Upright slices in a base plate.
    Base,
    /// Upright slices in a back plate.
    Back,
    /// Two interlocking sets of slices.
    Waffle,
}

/// What happens to a slice's loose pieces: those that are not its main (largest) piece and
/// that nothing holds (in a waffle, a piece that crosses or borders another slice's slot is
/// held).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Loose {
    /// Kept, each a part of its own, with a [`Warning::FallsApart`].
    #[default]
    Keep,
    /// Loose pieces smaller than `area` (mm²) are dropped.
    DropBelow {
        /// The smallest loose piece kept (mm², above 0).
        area: f64,
    },
    /// Every loose piece is dropped.
    DropAll,
}

/// A model axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Axis {
    /// X.
    X,
    /// Y.
    Y,
    /// Z.
    #[default]
    Z,
}

/// The axis's letter, as in the warnings ("X").
impl std::fmt::Display for Axis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Axis::X => "X",
            Axis::Y => "Y",
            Axis::Z => "Z",
        })
    }
}

impl Axis {
    /// The index of the axis in a point `[x, y, z]`.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        }
    }

    /// The plane normal and the slice's 2D directions `(n, u, v)` for slices across this axis,
    /// with `u x v = n` so parts are never mirrored: X slices have `(u, v) = (y, z)`, Y slices
    /// `(x, z)` (seen from -Y), Z slices `(x, y)`.
    #[must_use]
    pub fn directions(self) -> ([f64; 3], [f64; 3], [f64; 3]) {
        match self {
            Axis::X => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            Axis::Y => ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            Axis::Z => ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        }
    }

    /// The frame of the slice at `c` along this axis.
    #[must_use]
    pub fn frame(self, c: f64) -> Frame {
        let (n, u, v) = self.directions();
        let mut origin = [0.0; 3];
        if let Some(o) = origin.get_mut(self.index()) {
            *o = c;
        }
        Frame { origin, u, v, n }
    }
}

/// The settings of a slicing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FabSettings {
    /// How the model is built back up.
    pub style: Style,
    /// The slicing axis: the stacking direction for stacked layers, the rod's direction for
    /// rod slices, the slicing axis of base and back plates (X or Y). Waffles always slice
    /// across X and Y.
    pub axis: Axis,
    /// The sheet thickness (mm, > 0).
    pub thickness: f64,
    /// Centre-to-centre distance of upright or rod slices (mm); 0 for automatic.
    pub spacing: f64,
    /// The number of upright or rod slices; overrides `spacing` when above 0.
    pub count: u32,
    /// The total play between a slot and the sheet in it, and between a hole and its rod or
    /// dowel: a slot is the thickness plus this wide (mm, >= 0).
    pub play: f64,
    /// The rod's diameter (mm).
    pub rod_diameter: f64,
    /// The rod's position in slice coordinates; `None` for the middle of the slices.
    pub rod_at: Option<P2>,
    /// Stacked: alignment holes through every layer (0 for none).
    pub dowels: u32,
    /// The dowels' diameter (mm).
    pub dowel_diameter: f64,
    /// Material kept around holes, and the width of spacer rings (mm).
    pub wall: f64,
    /// How far a base or back plate reaches past the slices (mm), at least; the plate grows to
    /// hold the slice numbers.
    pub plate_margin: f64,
    /// Stacked: engrave where the smaller neighbouring layer goes.
    pub guide_outline: bool,
    /// Pieces smaller than this (mm²) are dropped.
    pub min_area: f64,
    /// How far section outlines may stray from the model's exact section (mm).
    pub chord: f64,
    /// Mesh bodies: open gaps in the mesh up to this wide (mm) are closed with straight lines,
    /// 0 never; `None` for automatic (5 % of the mesh's largest side, at least 1 mm).
    #[serde(default)]
    pub mesh_gap: Option<f64>,
    /// What happens to loose pieces; dropped ones are named in a
    /// [`Warning::LoosePiecesDropped`].
    #[serde(default)]
    pub loose: Loose,
}

/// The most slices one set may have.
pub const MAX_SLICES: usize = 500;

/// Where a flat part sits in the model: its 2D `(x, y)` is `origin + x u + y v`, and the sheet's
/// thickness is centred on that plane along `n`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    /// The point 2D `(0, 0)` maps to.
    pub origin: [f64; 3],
    /// The 3D direction of the part's x.
    pub u: [f64; 3],
    /// The 3D direction of the part's y.
    pub v: [f64; 3],
    /// The sheet's normal, `u x v`.
    pub n: [f64; 3],
}

/// What a part is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartKind {
    /// A slice of the model.
    Slice,
    /// A base or back plate.
    Plate,
    /// A spacer ring between rod slices.
    Spacer,
}

/// Text engraved at a point of a part: centred on `at`'s x, its baseline at `at`'s y.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    /// The text.
    pub text: String,
    /// Where it goes.
    pub at: P2,
    /// Its capital height (mm).
    pub height: f64,
}

/// One flat part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FabPart {
    /// Its name, engraved on it: `L1`, `S3`, `X2`, `S4b` (a slice that falls apart), `Base plate`.
    pub name: String,
    /// What it is.
    pub kind: PartKind,
    /// Its material in its own 2D frame.
    pub shape: Shape,
    /// Where it sits (the first copy for spacers).
    pub frame: Frame,
    /// Lines engraved on it (open polylines): where a neighbouring layer goes.
    pub engrave: Vec<Ring>,
    /// Text engraved on it: slot numbers on a plate.
    pub marks: Vec<Mark>,
    /// How many are cut.
    pub copies: u32,
    /// Where each copy goes, when there are several (spacers).
    pub places: Vec<Frame>,
}

/// Something about a slicing the user should know; the result is still usable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Warning {
    /// The slice across `axis` at `at` has no material and was left out.
    NoMaterial {
        /// The slicing axis.
        axis: Axis,
        /// The slice's position along it (mm).
        at: f64,
    },
    /// The part falls apart into `pieces` pieces, named with a, b, c...
    FallsApart {
        /// The slice's name.
        part: String,
        /// How many pieces.
        pieces: usize,
    },
    /// The [`FabSettings::loose`] setting dropped `pieces` loose pieces, `area` mm² in all,
    /// from the slice `part`.
    LoosePiecesDropped {
        /// The slice's name.
        part: String,
        /// How many pieces were dropped.
        pieces: usize,
        /// Their area together (mm²).
        area: f64,
    },
    /// Only `placed` of `wanted` dowel holes found room in every layer.
    DowelsShort {
        /// Holes placed.
        placed: u32,
        /// Holes asked for.
        wanted: u32,
    },
    /// The rod misses the slice's material, so it got a hub around the rod and a bridge.
    RodHub {
        /// The slice.
        part: String,
    },
    /// The gaps between rod slices are not a whole number of sheets: spacers are not exact.
    GapsNotWhole {
        /// The sheet thickness (mm).
        thickness: f64,
    },
    /// The two sets of waffle slices never cross: nothing holds them together.
    NeverCross,
    /// The stacked layers are a whole number of sheets and cover less than the body's length
    /// along the axis: the rest, half at each end, is left out.
    NotCovered {
        /// The slicing axis.
        axis: Axis,
        /// The number of layers.
        layers: usize,
        /// The length the layers cover (mm).
        covered: f64,
        /// The body's length along the axis (mm).
        length: f64,
    },
    /// The mesh had defects the slicing worked around (each count above 0 is one clause).
    MeshRepaired {
        /// Duplicate triangles ignored.
        duplicates: usize,
        /// Degenerate triangles ignored.
        degenerate: usize,
        /// Edges shared by more than two triangles.
        non_manifold_edges: usize,
        /// Edges used by one triangle only (the borders of holes).
        open_edges: usize,
    },
    /// The mesh is open where the slice across `axis` at `at` crosses it: `gaps` gaps, the
    /// widest `widest` mm, were closed with straight lines.
    GapsClosed {
        /// The slicing axis.
        axis: Axis,
        /// The slice's position along it (mm).
        at: f64,
        /// How many gaps were closed.
        gaps: usize,
        /// The widest of them (mm).
        widest: f64,
    },
}

/// A slicing: its parts and what to know about them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FabResult {
    /// The parts.
    pub parts: Vec<FabPart>,
    /// The warnings, in the order they arose.
    pub warnings: Vec<Warning>,
    /// The sheet thickness the parts are cut from (mm).
    pub thickness: f64,
}

impl FabResult {
    /// The number of parts cut, copies counted.
    #[must_use]
    pub fn count(&self) -> u64 {
        self.parts.iter().map(|p| u64::from(p.copies)).sum()
    }
}

/// The most dowel holes a stack may have.
pub const MAX_DOWELS: u32 = 64;


/// The most spacer rings a rod may carry.
pub const MAX_SPACERS: u64 = 100_000;

/// The most parts one slicing may give.
pub const MAX_PARTS: usize = 20_000;

/// The machine that cuts the parts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Machine {
    /// A laser cutter burning a kerf of `kerf` mm.
    Laser {
        /// The width of the line the beam burns (mm).
        kerf: f64,
    },
    /// A CNC router with a bit of `tool_diameter` mm.
    Router {
        /// The bit's diameter (mm).
        tool_diameter: f64,
    },
}

/// The sheets and the machine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetSettings {
    /// Sheet width (mm).
    pub width: f64,
    /// Sheet height (mm).
    pub height: f64,
    /// The least distance between the paths the machine follows round two parts (mm): for a
    /// laser between the burnt outlines, for a router between the bit's paths, so the parts
    /// themselves end up the bit's diameter further apart.
    pub gap: f64,
    /// The least distance from the sheet's edge to the path the machine follows round a part
    /// (mm), as `gap` measures: for a laser to the burnt outline, for a router to the bit's path,
    /// so a router's parts sit half the bit's diameter further in.
    pub margin: f64,
    /// The machine.
    pub machine: Machine,
    /// Engrave each part's name on it where the name fits.
    pub labels: bool,
    /// The capital height of the names (mm).
    pub label_height: f64,
}

/// A part ready to cut: its outline and holes as the machine follows them, and its engraving.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Finished {
    /// The part's name.
    pub name: String,
    /// What it is.
    pub kind: PartKind,
    /// What is cut.
    pub shape: Shape,
    /// What is engraved (open polylines).
    pub engrave: Vec<Ring>,
}

/// One sheet of parts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    /// Closed rings to cut, in sheet coordinates (origin at the sheet's lower-left corner).
    pub cuts: Vec<Ring>,
    /// Open polylines to engrave.
    pub engrave: Vec<Ring>,
    /// The names of the parts on it, in the order placed.
    pub parts: Vec<String>,
}

/// The largest kerf width a part is offset by (mm): no beam is a metre wide.
pub const MAX_KERF: f64 = 1000.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> FabSettings {
        FabSettings {
            style: Style::Waffle,
            axis: Axis::Y,
            thickness: 3.0,
            spacing: 12.0,
            count: 0,
            play: 0.1,
            rod_diameter: 6.0,
            rod_at: Some([1.0, -2.0]),
            dowels: 2,
            dowel_diameter: 4.0,
            wall: 2.0,
            plate_margin: 5.0,
            guide_outline: true,
            min_area: 4.0,
            chord: 0.05,
            mesh_gap: Some(0.2),
            loose: Loose::DropBelow { area: 9.0 },
        }
    }

    #[test]
    fn settings_round_trip_and_older_settings_read_with_the_defaults() {
        let s = settings();
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<FabSettings>(&text).unwrap(), s);
        assert!(text.contains(r#""style":"waffle""#) && text.contains(r#""loose":{"mode":"drop_below","area":9.0}"#), "{text}");
        // Settings saved before `mesh_gap` and `loose` existed.
        let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
        let fields = old.as_object_mut().unwrap();
        fields.remove("mesh_gap");
        fields.remove("loose");
        let read: FabSettings = serde_json::from_value(old).unwrap();
        assert_eq!((read.mesh_gap, read.loose), (None, Loose::Keep));
    }

    #[test]
    fn machines_warnings_and_part_kinds_keep_their_saved_words() {
        assert_eq!(serde_json::to_string(&Machine::Laser { kerf: 0.2 }).unwrap(), r#"{"kind":"laser","kerf":0.2}"#);
        assert_eq!(serde_json::to_string(&Machine::Router { tool_diameter: 3.0 }).unwrap(), r#"{"kind":"router","tool_diameter":3.0}"#);
        assert_eq!(serde_json::to_string(&PartKind::Spacer).unwrap(), r#""spacer""#);
        assert_eq!(serde_json::to_string(&Warning::NeverCross).unwrap(), r#"{"code":"never_cross"}"#);
        let w = Warning::NoMaterial { axis: Axis::X, at: 1.5 };
        assert_eq!(serde_json::to_string(&w).unwrap(), r#"{"code":"no_material","axis":"X","at":1.5}"#);
        assert_eq!(serde_json::from_str::<Warning>(r#"{"code":"dowels_short","placed":1,"wanted":3}"#).unwrap(), Warning::DowelsShort { placed: 1, wanted: 3 });
    }

    #[test]
    fn a_result_counts_copies_and_an_axis_names_its_frame() {
        let frame = Axis::Y.frame(7.0);
        assert_eq!((frame.origin, frame.n, frame.u, frame.v), ([0.0, 7.0, 0.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]));
        assert_eq!((Axis::X.index(), Axis::Z.index(), Axis::Z.to_string()), (0, 2, "Z".to_owned()));
        let part = |copies| FabPart { name: "S1".into(), kind: PartKind::Slice, shape: Shape::default(), frame, engrave: Vec::new(), marks: Vec::new(), copies, places: Vec::new() };
        let result = FabResult { parts: vec![part(1), part(4)], warnings: Vec::new(), thickness: 3.0 };
        assert_eq!(result.count(), 5);
        let sheet: Sheet = serde_json::from_str(r#"{"cuts":[[[0.0,0.0],[1.0,0.0],[0.0,1.0]]],"engrave":[],"parts":["S1"]}"#).unwrap();
        assert_eq!((sheet.cuts.len(), sheet.parts), (1, vec!["S1".to_owned()]));
    }
}

#[cfg(test)]
#[path = "slice_measure_tests.rs"]
mod slice_measure;
