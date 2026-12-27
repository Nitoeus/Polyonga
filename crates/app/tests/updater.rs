//! Updates from a stand-in for GitHub on this computer.

use polyonga::updater::{download, find_release, setup_name};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;

const NEW: &[u8] = b"the new installer";

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Serves one release. `assets` gets the address of the server.
fn github(version: &'static str, assets: impl FnOnce(&str) -> Value) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let release = json!({ "tag_name": version, "body": "Better.", "assets": assets(&address) }).to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
            let path = lines.next().unwrap().split(' ').nth(1).unwrap().to_owned();
            // The rest of the request has to be read before answering.
            lines.by_ref().take_while(|l| !l.is_empty()).for_each(drop);
            let body = match path.as_str() {
                "/repos/me/polyonga/releases/latest" => release.clone().into_bytes(),
                "/setup" => NEW.to_vec(),
                "/hashes" => {
                    let (portable, setup) = (hash(b"portable"), hash(NEW));
                    format!("{portable} *Polyonga-0.4.0-Portable.zip\r\n{setup} *Polyonga-0.4.0-Setup.exe\r\n")
                        .into_bytes()
                }
                _ => Vec::new(),
            };
            let status = if body.is_empty() { "404 Not Found" } else { "200 OK" };
            write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
            stream.write_all(&body).unwrap();
        }
    });
    address
}

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("updater-{name}"));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    dir
}

fn setup(version: &str, url: &str, digest: Value) -> Value {
    json!({ "name": setup_name(version), "browser_download_url": format!("{url}/setup"), "digest": digest })
}

#[test]
fn downloads_a_newer_version() {
    let api = github("v9.1.0", |url| json!([setup("9.1.0", url, json!(format!("sha256:{}", hash(NEW))))]));
    let release = find_release(&api, "me/polyonga", "0.3.0").unwrap().expect("a newer version");
    assert_eq!((release.version.as_str(), release.notes.as_str()), ("9.1.0", "Better."));
    let mut last = 0.0;
    let path = download(&release, &folder("good"), |p| last = p).unwrap();
    assert_eq!(last, 1.0);
    assert_eq!(path.file_name().unwrap(), "Polyonga-9.1.0-Setup.exe");
    assert_eq!(std::fs::read(&path).unwrap(), NEW);
}

#[test]
fn accepts_a_list_of_hashes() {
    let api = github("v0.4.0", |url| {
        let list = json!({ "name": "SHA256SUMS.txt", "browser_download_url": format!("{url}/hashes"), "digest": null });
        json!([setup("0.4.0", url, Value::Null), list])
    });
    let release = find_release(&api, "me/polyonga", "0.3.0").unwrap().unwrap();
    download(&release, &folder("list"), |_| {}).unwrap();
}

#[test]
fn refuses_a_changed_download() {
    let api = github("v9.0.0", |url| json!([setup("9.0.0", url, json!(format!("sha256:{}", hash(b"other"))))]));
    let release = find_release(&api, "me/polyonga", "0.3.0").unwrap().unwrap();
    let folder = folder("bad");
    assert!(download(&release, &folder, |_| {}).is_err());
    assert!(!folder.exists(), "nothing is written");
}

#[test]
fn needs_a_newer_release_with_a_hash() {
    let asset = |url: &str| json!([setup("0.10.0", url, Value::Null)]);
    assert_eq!(find_release(&github("v0.3.0", asset), "me/polyonga", "0.3.0"), Ok(None));
    assert_eq!(find_release(&github("v0.2.9", asset), "me/polyonga", "0.3.0"), Ok(None));
    assert_eq!(find_release(&github("nightly", asset), "me/polyonga", "0.3.0"), Ok(None));
    assert!(find_release(&github("v0.10.0", asset), "me/polyonga", "0.3.0").is_err(), "no hash");
    assert!(find_release(&github("v0.11.0", asset), "me/polyonga", "0.3.0").is_err(), "no installer");
    assert_eq!(find_release(&github("v1.0.0", asset), "me/other", "0.3.0"), Ok(None), "nothing released");
    assert!(find_release("http://127.0.0.1:1", "me/polyonga", "0.3.0").is_err(), "offline");
}
