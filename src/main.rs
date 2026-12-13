// PhoneHive — VoIP Corporate Directory enumeration.
// FOR AUTHORIZED TESTING ONLY.
//
// Mimics a Cisco IP phone: posts directory search XML to CallManager's
// xmldirectoryinput.jsp and collects the name/extension pairs it returns.
//
// Usage:
//   ace -h <host> [-p 80] [-u /ccmcip/xmldirectoryinput.jsp] [--https] [--insecure]
//       [-s seed1,seed2] [--list-all] [-o entries.csv] [-t timeout] [-v]
//       [--paginate] [--page-size N] [--max-depth N]
//
// C original: ace (ucsniff, SourceForge).

use phonehive::directory;
use anyhow::Result;
use clap::{ArgAction, Parser};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Parser, Debug)]
#[command(name = "phonehive", version = "1.11.0",
          about = "VoIP Corporate Directory enumeration (Rust port, authorized testing only)",
          disable_help_flag = true)]
struct Args {
    /// CallManager host (or derive it from --cnf / --tftp)
    #[arg(short = 'h', long)]
    host: Option<String>,
    /// Local SEP phone config (.cnf.xml) to read directory/auth URLs from
    #[arg(long)]
    cnf: Option<PathBuf>,
    /// TFTP server to fetch SEP<MAC>.cnf.xml from
    #[arg(long)]
    tftp: Option<String>,
    /// TFTP port (69)
    #[arg(long = "tftp-port", default_value_t = 69)]
    tftp_port: u16,
    /// Phone MAC address (required with --tftp)
    #[arg(long)]
    mac: Option<String>,
    /// Save the fetched phone config to this file
    #[arg(long = "save-cnf")]
    save_cnf: Option<PathBuf>,
    /// Basic-auth user for the directory service
    #[arg(long)]
    user: Option<String>,
    /// Basic-auth password
    #[arg(long)]
    pass: Option<String>,
    /// Port
    #[arg(short = 'p', long, default_value_t = 80)]
    port: u16,
    /// Directory service path
    #[arg(short = 'u', long, default_value = "/ccmcip/xmldirectoryinput.jsp")]
    path: String,
    /// Use HTTPS
    #[arg(long)]
    https: bool,
    /// Accept invalid TLS certificates
    #[arg(long)]
    insecure: bool,
    /// Seed prefixes, comma separated (default: a-z, 0-9)
    #[arg(short = 's', long)]
    seeds: Option<String>,
    /// One query with an empty filter (all entries the server returns)
    #[arg(long = "list-all")]
    list_all: bool,
    /// Paginate truncated results: when a response fills a whole page,
    /// deepen the search filter by one character (BFS) until pages shrink
    #[arg(long)]
    paginate: bool,
    /// Page size that signals a truncated response (100)
    #[arg(long = "page-size", default_value_t = 100)]
    page_size: usize,
    /// Maximum filter-deepening depth for --paginate (6)
    #[arg(long = "max-depth", default_value_t = 6)]
    max_depth: usize,
    /// Save name;phone pairs to a CSV file
    #[arg(short = 'o', long)]
    output: Option<PathBuf>,
    /// Write results as JSON
    #[arg(short = 'j', long)]
    json: Option<PathBuf>,
    /// Request timeout (seconds)
    #[arg(short = 't', long, default_value_t = 10)]
    timeout: u64,
    /// Verbose
    #[arg(short = 'v', long)]
    verbose: bool,
    /// Print help
    #[arg(long, action = ArgAction::Help)]
    help: Option<bool>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    // ---- resolve the phone config (local file or TFTP) ----
    let mut host = args.host.clone();
    let mut port = args.port;
    let mut path = args.path.clone();
    let mut https = args.https;
    let mut cnf: Option<phonehive::cnf::PhoneConfig> = None;

