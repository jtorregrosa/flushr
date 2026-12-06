//! Windows OS layer. The only place in the workspace allowed to use `unsafe`.

pub mod drives;
pub mod elevation;
pub mod native;
pub mod ntfs;
pub mod session;
