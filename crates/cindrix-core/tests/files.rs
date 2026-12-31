//! Files workspace service (directive §7): confinement, safe saves, recoverable deletes, search/replace scope. Real filesystem + real Git.
use cindrix_core::*;
use cindrix_credentials::MemoryStore;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

struct T { _d: tempfile::TempDir, s: Service, id: String, root: PathBuf }
fn t() -> T {
    let d = tempfile::tempdir().unwrap(); let r = cindrix_git::simplify_path(&fs::canonicalize(d.path()).unwrap());
    let s = Service::new(ServiceConfig { data_dir: r.join("data"), askpass_exe: PathBuf::from("a"), creds: Box::new(MemoryStore::default()), github_base: None, app_version: "t".into() });
    let root = r.join("proj"); fs::create_dir_all(&root).unwrap();
    let m = s.call("mapping.init", json!({"path": root.to_string_lossy()}), None).unwrap();
    T { id: m["mapping"]["id"].as_str().unwrap().into(), _d: d, s, root }
}
impl T {
    fn c(&self, op: &str, mut a: Value) -> Result<Value, ApiError> { a["repo"] = json!(self.id); self.s.call(op, a, None) }
    fn ok(&self, op: &str, a: Value) -> Value { self.c(op, a).unwrap_or_else(|e| panic!("{op}: {e:?}")) }
}

#[test]
fn paths_are_confined_to_the_repository() {
    let t = t();
    for bad in ["../outside.txt", "a/../../x", "/etc/passwd", "C:/Windows/x", ".git/config", "sub/../.git/HEAD"] {
        let e = t.c("fs.read", json!({"path": bad})).unwrap_err(); assert_eq!(e.kind, "invalid_path", "{bad}: {e:?}");
        assert_eq!(t.c("fs.write", json!({"path": bad, "text": "x", "overwrite": true})).unwrap_err().kind, "invalid_path", "{bad}");
    }
    #[cfg(unix)] {
        let out = t._d.path().join("outside"); fs::create_dir_all(&out).unwrap(); fs::write(out.join("secret.txt"), "s").unwrap();
        std::os::unix::fs::symlink(&out, t.root.join("link")).unwrap();
        assert_eq!(t.c("fs.read", json!({"path": "link/secret.txt"})).unwrap_err().kind, "invalid_path", "symlink escape must be refused");
        assert_eq!(t.c("fs.write", json!({"path": "link/new.txt", "text": "x", "overwrite": true})).unwrap_err().kind, "invalid_path");
    }
    assert!(!t.root.parent().unwrap().join("outside.txt").exists());
}

#[test]
fn saves_are_atomic_preserve_encoding_and_refuse_to_clobber_external_changes() {
    let t = t();
    fs::write(t.root.join("a.txt"), "one\r\ntwo\r\n").unwrap();
    let r = t.ok("fs.read", json!({"path": "a.txt"})); assert_eq!(r["eol"], "crlf"); assert_eq!(r["encoding"], "utf-8");
    let (m, sz) = (r["mtime_ms"].as_u64().unwrap(), r["size"].as_u64().unwrap());
    let w = t.ok("fs.write", json!({"path": "a.txt", "text": "one\r\ntwo\r\nthree\r\n", "expected_mtime_ms": m, "expected_size": sz}));
    assert_eq!(fs::read(t.root.join("a.txt")).unwrap(), b"one\r\ntwo\r\nthree\r\n"); assert!(w["saved"].as_bool().unwrap());
    assert!(fs::read_dir(&t.root).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().contains("cindrix-tmp")), "no temp file left behind");
    // external change after reading: refused, file untouched
    std::thread::sleep(std::time::Duration::from_millis(30));
    fs::write(t.root.join("a.txt"), "changed elsewhere, longer\n").unwrap();
    let e = t.c("fs.write", json!({"path": "a.txt", "text": "mine", "expected_mtime_ms": w["mtime_ms"], "expected_size": w["size"]})).unwrap_err();
    assert_eq!(e.kind, "modified_externally"); assert_eq!(fs::read_to_string(t.root.join("a.txt")).unwrap(), "changed elsewhere, longer\n");
    t.ok("fs.write", json!({"path": "a.txt", "text": "mine", "overwrite": true})); assert_eq!(fs::read_to_string(t.root.join("a.txt")).unwrap(), "mine");
    // deleted externally
    fs::remove_file(t.root.join("a.txt")).unwrap();
    assert_eq!(t.c("fs.write", json!({"path": "a.txt", "text": "x", "expected_mtime_ms": 1, "expected_size": 1})).unwrap_err().kind, "deleted_externally");
    // an existing file the editor never opened is not silently replaced
    fs::write(t.root.join("b.txt"), "keep").unwrap(); assert_eq!(t.c("fs.write", json!({"path": "b.txt", "text": "x"})).unwrap_err().kind, "modified_externally");
    // encodings round-trip: BOM, UTF-16, Latin-1; empty files can be saved
    fs::write(t.root.join("bom.txt"), b"\xEF\xBB\xBFhi").unwrap(); let r = t.ok("fs.read", json!({"path":"bom.txt"})); assert_eq!(r["encoding"], "utf-8-bom"); assert_eq!(r["text"], "hi");
    t.ok("fs.write", json!({"path":"bom.txt","text":"hi!","encoding":"utf-8-bom","overwrite":true})); assert_eq!(fs::read(t.root.join("bom.txt")).unwrap(), b"\xEF\xBB\xBFhi!");
    fs::write(t.root.join("l1.txt"), b"caf\xE9").unwrap(); let r = t.ok("fs.read", json!({"path":"l1.txt"})); assert_eq!(r["encoding"], "latin1"); assert_eq!(r["text"], "café");
    t.ok("fs.write", json!({"path":"l1.txt","text":"café!","encoding":"latin1","overwrite":true})); assert_eq!(fs::read(t.root.join("l1.txt")).unwrap(), b"caf\xE9!");
    let u: Vec<u8> = [0xFF, 0xFE].into_iter().chain("hé".encode_utf16().flat_map(|u| u.to_le_bytes())).collect(); fs::write(t.root.join("u16.txt"), &u).unwrap();
    let r = t.ok("fs.read", json!({"path":"u16.txt"})); assert_eq!(r["encoding"], "utf-16le"); assert_eq!(r["text"], "hé");
    t.ok("fs.write", json!({"path":"empty.txt","text":""})); assert_eq!(fs::read(t.root.join("empty.txt")).unwrap().len(), 0);
    fs::write(t.root.join("bin.dat"), [0u8, 1, 2, 3]).unwrap(); assert_eq!(t.ok("fs.read", json!({"path":"bin.dat"}))["binary"], true);
}

