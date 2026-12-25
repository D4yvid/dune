//! The client address every limiter keys on: the TCP peer, or the address a
//! trusted proxy forwarded in `X-Forwarded-For`.

use std::net::{IpAddr, SocketAddr};

use ipnet::{IpNet, Ipv6Net};

/// Proxies whose `X-Forwarded-For` is believed: addresses or CIDR ranges.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustedProxies(Vec<IpNet>);

/// An entry of the trusted proxy list that is neither an IP nor a CIDR.
#[derive(Debug, thiserror::Error)]
#[error("not an IP address or CIDR range: {0:?}")]
pub struct InvalidProxy(pub String);

impl TrustedProxies {
    /// Parses addresses (`10.0.0.1`) and ranges (`10.0.0.0/8`, `fd00::/8`).
    /// Each entry is trimmed and empty entries are ignored.
    pub fn parse<S: AsRef<str>>(entries: &[S]) -> Result<TrustedProxies, InvalidProxy> {
        entries
            .iter()
            .map(|entry| entry.as_ref().trim())
            .filter(|entry| !entry.is_empty())
            .map(parse_net)
            .collect::<Result<Vec<_>, _>>()
            .map(TrustedProxies)
    }

    /// Whether no proxy is trusted.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn contains(&self, ip: IpAddr) -> bool {
        self.0.iter().any(|net| net.contains(&ip))
    }

    /// The client address for a request from `peer` carrying the given raw
    /// `X-Forwarded-For` header values. Only a trusted peer's header counts:
    /// it is split on commas byte-wise (so a non-ASCII byte spoils only its
    /// own entry), read from the right, skipping trusted proxies, and the
    /// first untrusted address is the client. An unparsable entry counts as
    /// an untrusted client: the walk ends at the last address read.
    pub fn client_ip<'a>(&self, peer: IpAddr, forwarded: impl Iterator<Item = &'a [u8]>) -> IpAddr {
        let mut client = peer.to_canonical();

        if !self.contains(client) {
            return client;
        }

        let hops: Vec<&[u8]> = forwarded
            .flat_map(|value| value.split(|byte| *byte == b','))
            .collect();

        for hop in hops.iter().rev() {
            let Some(ip) = parse_hop(hop) else {
                break;
            };

            client = ip;

            if !self.contains(ip) {
                break;
            }
        }

        client
    }
}

/// The key limiters count `ip` under: IPv4 (including IPv4-mapped IPv6) as
/// is, IPv6 truncated to its first `ipv6_prefix` bits, so one host with a
/// whole prefix gets one budget.
#[must_use]
pub fn limit_key(ip: IpAddr, ipv6_prefix: u8) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => {
            Ipv6Net::new(v6, ipv6_prefix).map_or(IpAddr::V6(v6), |net| IpAddr::V6(net.network()))
        }
        v4 => v4,
    }
}

fn parse_net(entry: &str) -> Result<IpNet, InvalidProxy> {
    entry
        .parse::<IpNet>()
        .or_else(|_| entry.parse::<IpAddr>().map(IpNet::from))
        .map_err(|_| InvalidProxy(entry.to_owned()))
}

