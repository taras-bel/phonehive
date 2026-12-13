// directory.rs — Cisco IP Phone directory XML: request building and parsing.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub phone: String,
}

pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The XML a Cisco IP phone posts to xmldirectoryinput.jsp.
pub fn search_xml(filter: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<CiscoIPPhoneDirectorySearch>\n<SearchFilter>{}</SearchFilter>\n</CiscoIPPhoneDirectorySearch>\n",
        xml_escape(filter)
    )
}

fn extract_tag(block: &str, tag: &str) -> String {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    if let Some(s) = block.find(&open) {
        let after = &block[s + open.len()..];
        if let Some(e) = after.find(&close) {
            return xml_unescape(after[..e].trim());
        }
    }
    String::new()
}

/// Parse a CiscoIPPhoneDirectory response into entries.
pub fn parse_directory(xml: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(pos) = rest.find("<DirectoryEntry>") {
        let after = &rest[pos + "<DirectoryEntry>".len()..];
        let end = after.find("</DirectoryEntry>").unwrap_or(after.len());
        let block = &after[..end];
        let name = extract_tag(block, "Name");
        let phone = extract_tag(block, "Telephone");
        if !name.is_empty() || !phone.is_empty() {
            out.push(Entry { name, phone });
        }
        rest = if end < after.len() { &after[end + "</DirectoryEntry>".len()..] } else { "" };
        if rest.is_empty() {
            break;
        }
    }
    out
}

pub fn seeds_from(s: &str) -> Vec<String> {
    s.split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

/// Alphabet used to deepen a truncated search filter during pagination:
/// every seed character plus the separators that occur inside names.
pub const EXPAND_CHARS: &[char] = &[
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's',
    't', 'u', 'v', 'w', 'x', 'y', 'z', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '-', ' ',
];

/// Child filters for one pagination step: a blank filter expands to the
/// single characters themselves, any other filter is extended by one char.
pub fn expand_filter(filter: &str) -> Vec<String> {
    if filter.trim().is_empty() {
        EXPAND_CHARS.iter().map(|c| c.to_string()).collect()
    } else {
        EXPAND_CHARS.iter().map(|c| format!("{}{}", filter, c)).collect()
    }
}

/// Default seeds: every letter and digit (the original enumerates by prefix).
pub fn default_seeds() -> Vec<String> {
    let mut v: Vec<String> = ('a'..='z').map(|c| c.to_string()).collect();
    v.extend(('0'..='9').map(|c| c.to_string()));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<CiscoIPPhoneDirectory>
<Title>Corporate Directory</Title>
<Prompt>Select an entry</Prompt>
<DirectoryEntry>
<Name>John Doe</Name>
<Telephone>1001</Telephone>
</DirectoryEntry>
<DirectoryEntry>
<Name>Jane &amp; Co</Name>
<Telephone>1002</Telephone>
</DirectoryEntry>
</CiscoIPPhoneDirectory>"#;

    #[test]
    fn parses_entries_and_entities() {
        let e = parse_directory(SAMPLE);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0], Entry { name: "John Doe".into(), phone: "1001".into() });
        assert_eq!(e[1].name, "Jane & Co");
        assert_eq!(e[1].phone, "1002");
    }

    #[test]
    fn empty_response() {
        assert!(parse_directory("<CiscoIPPhoneDirectory></CiscoIPPhoneDirectory>").is_empty());
        assert!(parse_directory("garbage").is_empty());
    }

    #[test]
    fn search_xml_escapes() {
        let x = search_xml("a<b&c");
        assert!(x.contains("<SearchFilter>a&lt;b&amp;c</SearchFilter>"));
        assert!(x.contains("CiscoIPPhoneDirectorySearch"));
    }

    #[test]
    fn pagination_expansion() {
        let root = expand_filter(" ");
        assert_eq!(root.len(), EXPAND_CHARS.len());
        assert!(root.contains(&"a".to_string()));
        assert!(root.contains(&"-".to_string()));
        let child = expand_filter("aaa-");
        assert!(child.contains(&"aaa-0".to_string()));
        assert!(child.contains(&"aaa-9".to_string()));
        assert_eq!(child.len(), EXPAND_CHARS.len());
        // a blank-ish filter behaves like the root
        assert_eq!(expand_filter(""), root);
    }

    #[test]
    fn seeds() {
        assert_eq!(seeds_from(" ab , ,cd "), vec!["ab", "cd"]);
        assert_eq!(default_seeds().len(), 36);
        assert_eq!(xml_unescape("&lt;x&gt;"), "<x>");
    }
}
