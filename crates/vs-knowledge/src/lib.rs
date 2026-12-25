//! Built-in heavy-machinery knowledge for Claude and the generators.
//!
//! - [`articles`]: how machines, hydraulics, linkages, engines and
//!   drivetrains work and what their parts look like; searchable.
//! - [`classes`]: machine classes with their kinematic chains (what hinges
//!   on what, which actuator drives it) and typical proportions by size.
//! - [`calc`]: engineering calculators (cylinder force and speed, hydraulic
//!   power, engine torque, track ground pressure, travel speed...), so specs
//!   and models can be checked against physics.

pub mod articles;
pub mod calc;
pub mod classes;
pub mod guide;
