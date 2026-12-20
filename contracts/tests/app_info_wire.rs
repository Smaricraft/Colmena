//! Wire format of `AppInfo`.

use colmena_contracts::AppInfo;

/// C-04: `AppInfo` round-trips through serde JSON with the field names the
/// generated TypeScript declares.
#[test]
fn c04_app_info_serde_round_trip() {
    let info = AppInfo {
        name: "Colmena".to_owned(),
        version: "0.1.0".to_owned(),
    };
    let json = serde_json::to_value(&info).expect("serialize");
    assert_eq!(
        json,
        serde_json::json!({ "name": "Colmena", "version": "0.1.0" })
    );
    let back: AppInfo = serde_json::from_value(json).expect("deserialize");
    assert_eq!(back, info);
}
