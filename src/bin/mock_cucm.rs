// mock_cucm.rs — test-only Cisco CallManager corporate directory service.
// Answers xmldirectoryinput.jsp with CiscoIPPhoneDirectory XML filtered by
// the SearchFilter (substring, case-insensitive; empty/space = everything).
//
// Usage: mock_cucm <port> [pagecap]
// With pagecap > 0 each response is truncated to that many matching
// entries (emulating a CUCM result cap), which exercises ace --paginate.
// The dataset is the 5 base entries plus 55 generated "Agent AAA-NNN"
// entries sharing long prefixes (60 entries total).

use axum::{extract::State, routing::post, Router};
use std::sync::Arc;

const BASE_ENTRIES: &[(&str, &str)] = &[
    ("John Doe", "1001"),
    ("Jane Smith", "1002"),
    ("Bob Brown", "1003"),
    ("Alice Cooper", "1004"),
    ("Dave Jones", "1005"),
];

fn all_entries() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = BASE_ENTRIES.iter().map(|(n, p)| (n.to_string(), p.to_string())).collect();
    for i in 0..55 {
        v.push((format!("Agent AAA-{:03}", i), format!("{}", 2000 + i)));
    }
    v
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

async fn directory(State(cap): State<Arc<usize>>, body: String) -> String {
    // crude extraction of the search filter
    let filter = if let Some(s) = body.find("<SearchFilter>") {
        let after = &body[s + "<SearchFilter>".len()..];
        match after.find("</SearchFilter>") {
            Some(e) => after[..e].trim().to_string(),
            None => String::new(),
        }
    } else {
        String::new()
    };

    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<CiscoIPPhoneDirectory>\n<Title>Corporate Directory</Title>\n<Prompt>Select an entry</Prompt>\n");
    let f = filter.to_lowercase();
    let entries = all_entries();
    let mut emitted = 0usize;
    for (name, phone) in &entries {
        if *cap > 0 && emitted >= *cap {
            break;
        }
        if f.is_empty() || name.to_lowercase().contains(&f) {
            out.push_str(&format!(
                "<DirectoryEntry>\n<Name>{}</Name>\n<Telephone>{}</Telephone>\n</DirectoryEntry>\n",
                xml_escape(name), phone
            ));
            emitted += 1;
        }
    }
    out.push_str("</CiscoIPPhoneDirectory>\n");
    out
}

#[tokio::main]
async fn main() {
    let port: u16 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(18112);
    let cap: usize = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let app = Router::new()
        .route("/ccmcip/xmldirectoryinput.jsp", post(directory))
        .route("/ccmcip/xmldirectory.jsp", post(directory))
        .with_state(Arc::new(cap));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.expect("bind mock CUCM");
    println!("mock CUCM directory on http://127.0.0.1:{}", port);
    axum::serve(listener, app).await.unwrap();
}
