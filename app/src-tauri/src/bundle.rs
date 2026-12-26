//! The "Add to Claude Desktop" button: packs the connector installed beside
//! the app into a Claude Desktop extension (`.mcpb`, a zip with a manifest:
//! https://github.com/modelcontextprotocol/mcpb) and opens it, which makes
//! Claude Desktop ask whether to install it. Made on this PC from the
//! installed files, so it always matches the app's version. The release
//! workflow packs the same files with the official tool
//! (`scripts/make-mcpb.mjs`).

use std::io::Write;
use std::path::Path;

const MANIFEST: &str = include_str!("../mcpb/manifest.json");
const ICON: &[u8] = include_bytes!("../icons/icon.png");

/// The bundle's bytes: the server from `install_dir`, with the geometry
/// worker and its libraries when they are installed.
pub fn mcpb(install_dir: &Path, version: &str) -> Result<Vec<u8>, String> {
    let mut manifest: serde_json::Value =
        serde_json::from_str(MANIFEST).map_err(|e| e.to_string())?;
    manifest["version"] = version.into();
    let entry = manifest["server"]["entry_point"]
        .as_str()
        .ok_or("the manifest has no entry point")?
        .to_owned();
    let server = entry.trim_start_matches("server/");

    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, bytes: &[u8]| -> Result<(), String> {
        zip.start_file(name, options).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())
    };
    let text = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    add("manifest.json", &text)?;
    add("icon.png", ICON)?;
    let read = |p: &Path| {
        std::fs::read(p).map_err(|e| {
            format!(
                "couldn't read {} ({e}). Install Vehicle Studio again.",
                p.display()
            )
        })
    };
    add(&entry, &read(&install_dir.join(server))?)?;
    let worker = install_dir.join("vs-worker.exe");
    if worker.is_file() {
        add("server/vs-worker.exe", &read(&worker)?)?;
        let libs = std::fs::read_dir(install_dir.join("occt"));
        for e in libs.into_iter().flatten().flatten() {
            if e.path().is_file() {
                add(
                    &format!("server/occt/{}", e.file_name().to_string_lossy()),
                    &read(&e.path())?,
                )?;
            }
        }
    }
    for f in [
        "THIRD-PARTY-LICENSES.md",
        "LICENSE_LGPL_21.txt",
        "OCCT_LGPL_EXCEPTION.txt",
    ] {
        if let Ok(bytes) = std::fs::read(install_dir.join(f)) {
            add(f, &bytes)?;
        }
    }
    zip.finish()
        .map(|c| c.into_inner())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    #[test]
    fn bundle_has_the_server_and_what_it_needs() {
        let d = std::env::temp_dir().join(format!("vs-mcpb-{}", std::process::id()));
        std::fs::create_dir_all(d.join("occt")).unwrap();
        assert!(super::mcpb(&d, "0.1.2").is_err(), "no server, no bundle");
        std::fs::write(d.join("vehicle-studio-mcp.exe"), "server").unwrap();
        std::fs::write(d.join("vs-worker.exe"), "worker").unwrap();
        std::fs::write(d.join("occt/TKernel.dll"), "lib").unwrap();
        let bytes = super::mcpb(&d, "0.1.2").unwrap();
        if let Some(keep) = std::env::var_os("VS_KEEP_MCPB") {
            std::fs::write(keep, &bytes).unwrap();
        }
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut text = String::new();
        z.by_name("manifest.json")
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        let m: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(m["version"], "0.1.2");
        for f in [
            m["server"]["entry_point"].as_str().unwrap(),
            m["icon"].as_str().unwrap(),
            "server/vs-worker.exe",
            "server/occt/TKernel.dll",
        ] {
            assert!(z.by_name(f).is_ok(), "{f}");
        }
        let _ = std::fs::remove_dir_all(d);
    }
}
