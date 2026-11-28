//! FRISTY OS core logic. No Windows calls live here: everything in this crate
//! is pure, deterministic and unit-tested. The Windows 11 implementation of
//! [`platform::Platform`] lives in `fristy-win`.

pub mod apply;
pub mod backup;
pub mod capability;
pub mod color;
pub mod plan;
pub mod platform;
pub mod presets;
pub mod theme;
