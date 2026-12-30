use ipnet::IpNet;
use std::{net::IpAddr, sync::LazyLock};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scope {
    Public,
    Internal,
    Forbidden,
}

// IANA special-purpose registries reviewed 2026-12-30. Deny entire special
// blocks, including more-specific globally reachable assignments within them.
fn ranges(list: &str) -> Vec<IpNet> {
    list.split_ascii_whitespace()
        .map(|s| s.parse().unwrap())
        .collect()
}

static FORBIDDEN: LazyLock<Vec<IpNet>> = LazyLock::new(|| {
    ranges(
        "
    0.0.0.0/8 100.64.0.0/10 127.0.0.0/8 169.254.0.0/16
    192.0.0.0/24 192.0.2.0/24 192.31.196.0/24 192.52.193.0/24
    192.88.99.0/24 192.175.48.0/24 198.18.0.0/15 198.51.100.0/24
    203.0.113.0/24 224.0.0.0/4 240.0.0.0/4 168.63.129.16/32
    2001::/23 2001:db8::/32 2002::/16 2620:4f:8000::/48 3fff::/20
    fd00:ec2::254/128 fd00:ec2::23/128
",
    )
});
static INTERNAL: LazyLock<Vec<IpNet>> = LazyLock::new(|| {
    ranges(
        "
    10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 fc00::/7
",
    )
});

pub(crate) fn contains(nets: &[IpNet], ip: IpAddr) -> bool {
    nets.iter().any(|net| net.contains(&ip))
}

pub(crate) fn internal_subnet(net: &IpNet, organization: &[IpNet]) -> bool {
    INTERNAL
        .iter()
        .chain(organization)
        .any(|outer| outer.contains(net))
}

pub fn classify(ip: IpAddr) -> Scope {
    let ip = ip.to_canonical();
    if contains(&FORBIDDEN, ip) {
        return Scope::Forbidden;
    }
    if contains(&INTERNAL, ip) {
        return Scope::Internal;
    }
    if let IpAddr::V6(v6) = ip
        && v6.segments()[0] >> 13 != 1
    {
        return Scope::Forbidden; // Outside 2000::/3, including transition addresses.
    }
    Scope::Public
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn g05_boundaries() {
        for (nets, expected) in [
            (&*FORBIDDEN, Scope::Forbidden),
            (&*INTERNAL, Scope::Internal),
        ] {
            for net in nets {
                for ip in [net.network(), net.broadcast()] {
                    assert_eq!(classify(ip), expected, "{net}");
                    if let IpAddr::V4(v4) = ip {
                        assert_eq!(classify(v4.to_ipv6_mapped().into()), expected);
                    }
                }
            }
        }
        for ip in [
            "::",
            "::1",
            "ff02::1",
            "fe80::1",
            "64:ff9b::1",
            "4000::1",
            "::ffff:127.0.0.1",
        ] {
            assert_eq!(classify(ip.parse().unwrap()), Scope::Forbidden);
        }
        for ip in [
            "172.15.255.255",
            "172.32.0.0",
            "2001:db7:ffff::1",
            "2001:db9::",
        ] {
            assert_eq!(classify(ip.parse().unwrap()), Scope::Public);
        }
    }
}
