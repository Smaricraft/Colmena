//! C-47: privacy of event text.

mod common;

use common::*;

const SECRET: &str = "SECRET123";

fn assert_no_secret(fixture: &str) {
    let event = map_fixture(fixture);
    let json = serde_json::to_string(&event).unwrap();
    assert!(!json.contains(SECRET), "{fixture} leaked {SECRET}: {json}");
}

/// C-47: serialized events never contain SECRET123 from the listed inputs.
#[test]
fn c47_no_secrets_in_text() {
    for fixture in [
        "secret_bash_token_arg.json",
        "secret_bash_env.json",
        "secret_bash_quoted_program_files.json",
        "secret_bash_quoted_path.json",
        "secret_bash_cd.json",
        "secret_prompt.json",
        "secret_edit_content.json",
        "secret_webfetch_url.json",
        "secret_path_outside.json",
        "secret_path_dotdot.json",
        "secret_path_rel_dotdot.json",
        "secret_path_rel_backslash.json",
        "secret_path_rel_sub_dotdot.json",
        "secret_bash_key_slash.json",
    ] {
        assert_no_secret(fixture);
    }

    let outside = map_fixture("secret_path_outside.json");
    assert_eq!(outside.text, "Read: x.txt");
    let escaped = map_fixture("secret_path_dotdot.json");
    assert_eq!(escaped.text, "Read: x.txt");
    for fixture in [
        "secret_path_rel_dotdot.json",
        "secret_path_rel_backslash.json",
        "secret_path_rel_sub_dotdot.json",
    ] {
        assert_eq!(map_fixture(fixture).text, "Read: x.txt", "{fixture}");
    }
    assert_eq!(map_fixture("secret_bash_key_slash.json").text, "Bash");
    let fetch = map_fixture("secret_webfetch_url.json");
    assert_eq!(fetch.text, "WebFetch: host");
}

/// C-47: each tool_input key, plus missing keys, builds the allowed summary.
#[test]
fn c47_input_keys() {
    assert_eq!(
        map_fixture("key_edit_file_path.json").text,
        "Edit: src/a.rs"
    );
    assert_eq!(
        map_fixture("key_multiedit_file_path.json").text,
        "MultiEdit: src/b.rs"
    );
    assert_eq!(
        map_fixture("key_write_file_path.json").text,
        "Write: src/c.rs"
    );
    assert_eq!(
        map_fixture("key_read_file_path.json").text,
        "Read: src/d.rs"
    );
    assert_eq!(
        map_fixture("key_notebook_path.json").text,
        "NotebookEdit: nb.ipynb"
    );
    assert_eq!(map_fixture("key_bash_command.json").text, "Bash: git");
    assert_eq!(
        map_fixture("key_webfetch_url.json").text,
        "WebFetch: docs.example.com"
    );
    assert_eq!(map_fixture("key_missing_file_path.json").text, "Edit");
    assert_eq!(map_fixture("key_missing_command.json").text, "Bash");
    assert_eq!(map_fixture("key_missing_url.json").text, "WebFetch");
    assert_eq!(map_fixture("key_missing_tool_input.json").text, "Read");

    let grep = map_json(
        r#"{"session_id":"s","hook_event_name":"PreToolUse","tool_name":"Grep","tool_input":{"pattern":"SECRET123"}}"#,
    );
    assert_eq!(grep.text, "Grep");

    let quoted_arg = map_json(
        r#"{"session_id":"s","hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"git commit -m \"x\""}}"#,
    );
    assert_eq!(quoted_arg.text, "Bash: git");

    for command in [
        "cd x && ls",
        "echo a || echo b",
        "echo a; echo b",
        "echo a | cat",
        "echo $(whoami)",
        "echo `whoami`",
    ] {
        let event = map_json(&format!(
            r#"{{"session_id":"s","hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{{"command":{}}}}}"#,
            serde_json::to_string(command).unwrap()
        ));
        assert_eq!(event.text, "Bash", "{command}");
    }

    let mixed_exe = map_json(
        r#"{"session_id":"s","hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"Foo.Exe --flag"}}"#,
    );
    assert_eq!(mixed_exe.text, "Bash: Foo");
}
