//! Rendering and writing of the generated files (decisions 0002 and 0003).
//!
//! Used by the `export_ts` example (which writes the files) and by the drift
//! tests (which compare them with the committed ones). Both go through
//! [`render`] and [`render_schema`], so they always agree, and every write
//! goes through [`write_generated`], which refuses unsafe paths (C-20).

use std::any::TypeId;
use std::collections::HashSet;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use schemars::JsonSchema;
use ts_rs::{Config, TypeVisitor, TS};

use crate::{AppInfo, BusFrame, BusItem, Event, Message};

/// Folder of the generated TypeScript, relative to the crate root.
pub const GENERATED_TS_DIR: &str = "generated/ts";
/// Folder of the generated JSON Schema, relative to the crate root.
pub const SCHEMA_DIR: &str = "schema";

/// Absolute path of [`GENERATED_TS_DIR`] in this checkout.
pub fn generated_ts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(GENERATED_TS_DIR)
}

/// Absolute path of [`SCHEMA_DIR`] in this checkout.
pub fn schema_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(SCHEMA_DIR)
}

/// One generated file: its path relative to its output folder and its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    pub relative_path: PathBuf,
    pub contents: String,
}

/// Why generating or writing failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum GenerateError {
    /// `ts-rs` could not render a type.
    Ts(ts_rs::ExportError),
    /// A schema could not be serialized.
    Schema(serde_json::Error),
    /// A relative path is absolute, has a drive or UNC prefix, or has `..`.
    UnsafePath(PathBuf),
    /// Writing to disk failed.
    Io(std::io::Error),
}

impl fmt::Display for GenerateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ts(e) => write!(f, "ts-rs failed: {e}"),
            Self::Schema(e) => write!(f, "schema serialization failed: {e}"),
            Self::UnsafePath(p) => write!(f, "refusing unsafe output path {}", p.display()),
            Self::Io(e) => write!(f, "write failed: {e}"),
        }
    }
}

impl std::error::Error for GenerateError {}

/// Renders every exported contract type to TypeScript, without touching the disk.
///
/// The roots are [`AppInfo`], [`Event`], [`Message`] and [`BusFrame`] (which
/// uses [`BusItem`]); every type they use
/// is rendered too, once, so a new nested type needs no change here. A new
/// top-level type must be added to the roots.
pub fn render() -> Result<Vec<GeneratedFile>, GenerateError> {
    let mut visitor = Renderer {
        cfg: Config::new(),
        seen: HashSet::new(),
        files: Vec::new(),
        error: None,
    };
    visitor.visit::<AppInfo>();
    visitor.visit::<Event>();
    visitor.visit::<Message>();
    visitor.visit::<BusFrame>();
    if let Some(e) = visitor.error {
        return Err(GenerateError::Ts(e));
    }
    visitor
        .files
        .sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    Ok(visitor.files)
}

struct Renderer {
    cfg: Config,
    seen: HashSet<TypeId>,
    files: Vec<GeneratedFile>,
    error: Option<ts_rs::ExportError>,
}

impl TypeVisitor for Renderer {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        let Some(relative_path) = T::output_path() else {
            // Not an exportable type (a primitive, `Option`, `Vec`...): its
            // own dependencies are visited through it.
            T::visit_dependencies(self);
            return;
        };
        if self.error.is_some() || !self.seen.insert(TypeId::of::<T>()) {
            return;
        }
        match T::export_to_string(&self.cfg) {
            Ok(contents) => self.files.push(GeneratedFile {
                relative_path,
                contents,
            }),
            Err(e) => self.error = Some(e),
        }
        T::visit_dependencies(self);
    }
}

/// Renders the JSON Schema of [`Event`], [`Message`], [`BusItem`] and
/// [`BusFrame`], one file per type
/// with its nested definitions, without touching the disk.
pub fn render_schema() -> Result<Vec<GeneratedFile>, GenerateError> {
    Ok(vec![
        schema_file::<Event>("event.schema.json")?,
        schema_file::<Message>("message.schema.json")?,
        schema_file::<BusItem>("bus_item.schema.json")?,
        schema_file::<BusFrame>("bus_frame.schema.json")?,
    ])
}

