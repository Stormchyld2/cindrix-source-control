//! Declarative extensions (directive §11.5): licence gate, no executable code, supported contributions only.
use cindrix_core::*;
use cindrix_credentials::MemoryStore;
use serde_json::json;
use std::fs;
use std::path::PathBuf;

fn put(root: &std::path::Path, id: &str, manifest: serde_json::Value) { let d = root.join("extensions").join(id); fs::create_dir_all(&d).unwrap(); fs::write(d.join("cindrix-extension.json"), serde_json::to_vec_pretty(&manifest).unwrap()).unwrap(); }

#[test]
fn only_licensed_declarative_extensions_load_and_everything_else_is_rejected_with_a_reason() {
    let d = tempfile::tempdir().unwrap(); let data = d.path().join("data"); fs::create_dir_all(&data).unwrap();
    let good = json!({ "id": "ocean", "name": "Ocean", "version": "1.2.0", "license": "MIT", "contributes": {
        "themes": [{ "name": "Ocean Deep", "base": "vs-dark", "colors": { "editor.background": "#001b2e", "editor.foreground": "#cfe8ff" } }],
        "fileAssociations": [{ "extension": ".cfg", "language": "ini" }],
        "snippets": [{ "language": "typescript", "items": [{ "prefix": "clg", "body": "console.log($1);" }] }] } });
    put(&data, "ocean", good.clone());
    let mut gpl = good.clone(); gpl["id"] = json!("gpl-one"); gpl["license"] = json!("GPL-3.0-only"); put(&data, "gpl-one", gpl);
    let mut nolic = good.clone(); nolic["id"] = json!("nolic"); nolic.as_object_mut().unwrap().remove("license"); put(&data, "nolic", nolic);
    let mut code = good.clone(); code["id"] = json!("has-code"); code["main"] = json!("./extension.js"); put(&data, "has-code", code);
    let mut lang = good.clone(); lang["id"] = json!("badlang"); lang["contributes"] = json!({ "fileAssociations": [{ "extension": "zig", "language": "zig" }] }); put(&data, "badlang", lang);
    let mut cmds = good.clone(); cmds["id"] = json!("cmds"); cmds["contributes"] = json!({ "commands": [{ "command": "x" }] }); put(&data, "cmds", cmds);
    let mut mism = good.clone(); mism["id"] = json!("other-name"); put(&data, "mismatch", mism);
    let mut color = good.clone(); color["id"] = json!("badcolor"); color["contributes"]["themes"][0]["colors"]["editor.background"] = json!("url(javascript:alert(1))"); put(&data, "badcolor", color);
    fs::create_dir_all(data.join("extensions").join("empty")).unwrap();
    fs::create_dir_all(data.join("extensions").join("broken")).unwrap(); fs::write(data.join("extensions/broken/cindrix-extension.json"), "{ not json").unwrap();
    let s = Service::new(ServiceConfig { data_dir: data, askpass_exe: PathBuf::from("askpass"), creds: Box::new(MemoryStore::default()), github_base: None, app_version: "t".into() });
    let r = s.call("extensions.list", json!({ "disabled": ["ocean"] }), None).unwrap();
    let ok: Vec<_> = r["extensions"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect(); assert_eq!(ok, ["ocean"]);
    assert_eq!(r["extensions"][0]["enabled"], false, "disabled extensions stay listed but flagged");
    assert_eq!(r["extensions"][0]["themes"][0]["id"], "ext:ocean:Ocean Deep"); assert_eq!(r["extensions"][0]["fileAssociations"][0]["extension"], "cfg");
    let why = |f: &str| r["rejected"].as_array().unwrap().iter().find(|x| x["folder"] == f).map(|x| x["reason"].as_str().unwrap().to_string()).unwrap_or_else(|| panic!("{f} not rejected: {r}"));
    assert!(why("gpl-one").contains("allow-list")); assert!(why("nolic").contains("No licence")); assert!(why("has-code").contains("executable")); assert!(why("badlang").contains("not built into the editor"));
    assert!(why("cmds").contains("Unsupported contribution")); assert!(why("mismatch").contains("folder name")); assert!(why("badcolor").contains("invalid colour")); assert!(why("empty").contains("No cindrix-extension.json")); assert!(why("broken").contains("not valid JSON"));
    assert!(r["unsupported"].as_array().unwrap().iter().any(|u| u.as_str().unwrap().contains("never executed")));
}
