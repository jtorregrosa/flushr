//! Windows OS layer. The only place in the workspace allowed to use `unsafe`.

mod docker;
pub mod drives;
pub mod elevation;
pub(crate) mod links;
pub mod native;
pub mod ntfs;
mod program;
pub mod session;
mod uv;
mod vhdx;
