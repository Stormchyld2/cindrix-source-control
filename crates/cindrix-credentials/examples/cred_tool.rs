//! Test helper for native verification. Prints only presence, never a value.
//!   cred_tool exists <account>          -> prints "present" or "absent"
//!   cred_tool set <account> <value>     -> refuses unless SC_ALLOW_CREDMAN_WRITE=1 and the account is currently absent
//!   cred_tool delete <account>          -> refuses unless SC_ALLOW_CREDMAN_WRITE=1
use cindrix_credentials::{default_store, Secret};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let store = default_store();
    let allow = std::env::var("SC_ALLOW_CREDMAN_WRITE").ok().as_deref() == Some("1");
    match (a.get(1).map(String::as_str), a.get(2)) {
        (Some("exists"), Some(acct)) => println!("{}", if store.get(acct).unwrap().is_some() { "present" } else { "absent" }),
        (Some("set"), Some(acct)) if allow => {
            assert!(store.get(acct).unwrap().is_none(), "refusing to overwrite an existing credential");
            store.set(acct, &Secret::new(a.get(3).expect("value"))).unwrap(); println!("set");
        }
        (Some("delete"), Some(acct)) if allow => { store.delete(acct).unwrap(); println!("deleted"); }
        _ => { eprintln!("usage / refused (set SC_ALLOW_CREDMAN_WRITE=1 for set/delete)"); std::process::exit(2); }
    }
}