/// One `X-Forwarded-For` entry: an address, optionally with a port.
fn parse_hop(hop: &[u8]) -> Option<IpAddr> {
    let hop = std::str::from_utf8(hop).ok()?.trim();

    hop.parse::<IpAddr>()
        .or_else(|_| hop.parse::<SocketAddr>().map(|addr| addr.ip()))
        .ok()
        .map(|ip| ip.to_canonical())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn headers<'a>(values: &'a [&'a str]) -> impl Iterator<Item = &'a [u8]> {
        values.iter().map(|value| value.as_bytes())
    }

    fn proxies(entries: &[&str]) -> TrustedProxies {
        TrustedProxies::parse(entries).unwrap()
    }

    #[test]
    fn parses_addresses_and_ranges_trimmed_and_skips_empty_entries() {
        let parsed = proxies(&[" 10.0.0.0/8", "192.168.1.5 ", "", "fd00::/8"]);

        assert_eq!(parsed.0.len(), 3);
        assert!(parsed.contains(ip("10.1.2.3")));
        assert!(parsed.contains(ip("192.168.1.5")));
        assert!(!parsed.contains(ip("192.168.1.6")));
        assert!(parsed.contains(ip("fd12::1")));
    }

    #[test]
    fn rejects_garbage() {
        let err = TrustedProxies::parse(&["10.0.0.0/8", "proxy.local"]).unwrap_err();

        assert_eq!(err.0, "proxy.local");
        assert!(TrustedProxies::parse(&["10.0.0.0/33"]).is_err());
    }

    #[test]
    fn an_untrusted_peer_is_the_client_whatever_it_forwards() {
        let trusted = proxies(&["10.0.0.1"]);
        let client = trusted.client_ip(ip("203.0.113.9"), headers(&["1.2.3.4"]));

        assert_eq!(client, ip("203.0.113.9"));
        assert_eq!(
            TrustedProxies::default().client_ip(ip("10.0.0.1"), headers(&["1.2.3.4"])),
            ip("10.0.0.1")
        );
    }

    #[test]
    fn a_trusted_peer_forwards_the_rightmost_untrusted_address() {
        let trusted = proxies(&["10.0.0.0/8"]);
        let spoofed_then_real = ["6.6.6.6, 198.51.100.7", "10.0.0.2"];
        let client = trusted.client_ip(ip("10.0.0.1"), headers(&spoofed_then_real));

        assert_eq!(client, ip("198.51.100.7"));
    }

    #[test]
    fn a_non_ascii_byte_spoils_only_its_own_entry() {
        let trusted = proxies(&["10.0.0.1"]);
        let raw: &[u8] = b"\x80junk, 198.51.100.7";

        assert_eq!(
            trusted.client_ip(ip("10.0.0.1"), std::iter::once(raw)),
            ip("198.51.100.7")
        );
    }

    #[test]
    fn ipv6_keys_are_truncated_to_the_prefix_and_ipv4_kept() {
        assert_eq!(
            limit_key(ip("2001:db8:1:2:aaaa::1"), 64),
            ip("2001:db8:1:2::")
        );
        assert_eq!(
            limit_key(ip("2001:db8:1:2:bbbb::9"), 64),
            limit_key(ip("2001:db8:1:2:aaaa::1"), 64)
        );
        assert_eq!(limit_key(ip("2001:db8::1"), 128), ip("2001:db8::1"));
        assert_eq!(limit_key(ip("2001:db8:ffff::1"), 32), ip("2001:db8::"));
        assert_eq!(limit_key(ip("198.51.100.7"), 64), ip("198.51.100.7"));
        assert_eq!(limit_key(ip("::ffff:198.51.100.7"), 64), ip("198.51.100.7"));
    }

    #[test]
    fn a_trusted_peer_without_the_header_is_the_client() {
        let trusted = proxies(&["10.0.0.1"]);

        assert_eq!(
            trusted.client_ip(ip("10.0.0.1"), std::iter::empty()),
            ip("10.0.0.1")
        );
    }

    #[test]
    fn ports_mapped_addresses_and_garbage_hops_are_handled() {
        let trusted = proxies(&["10.0.0.1"]);

        assert_eq!(
            trusted.client_ip(ip("::ffff:10.0.0.1"), headers(&["198.51.100.7:4711"])),
            ip("198.51.100.7")
        );
        assert_eq!(
            trusted.client_ip(ip("10.0.0.1"), headers(&["[2001:db8::1]:443"])),
            ip("2001:db8::1")
        );
        assert_eq!(
            trusted.client_ip(ip("10.0.0.1"), headers(&["198.51.100.7, junk"])),
            ip("10.0.0.1")
        );
    }
}