#[test]
fn create_rename_never_overwrite_and_delete_is_recoverable() {
    let t = t();
    t.ok("fs.create", json!({"path": "docs/notes/a.md"})); t.ok("fs.create", json!({"path": "assets", "kind": "dir"}));
    assert_eq!(t.c("fs.create", json!({"path": "docs/notes/a.md"})).unwrap_err().kind, "already_exists");
    fs::write(t.root.join("x.txt"), "x").unwrap(); fs::write(t.root.join("y.txt"), "y").unwrap();
    assert_eq!(t.c("fs.rename", json!({"from":"x.txt","to":"y.txt"})).unwrap_err().kind, "already_exists"); assert_eq!(fs::read_to_string(t.root.join("y.txt")).unwrap(), "y");
    t.ok("fs.rename", json!({"from":"x.txt","to":"assets/x.txt"})); assert!(t.root.join("assets/x.txt").exists() && !t.root.join("x.txt").exists());
    assert!(t.c("fs.rename", json!({"from":"assets","to":"assets/inner"})).is_err(), "folder into itself");
    assert_eq!(t.c("fs.delete", json!({"path":"y.txt"})).unwrap_err().kind, "confirmation_required"); assert!(t.root.join("y.txt").exists());
    let d = t.ok("fs.delete", json!({"path":"y.txt","confirmed":true})); assert!(!t.root.join("y.txt").exists());
    let id = d["trash_id"].as_str().unwrap(); assert!(t.s.call("fs.trash_list", json!({}), None).unwrap()["items"].as_array().unwrap().iter().any(|i| i["id"] == id));
    t.s.call("fs.restore", json!({"trash_id": id}), None).unwrap(); assert_eq!(fs::read_to_string(t.root.join("y.txt")).unwrap(), "y");
    let l = t.ok("fs.list", json!({"dir": ""})); let names: Vec<&str> = l["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert!(!names.contains(&".git"), "{names:?}"); assert_eq!(l["entries"][0]["kind"], "dir", "folders first");
}

#[test]
fn search_respects_gitignore_and_replace_touches_only_listed_files() {
    let t = t();
    fs::write(t.root.join(".gitignore"), "ignored/\n").unwrap(); fs::create_dir_all(t.root.join("ignored")).unwrap(); fs::create_dir_all(t.root.join("src")).unwrap();
    fs::write(t.root.join("src/a.md"), "Dragon here\nno match\ndragon again\n").unwrap(); fs::write(t.root.join("src/b.md"), "a dragon\n").unwrap();
    fs::write(t.root.join("ignored/c.md"), "dragon\n").unwrap(); fs::write(t.root.join("bin.dat"), b"dragon\0\0").unwrap();
    let r = t.ok("fs.search", json!({"query":"dragon"})); let paths: Vec<&str> = r["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap()).collect();
    assert!(paths.contains(&"src/a.md") && paths.contains(&"src/b.md") && !paths.contains(&"ignored/c.md") && !paths.contains(&"bin.dat"), "{paths:?}");
    assert_eq!(r["total"], 3); assert_eq!(t.ok("fs.search", json!({"query":"dragon","case":true}))["total"], 2);
    assert_eq!(t.ok("fs.search", json!({"query":"drag(on)","regex":true,"include":["*.md"]}))["total"], 3);
    assert_eq!(t.c("fs.search", json!({"query":"(","regex":true})).unwrap_err().kind, "invalid");
    // replace only the file the user selected
    let before_b = fs::read_to_string(t.root.join("src/b.md")).unwrap();
    let r = t.ok("fs.replace", json!({"query":"dragon","replacement":"wyrm","files":["src/a.md"]}));
    assert_eq!(r["changed"][0]["replacements"], 2); assert_eq!(fs::read_to_string(t.root.join("src/a.md")).unwrap(), "Dragon here\nno match\nwyrm again\n".replace("Dragon here", "wyrm here"));
    assert_eq!(fs::read_to_string(t.root.join("src/b.md")).unwrap(), before_b, "unlisted file untouched");
    assert_eq!(fs::read_to_string(t.root.join("ignored/c.md")).unwrap(), "dragon\n");
    assert!(t.c("fs.replace", json!({"query":"x","replacement":"y","files":[]})).is_err());
    let r = t.ok("fs.replace", json!({"query":"wyrm","replacement":"dragon","files":["ignored/c.md","bin.dat"]})); assert_eq!(r["skipped"].as_array().unwrap().len(), 2, "ignored/binary files are never edited");
}

#[test]
fn layout_and_unsaved_buffer_recovery_persist_as_plain_json() {
    let t = t();
    assert_eq!(t.s.call("fs.layout_get", json!({}), None).unwrap()["layout"], Value::Null);
    t.s.call("fs.layout_set", json!({"layout": {"nav": {"collapsed": true}, "explorer": {"width": 280}}}), None).unwrap();
    assert_eq!(t.s.call("fs.layout_get", json!({}), None).unwrap()["layout"]["explorer"]["width"], 280);
    fs::write(t._d.path().join("data/layout.json"), "{broken").unwrap();
    let r = t.s.call("fs.layout_get", json!({}), None).unwrap(); assert!(r["warning"].is_string() && r["layout"].is_null(), "corrupt layout falls back safely");
    assert_eq!(fs::read_to_string(t._d.path().join("data/layout.json")).unwrap(), "{broken", "the unreadable file is preserved");
    t.ok("fs.recovery_save", json!({"path": "doc.md", "text": "unsaved words", "base_mtime_ms": 5}));
    let l = t.ok("fs.recovery_list", json!({})); assert_eq!(l["buffers"][0]["text"], "unsaved words"); assert_eq!(l["buffers"][0]["path"], "doc.md");
    t.ok("fs.recovery_clear", json!({"path": "doc.md"})); assert!(t.ok("fs.recovery_list", json!({}))["buffers"].as_array().unwrap().is_empty());
}

#[test]
fn copy_and_duplicate_never_overwrite_and_stay_inside_the_repository() {
    let t = t();
    fs::create_dir_all(t.root.join("dir/sub")).unwrap(); fs::write(t.root.join("dir/sub/a.txt"), "A").unwrap(); fs::write(t.root.join("f.txt"), "F").unwrap();
    t.ok("fs.copy", json!({"from": "f.txt", "to": "f copy.txt"}));
    assert_eq!(fs::read_to_string(t.root.join("f copy.txt")).unwrap(), "F");
    t.ok("fs.copy", json!({"from": "dir", "to": "dir copy"}));
    assert_eq!(fs::read_to_string(t.root.join("dir copy/sub/a.txt")).unwrap(), "A");
    assert_eq!(t.c("fs.copy", json!({"from": "f.txt", "to": "f copy.txt"})).unwrap_err().kind, "already_exists");
    assert_eq!(fs::read_to_string(t.root.join("f copy.txt")).unwrap(), "F", "existing file untouched");
    assert!(t.c("fs.copy", json!({"from": "dir", "to": "dir/sub/inner"})).is_err(), "folder into itself refused");
    for bad in ["../x", ".git/HEAD"] { assert_eq!(t.c("fs.copy", json!({"from": "f.txt", "to": bad})).unwrap_err().kind, "invalid_path"); }
    assert_eq!(t.c("fs.copy", json!({"from": "nope", "to": "z"})).unwrap_err().kind, "not_found");
}
