//! SolidCraft fabrication: tab and slot, finger joints, plate contact, dogbones, machinability and Slice for Laser / CNC (`flat`).

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod dogbone;
pub mod finger_joint;
pub mod flat;
pub mod machinability;
pub mod ops;
pub mod plate_contact;
pub mod tab_slot;
