//! Embeddable CLI router.
//! Downstream binaries call [`run`] with their build's [`InstalledPack`].

mod foundations;
mod router;
pub use router::{is_scan, run, InstalledPack};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
