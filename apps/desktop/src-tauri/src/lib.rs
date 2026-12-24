//! Colmena desktop shell: thin Tauri wrapper around `colmena-core`.

pub mod workspace;

#[tauri::command]
fn app_info() -> colmena_contracts::AppInfo {
    colmena_core::app_info()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(workspace::WorkspaceState::new())
        .invoke_handler(tauri::generate_handler![
            app_info,
            workspace::workspace_open_folder,
            workspace::workspace_start,
            workspace::workspace_list,
            workspace::workspace_stop,
            workspace::workspace_remove,
            workspace::term_open,
            workspace::term_write,
            workspace::term_resize,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            // C-178: no agent process outlives the app.
            if let tauri::RunEvent::Exit = event {
                use tauri::Manager;
                workspace::on_exit(&app.state::<workspace::WorkspaceState>());
            }
        });
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// C-07: the `app_info` Tauri command returns `colmena_core::app_info()`.
    #[test]
    fn c07_app_info_command() {
        let from_command = app_info();
        let from_core = colmena_core::app_info();
        assert_eq!(from_command.name, from_core.name);
        assert_eq!(from_command.version, from_core.version);
        assert_eq!(from_command.name, "Colmena");
        assert_eq!(from_command.version, "0.1.0");
    }

    /// C-08: the capability file grants only `app_info` and required core window permissions.
    #[test]
    fn c08_capabilities_minimal() {
        const ALLOWED: &[&str] = &[
            "allow-app-info",
            "allow-workspace-open-folder",
            "allow-workspace-start",
            "allow-workspace-list",
            "allow-term-open",
            "allow-term-write",
            "allow-term-resize",
            "allow-workspace-stop",
            "allow-workspace-remove",
            "core:window:default",
            "core:event:default",
            "core:webview:default",
        ];

        let cap_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("capabilities")
            .join("default.json");
        let raw = fs::read_to_string(&cap_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", cap_path.display()));
        let cap: serde_json::Value =
            serde_json::from_str(&raw).expect("capabilities/default.json must be valid JSON");

        let permissions = cap["permissions"]
            .as_array()
            .expect("capabilities must list permissions");
        let granted: HashSet<&str> = permissions
            .iter()
            .map(|p| p.as_str().expect("permission entries must be strings"))
            .collect();
        let allowed: HashSet<&str> = ALLOWED.iter().copied().collect();

        let unexpected: Vec<&str> = granted.difference(&allowed).copied().collect();
        assert!(
            unexpected.is_empty(),
            "capability grants unexpected permissions: {unexpected:?}"
        );

        assert!(
            granted.contains("allow-app-info"),
            "capability must grant allow-app-info"
        );
    }
}