    let cnf_text: Option<String> = if let Some(p) = &args.cnf {
        Some(std::fs::read_to_string(p).map_err(|e| anyhow::anyhow!("cannot read {}: {}", p.display(), e))?)
    } else if let Some(server) = &args.tftp {
        let mac = args
            .mac
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("--tftp requires --mac"))?;
        let clean: String = mac.chars().filter(|c| c.is_ascii_hexdigit()).collect::<String>().to_ascii_uppercase();
        if clean.len() != 12 {
            anyhow::bail!("--mac must contain 12 hex digits (got '{}')", mac);
        }
        let filename = format!("SEP{}.cnf.xml", clean);
        println!("[*] TFTP {}:{} <- {}", server, args.tftp_port, filename);
        let bytes = phonehive::tftp::get(server, args.tftp_port, &filename, Duration::from_secs(args.timeout.max(1)), 3)?;
        if let Some(save) = &args.save_cnf {
            std::fs::write(save, &bytes)?;
            println!("[+] phone config saved to {}", save.display());
        }
        Some(String::from_utf8_lossy(&bytes).to_string())
    } else {
        None
    };

    if let Some(text) = &cnf_text {
        let c = phonehive::cnf::parse(text);
        if let Some(u) = &c.authentication_url {
            println!("[*] authentication URL: {}", u);
        }
        if let Some(u) = &c.process_node {
            println!("[*] process node: {}", u);
        }
        if let Some(u) = &c.directory_url {
            if host.is_none() {
                if let Some((h, hp, hport, hpath)) = phonehive::cnf::split_url(u) {
                    https = h;
                    host = Some(hp);
                    port = hport;
                    path = hpath;
                }
            }
        }
        cnf = Some(c);
    }

    let host = host.ok_or_else(|| anyhow::anyhow!("no target: pass -h <host>, --cnf <file> or --tftp <server> --mac <mac>"))?;
    let scheme = if https { "https" } else { "http" };
    let url = format!("{}://{}:{}{}", scheme, host, port, path);

    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(args.insecure)
        .timeout(Duration::from_secs(args.timeout.max(1)))
        .build()?;

    let queries: Vec<String> = if args.list_all {
        vec![" ".to_string()]
    } else {
        match &args.seeds {
            Some(s) => directory::seeds_from(s),
            None => directory::default_seeds(),
        }
    };

    println!("PhoneHive 1.11  target {}  ({} quer{})",
             url, queries.len(), if queries.len() == 1 { "y" } else { "ies" });

    let mut all: BTreeMap<String, directory::Entry> = BTreeMap::new();
    let mut queue: VecDeque<(String, usize)> = queries.iter().map(|q| (q.clone(), 0usize)).collect();
    let mut seen_filters: HashSet<String> = queries.iter().cloned().collect();
    let mut expanded = 0usize;
    while let Some((q, depth)) = queue.pop_front() {
        let body = directory::search_xml(&q);
        let mut req = client
            .post(&url)
            .header("Content-Type", "text/xml")
            .body(body);
        if let (Some(u), Some(p)) = (&args.user, &args.pass) {
            req = req.basic_auth(u, Some(p));
        }
        match req.send().await {
            Ok(resp) => {
                let status = resp.status();
                let text = resp.text().await.unwrap_or_default();
                let entries = directory::parse_directory(&text);
                if args.verbose {
                    println!("[.] seed '{}' -> {} ({} bytes, {} entries)", q, status, text.len(), entries.len());
                }
                let page_full = args.paginate && args.page_size > 0 && entries.len() >= args.page_size;
                for e in entries {
                    all.entry(format!("{}|{}", e.phone, e.name)).or_insert(e);
                }
                if page_full {
                    if depth < args.max_depth {
                        let children = directory::expand_filter(&q);
                        let mut added = 0usize;
                        for child in children {
                            if seen_filters.insert(child.clone()) {
                                queue.push_back((child, depth + 1));
                                added += 1;
                            }
                        }
                        expanded += 1;
                        if args.verbose {
                            println!("[.] page full at '{}' ({} entries): expanding +{} filters (depth {})",
                                     q, args.page_size, added, depth + 1);
                        }
                    } else if args.verbose {
                        println!("[!] page full at '{}' but max depth {} reached", q, args.max_depth);
                    }
                }
            }
            Err(e) => println!("[!] seed '{}': {}", q, e),
        }
    }
    if args.paginate && args.verbose {
        println!("[*] pagination expanded {} truncated page(s)", expanded);
    }

    println!("\n{:<40} {}", "NAME", "PHONE");
    println!("{}", "-".repeat(60));
    for e in all.values() {
        println!("{:<40} {}", e.name, e.phone);
    }
    println!("\n[+] {} unique entr{}", all.len(), if all.len() == 1 { "y" } else { "ies" });

    if let Some(p) = &args.output {
        let text = all.values().map(|e| format!("{};{}", e.name, e.phone)).collect::<Vec<_>>().join("\n");
        std::fs::write(p, text + "\n")?;
        println!("[+] saved to {}", p.display());
    }
    if let Some(p) = &args.json {
        let entries: Vec<String> = all
            .values()
            .map(|e| {
                format!(
                    "{{\"name\": \"{}\", \"phone\": \"{}\"}}",
                    e.name.replace('\\', "\\\\").replace('"', "\\\""),
                    e.phone.replace('"', "\\\"")
                )
            })
            .collect();
        let text = format!("{{\n  \"target\": \"{}\",\n  \"entries\": [{}]\n}}\n", url, entries.join(", "));
        std::fs::write(p, text)?;
        println!("[+] JSON written to {}", p.display());
    }
    if args.verbose {
        if let Some(c) = &cnf {
            if let Some(u) = &c.information_url {
                println!("[.] information URL: {}", u);
            }
            if let Some(u) = &c.services_url {
                println!("[.] services URL: {}", u);
            }
        }
    }
    Ok(())
}
