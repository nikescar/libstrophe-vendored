//! WebSocket interactive chat: connect, send stdin lines as chat messages, print received messages.
//!
//! The stdin thread pre-queues `<presence/>` before reading — the WebSocket loop delivers it
//! after auth completes.  The thread is the sole channel sender; typing `quit` or closing
//! stdin drops it → `connect_websocket` sends `<close/>` and exits cleanly.
//!
//! Usage: websocket_sendrecv <jid> <pass> [<to-jid>]
#![forbid(unsafe_code)]
#![cfg(feature = "websocket")]

mod common;
use common::{discover_ws_url, XmppConfig};
use libstrophe_vendored::xmpp::{websocket::connect_websocket, XmppEvent};
use std::io::BufRead;
use std::thread;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let config = XmppConfig::from_env_and_args(
        args.first().map(String::as_str),
        args.get(1).map(String::as_str),
        None,
        None,
        None,
    );
    let to_jid = args.get(2).cloned().unwrap_or_else(|| config.jid.clone());
    let url = config.ws_url.clone().or_else(|| discover_ws_url(&config.jid));
    let (true, Some(url)) = (config.is_valid(), url) else {
        eprintln!(
            "Usage: websocket_sendrecv <jid> <pass> [<to-jid>]\n\
             Env:   XMPP_JID  XMPP_PASS  XMPP_WS_URL\n\
             WS URL auto-discovered via host-meta if not set"
        );
        std::process::exit(1);
    };

    let (tx, rx) = async_channel::unbounded::<String>();

    // Sole sender.  Pre-queue presence so the server routes messages here;
    // the WebSocket loop will deliver it after auth completes.
    thread::spawn(move || {
        let _ = tx.send_blocking("<presence/>".into());
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(body) = line else { break };
            if body.trim() == "quit" {
                break;
            }
            eprintln!("you → {to_jid}: {body}");
            let xml = format!(
                "<message type='chat' to='{to_jid}'><body>{}</body></message>",
                xml_escape(&body)
            );
            if tx.send_blocking(xml).is_err() {
                break;
            }
        }
        // tx dropped → channel closes → connect_websocket terminates
    });

    smol::block_on(connect_websocket(&url, &config.jid, &config.password, rx, |event| {
        match event {
            XmppEvent::Connect => {
                eprintln!("connected — type a message and press Enter (\"quit\" to exit)");
                true
            }
            XmppEvent::Stanza(xml) if xml.starts_with("<message") => {
                let from = attr(&xml, "from").unwrap_or("?");
                let body = inner(&xml, "body").unwrap_or_default();
                if !body.is_empty() {
                    println!("{from}: {body}");
                }
                true
            }
            XmppEvent::Stanza(_) => true,
            XmppEvent::Disconnect => {
                eprintln!("disconnected");
                false
            }
            XmppEvent::Error(msg) => {
                eprintln!("ERROR: {msg}");
                false
            }
        }
    }))?;

    Ok(())
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
}

fn attr<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let tag = &xml[..xml.find('>')?];
    ['\'', '"'].iter().find_map(|q| {
        let start = tag.find(&format!(" {name}={q}"))? + name.len() + 3;
        Some(&tag[start..start + tag[start..].find(*q)?])
    })
}

fn inner<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let open = xml.find(&format!("<{name}>"))? + name.len() + 2;
    Some(&xml[open..open + xml[open..].find(&format!("</{name}>"))?])
}
