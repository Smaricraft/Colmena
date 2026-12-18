//! Rendering of the generated TypeScript bindings.
//!
//! Used by the `export_ts` example (which writes the files) and by the
//! `c04_generated_ts_is_up_to_date` test (which compares them with the
//! committed ones). Both go through [`render`], so they always agree.

use std::path::{Path, PathBuf};

use ts_rs::{Config, ExportError, TS};

use crate::AppInfo;

/// Folder of the generated TypeScript, relative to the crate root.
pub const GENERATED_TS_DIR: &str = "generated/ts";

/// Absolute path of [`GENERATED_TS_DIR`] in this checkout.
pub fn generated_ts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(GENERATED_TS_DIR)
}

/// One generated file: its path relative to [`GENERATED_TS_DIR`] and its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    pub relative_path: PathBuf,
    pub contents: String,
}

/// Renders every exported contract type to TypeScript, without touching the disk.
///
/// Add each new exported type here.
pub fn render() -> Result<Vec<GeneratedFile>, ExportError> {
    let cfg = Config::new();
    Ok(vec![render_one::<AppInfo>(&cfg)?])
}

fn render_one<T: TS + 'static>(cfg: &Config) -> Result<GeneratedFile, ExportError> {
    let relative_path = T::output_path()
        .ok_or_else(|| ExportError::CannotBeExported(std::any::type_name::<T>()))?;
    let contents = T::export_to_string(cfg)?;
    Ok(GeneratedFile {
        relative_path,
        contents,
    })
}
