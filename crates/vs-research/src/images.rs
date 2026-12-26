//! Download reference photos found during research into the project.

use std::path::Path;

use vs_project::photos::{self, PhotoSource};

use crate::ReferenceImage;

/// Smallest usable photo: shorter side in pixels.
pub const MIN_SIDE: u32 = 400;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Downloaded {
    pub saved: Vec<String>,
    /// URL and why it was skipped.
    pub skipped: Vec<(String, String)>,
}

/// Check bytes are a real image of usable size; returns (width, height).
pub fn check_image(bytes: &[u8]) -> Result<(u32, u32), String> {
    if photos::sniff(bytes).is_none() {
        return Err("not an image".into());
    }
    let img = image::load_from_memory(bytes).map_err(|e| format!("can't decode: {e}"))?;
    let (w, h) = (img.width(), img.height());
    if w.min(h) < MIN_SIDE {
        return Err(format!("too small ({w}x{h})"));
    }
    Ok((w, h))
}

fn fingerprint(bytes: &[u8]) -> u64 {
    // FNV-1a over the whole file: identical images found on two pages are skipped.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// An address on the public internet (not this computer, the local
/// network or another private range).
pub fn is_public(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.is_multicast()
                || v.is_documentation()
                || o[0] == 0
                || (o[0] == 100 && (o[1] & 0xc0) == 64)
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || o[0] >= 240)
        }
        IpAddr::V6(v) => {
            if let Some(m) = v.to_ipv4_mapped() {
                return is_public(IpAddr::V4(m));
            }
            let s = v.segments();
            !(v.is_loopback()
                || v.is_unspecified()
                || v.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80)
        }
    }
}

/// Only https links to hosts on the public internet may be fetched.
pub fn public_https(url: &reqwest::Url) -> Result<(), String> {
    use std::net::ToSocketAddrs;
    if url.scheme() != "https" {
        return Err("only https links can be downloaded".into());
    }
    let host = url.host_str().ok_or("the link has no host")?;
    let addrs: Vec<_> = (host, url.port_or_known_default().unwrap_or(443))
        .to_socket_addrs()
        .map_err(|_| format!("can't find the host {host}"))?
        .collect();
    if addrs.is_empty() || addrs.iter().any(|a| !is_public(a.ip())) {
        return Err(format!(
            "{host} is not a public web address: only pictures from the public internet can be downloaded"
        ));
    }
    Ok(())
}

/// Follow redirects only while every hop is held to the same rule.
pub fn public_redirects() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.error("too many redirects");
        }
        match public_https(attempt.url()) {
            Ok(()) => attempt.follow(),
            Err(e) => attempt.error(e),
        }
    })
}

pub async fn fetch(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let url = reqwest::Url::parse(url).map_err(|_| "not a web link".to_string())?;
    public_https(&url)?;
    let mut resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    if let Some(len) = resp.content_length() {
        if len as usize > photos::MAX_BYTES {
            return Err("file too large".into());
        }
    }
    // Never keep more than a photo may be, whatever the server sends.
    let mut bytes = Vec::new();
    while let Some(part) = resp.chunk().await.map_err(|e| e.to_string())? {
        bytes.extend_from_slice(&part);
        if bytes.len() > photos::MAX_BYTES {
            return Err("file too large".into());
        }
    }
    Ok(bytes)
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) VehicleStudio/0.1")
        .redirect(public_redirects())
        .build()
        .expect("http client")
}

/// Download up to `max` of the images into the project's photos.
pub async fn download(
    project: &Path,
    images: &[ReferenceImage],
    max: usize,
    origin: &str,
) -> Downloaded {
    let client = client();
    let mut seen: Vec<u64> = photos::list(project)
        .iter()
        .filter_map(|p| photos::read(project, &p.name).ok())
        .map(|b| fingerprint(&b))
        .collect();
    let mut out = Downloaded {
        saved: Vec::new(),
        skipped: Vec::new(),
    };
    for img in images {
        if out.saved.len() >= max {
            break;
        }
        let result = async {
            let bytes = fetch(&client, &img.image_url).await?;
            check_image(&bytes)?;
            let fp = fingerprint(&bytes);
            if seen.contains(&fp) {
                return Err("duplicate".to_string());
            }
            seen.push(fp);
            photos::add(
                project,
                "ref",
                &bytes,
                PhotoSource {
                    origin: origin.into(),
                    url: Some(img.image_url.clone()),
                    page_url: Some(img.page_url.clone()),
                    view: Some(img.view.clone()),
                    caption: (!img.caption.is_empty()).then(|| img.caption.clone()),
                    added: chrono::Utc::now(),
                },
            )
            .map_err(|e| e.to_string())
        }
        .await;
        match result {
            Ok(name) => out.saved.push(name),
            Err(e) => out.skipped.push((img.image_url.clone(), e)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(w, h, image::Rgb([200, 160, 20]));
        let mut out = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn checks_size_and_type() {
        assert_eq!(check_image(&png(800, 600)).unwrap(), (800, 600));
        assert!(check_image(&png(300, 600))
            .unwrap_err()
            .contains("too small"));
        assert!(check_image(b"<html>not an image</html>").is_err());
    }

    #[test]
    fn only_public_https_links_pass() {
        let ok = |u: &str| public_https(&reqwest::Url::parse(u).unwrap()).is_ok();
        assert!(ok("https://1.1.1.1/a.jpg"));
        for bad in [
            "http://1.1.1.1/a.jpg",
            "https://127.0.0.1/a.jpg",
            "https://192.168.1.1/a.jpg",
            "https://169.254.169.254/latest",
            "https://[::1]/a.jpg",
            "file:///etc/passwd",
        ] {
            assert!(!ok(bad), "{bad}");
        }
    }

    #[test]
    fn duplicates_have_equal_fingerprints() {
        assert_eq!(fingerprint(&png(500, 500)), fingerprint(&png(500, 500)));
        assert_ne!(fingerprint(&png(500, 500)), fingerprint(&png(500, 501)));
    }
}
