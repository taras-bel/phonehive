// cnf.rs — Cisco IP phone SEP configuration: extract the service URLs.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhoneConfig {
    pub directory_url: Option<String>,
    pub authentication_url: Option<String>,
    pub information_url: Option<String>,
    pub services_url: Option<String>,
    pub process_node: Option<String>,
}

fn tag_value(text: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let s = text.find(&open)? + open.len();
    let e = text[s..].find(&close)? + s;
    let v = text[s..e].trim();
    if v.is_empty() {
        None
    } else {
        Some(v.to_string())
    }
}

/// Parse the tags the original tool reads from `SEP*.cnf.xml`.
pub fn parse(text: &str) -> PhoneConfig {
    PhoneConfig {
        directory_url: tag_value(text, "directoryURL"),
        authentication_url: tag_value(text, "authenticationURL"),
        information_url: tag_value(text, "informationURL"),
        services_url: tag_value(text, "servicesURL"),
        process_node: tag_value(text, "processNodeName"),
    }
}

/// Split an absolute URL into (https?, host, port, path).
pub fn split_url(url: &str) -> Option<(bool, String, u16, String)> {
    let (https, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return None;
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().ok()?),
        None => (authority.to_string(), if https { 443 } else { 80 }),
    };
    Some((https, host, port, path.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<device>
<authenticationURL>http://ucm1:8080/ccmcip/authenticate.jsp</authenticationURL>
<directoryURL>http://ucm1:8080/ccmcip/xmldirectory.jsp</directoryURL>
<informationURL></informationURL>
<servicesURL>https://ucm1:8443/ccmcip/getservicesmenu.jsp</servicesURL>
<processNodeName>ucm1</processNodeName>
</device>"#;

    #[test]
    fn parses_urls() {
        let c = parse(SAMPLE);
        assert_eq!(c.directory_url.as_deref(), Some("http://ucm1:8080/ccmcip/xmldirectory.jsp"));
        assert_eq!(c.authentication_url.as_deref(), Some("http://ucm1:8080/ccmcip/authenticate.jsp"));
        assert_eq!(c.information_url, None);
        assert_eq!(c.services_url.as_deref(), Some("https://ucm1:8443/ccmcip/getservicesmenu.jsp"));
        assert_eq!(c.process_node.as_deref(), Some("ucm1"));
    }

    #[test]
    fn splits_urls() {
        assert_eq!(
            split_url("http://ucm1:8080/ccmcip/xmldirectory.jsp"),
            Some((false, "ucm1".into(), 8080, "/ccmcip/xmldirectory.jsp".into()))
        );
        assert_eq!(
            split_url("https://ucm.example/x"),
            Some((true, "ucm.example".into(), 443, "/x".into()))
        );
        assert_eq!(split_url("ftp://nope"), None);
    }
}
