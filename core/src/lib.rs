//! Colmena core.
//!
//! For now it only exposes [`app_info`]. The event bus, processes, worktrees
//! and storage arrive in later features.

pub mod bus;
pub mod demo;
pub mod pty;

use colmena_contracts::AppInfo;

pub mod worktrees;

/// Product name shown in the window title and the UI.
const APP_NAME: &str = "Colmena";

/// Returns the app name and the workspace version.
pub fn app_info() -> AppInfo {
    AppInfo {
        name: APP_NAME.to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C-03: `app_info()` returns the name "Colmena" and the workspace version.
    #[test]
    fn c03_app_info_name_and_version() {
        let info = app_info();
        assert_eq!(info.name, "Colmena");
        assert_eq!(info.version, "0.1.0");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
    }
}
