use url::Url;

pub(crate) fn parse_svn_url(raw: &str) -> Result<Url, String> {
    let invalid = "Invalid SVN repository URL";
    let raw = raw.trim();
    let (_, rest) = raw.split_once("://").ok_or(invalid)?;
    let authority = rest.split('/').next().unwrap_or_default();
    if raw.contains(char::is_control) || raw.contains(['\\', '?', '#']) || authority.contains('@') {
        return Err(invalid.into());
    }
    let mut url = Url::parse(raw).map_err(|_| invalid)?;
    match url.scheme() {
        "file" => {
            let path = rest[authority.len()..].to_ascii_lowercase();
            if (!authority.is_empty() && !authority.eq_ignore_ascii_case("localhost"))
                || url.host().is_some()
                || path.is_empty()
                || path.starts_with("//")
                || path.contains("%2f")
                || path.contains("%5c")
                || path.contains("%00")
            {
                return Err("SVN file URLs must point to a local repository".into());
            }
        }
        "http" | "https" | "svn" => {
            let host = url.host_str().ok_or(invalid)?;
            if authority.is_empty() || host.is_empty() || url.port() == Some(0) {
                return Err(invalid.into());
            }
            // URL treats svn as a non-special scheme, so normalize its host explicitly.
            if url.scheme() == "svn" {
                let host = url::Host::parse(host).map_err(|_| invalid)?;
                url.set_host(Some(&host.to_string())).map_err(|_| invalid)?;
                if url.port() == Some(3690) {
                    url.set_port(None).map_err(|_| invalid)?;
                }
            }
        }
        _ => return Err("SVN requires an https://, http://, svn:// or file:/// URL".into()),
    }
    Ok(url)
}
