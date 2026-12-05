//! XEP-0156 host-meta endpoint discovery.
//!
//! Fetches `https://{domain}/.well-known/host-meta` and extracts XMPP
//! alternative-connection URLs from the XRD document.
#![forbid(unsafe_code)]

use super::error::{Error, Result};
use super::net;
use futures_util::io::{AsyncReadExt, AsyncWriteExt, BufReader};

/// Discovered alternative-connection endpoints for an XMPP domain.
#[derive(Debug, Default, Clone)]
pub struct HostMeta {
    /// `urn:xmpp:alt-connections:xbosh` href
    pub bosh_url: Option<String>,
    /// `urn:xmpp:alt-connections:websocket` href
    pub ws_url: Option<String>,
}

/// Fetch and parse `https://{domain}/.well-known/host-meta`.
pub async fn discover(domain: &str) -> Result<HostMeta> {
    let url = format!("https://{domain}/.well-known/host-meta");
    let ep = net::parse_url(&url)?;
    let transport = net::connect(&ep).await?;
    let mut io = BufReader::new(transport);
    let req = format!(
        "GET /.well-known/host-meta HTTP/1.1\r\nHost: {}\r\nAccept: application/xrd+xml\r\nConnection: close\r\n\r\n",
        ep.host_header()
    );
    io.write_all(req.as_bytes()).await.map_err(|_| Error::Io)?;
    io.flush().await.map_err(|_| Error::Io)?;

    let mut raw = Vec::new();
    io.read_to_end(&mut raw).await.map_err(|_| Error::Io)?;
    let text = String::from_utf8(raw).map_err(|_| Error::Protocol)?;

    // Split headers from body on double CRLF (or LF).
    let (head, body) = text
        .split_once("\r\n\r\n")
        .or_else(|| text.split_once("\n\n"))
        .ok_or(Error::Protocol)?;
    let status: u16 = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .ok_or(Error::Protocol)?;
    if status != 200 {
        return Err(Error::Protocol);
    }
    Ok(parse_xrd(body))
}

fn parse_xrd(xml: &str) -> HostMeta {
    HostMeta {
        bosh_url: href_for_rel(xml, "urn:xmpp:alt-connections:xbosh"),
        ws_url: href_for_rel(xml, "urn:xmpp:alt-connections:websocket"),
    }
}

/// Scan XRD XML for a `<Link rel="…" href="…"/>` matching `rel`, return href.
fn href_for_rel(xml: &str, rel: &str) -> Option<String> {
    for line in xml.lines() {
        if !line.contains(rel) {
            continue;
        }
        if let Some(v) = attr_val(line, "href") {
            return Some(v.to_owned());
        }
    }
    None
}

fn attr_val<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    for q in ['"', '\''] {
        let needle = format!("{name}={q}");
        if let Some(start) = tag.find(&needle) {
            let vs = start + needle.len();
            if let Some(end) = tag[vs..].find(q) {
                return Some(&tag[vs..vs + end]);
            }
        }
    }
    None
}
