//! Default filesystem locations shared by the Styra server and clients.

use anyhow::{Context, Result};
use std::ffi::OsString;
use std::path::PathBuf;

pub use styra_store::{default_standalone_store, default_store};
pub fn default_socket() -> Result<PathBuf> {
    runtime_home(std::env::var_os("XDG_RUNTIME_DIR"))
        .context("XDG_RUNTIME_DIR is not set; pass --socket explicitly")
        .map(|home| home.join("styra/styra.sock"))
}

fn runtime_home(xdg_runtime_dir: Option<OsString>) -> Option<PathBuf> {
    xdg_runtime_dir
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests;