fn schema_file<T: JsonSchema>(name: &str) -> Result<GeneratedFile, GenerateError> {
    let schema = schemars::schema_for!(T);
    let mut contents = serde_json::to_string_pretty(&schema).map_err(GenerateError::Schema)?;
    contents.push('\n');
    Ok(GeneratedFile {
        relative_path: PathBuf::from(name),
        contents,
    })
}

/// Checks that `relative` stays inside the folder it is joined to: no root,
/// no drive or UNC prefix, no `..`, and, so the check is the same on every
/// platform, no `\` or `:` inside a component. Empty paths are refused too.
pub fn check_relative_path(relative: &Path) -> Result<(), GenerateError> {
    let unsafe_path = || GenerateError::UnsafePath(relative.to_path_buf());
    let mut has_name = false;
    for component in relative.components() {
        match component {
            Component::Prefix(_) | Component::RootDir | Component::ParentDir => {
                return Err(unsafe_path())
            }
            Component::CurDir => {}
            Component::Normal(name) => {
                let name = name.to_string_lossy();
                if name.contains(['\\', ':']) {
                    return Err(unsafe_path());
                }
                has_name = true;
            }
        }
    }
    if has_name {
        Ok(())
    } else {
        Err(unsafe_path())
    }
}

/// Writes `file` under `dir`, after [`check_relative_path`]. Returns the full path.
pub fn write_generated(dir: &Path, file: &GeneratedFile) -> Result<PathBuf, GenerateError> {
    check_relative_path(&file.relative_path)?;
    let path = dir.join(&file.relative_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(GenerateError::Io)?;
    }
    std::fs::write(&path, file.contents.as_bytes()).map_err(GenerateError::Io)?;
    Ok(path)
}

/// Renders and writes every generated file (TypeScript and JSON Schema) into
/// this checkout. Returns the written paths.
pub fn export_all() -> Result<Vec<PathBuf>, GenerateError> {
    let mut written = Vec::new();
    let ts_dir = generated_ts_dir();
    for file in render()? {
        written.push(write_generated(&ts_dir, &file)?);
    }
    let schema_dir = schema_dir();
    for file in render_schema()? {
        written.push(write_generated(&schema_dir, &file)?);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C-20: the writer refuses absolute, drive, UNC and `..` paths, and
    /// accepts plain relative ones.
    #[test]
    fn c20_rejects_unsafe_paths() {
        let refused = [
            ("absolute", "/etc/passwd"),
            ("absolute with backslash", r"\Windows\evil.ts"),
            ("drive", r"C:\Windows\evil.ts"),
            ("drive relative", "C:evil.ts"),
            ("drive with slash", "C:/evil.ts"),
            ("unc", r"\\server\share\evil.ts"),
            ("verbatim", r"\\?\C:\evil.ts"),
            ("parent", "../evil.ts"),
            ("nested parent", "a/../../evil.ts"),
            ("parent with backslash", r"a\..\..\evil.ts"),
            ("empty", ""),
            ("only current dir", "."),
        ];
        for (case, path) in refused {
            assert!(
                matches!(
                    check_relative_path(Path::new(path)),
                    Err(GenerateError::UnsafePath(_))
                ),
                "{case}: {path:?} must be refused"
            );
        }

        for path in ["Event.ts", "./Event.ts", "nested/Event.ts"] {
            assert!(
                check_relative_path(Path::new(path)).is_ok(),
                "{path:?} must be accepted"
            );
        }

        // The writer itself refuses before touching the disk.
        let file = GeneratedFile {
            relative_path: PathBuf::from("../evil.ts"),
            contents: String::new(),
        };
        assert!(matches!(
            write_generated(Path::new("unused"), &file),
            Err(GenerateError::UnsafePath(_))
        ));
    }

    /// C-20: every path that `render` and `render_schema` produce passes the check.
    #[test]
    fn c20_rendered_paths_are_safe() {
        for file in render().unwrap().iter().chain(&render_schema().unwrap()) {
            check_relative_path(&file.relative_path).unwrap();
        }
    }
}
