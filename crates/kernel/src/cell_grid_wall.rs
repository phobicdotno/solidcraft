//! Cell Grid on a cylinder wall (#23010): the wall of a body as the kernel measures it
//! ([`crate::cylinder_wall`]), re-exported so app crates reach it through this crate. Computes
//! nothing itself; the cells round the wall are the cell grid feature's
//! (`solidcraft_feature_cell_grid`).

pub use solidcore_record::cell_grid_wall::CylinderWall;
