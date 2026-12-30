/// Network port used when a connection has no explicit port. Unknown kinds use SSH.
pub fn default_network_port(kind: &str) -> u64 {
    match kind {
        "ftp" => 21,
        "telnet" => 23,
        "rdp" => 3389,
        "vnc" => 5900,
        _ => 22,
    }
}
