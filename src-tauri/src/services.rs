//! View of the services of one identity and the web links of their host names.

use serde::Serialize;
use url::Url;

use crate::ipc::model::{Address, Service, TunnelStatus};

/// One service as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceView {
    pub name: String,
    pub protocols: Vec<String>,
    pub addresses: Vec<AddressView>,
    pub ports: Vec<String>,
    pub accessible: Option<bool>,
}

/// One intercept address and its web link, if it has one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddressView {
    pub text: String,
    pub link: Option<String>,
}

impl From<&Service> for ServiceView {
    fn from(service: &Service) -> Self {
        ServiceView {
            name: service.name.clone(),
            protocols: service
                .protocols
                .iter()
                .map(|p| p.to_ascii_lowercase())
                .collect(),
            addresses: service
                .addresses
                .iter()
                .filter_map(|a| {
                    let text = address_text(a)?;
                    let link = a
                        .host_name
                        .as_deref()
                        .and_then(|h| address_link(service, h))
                        .map(String::from);
                    Some(AddressView { text, link })
                })
                .collect(),
            ports: service
                .ports
                .iter()
                .map(|r| {
                    if r.low == r.high {
                        r.low.to_string()
                    } else {
                        format!("{}-{}", r.low, r.high)
                    }
                })
                .collect(),
            accessible: service.is_accessible,
        }
    }
}

fn address_text(address: &Address) -> Option<String> {
    address.host_name.clone().or_else(|| address.ip.clone())
}

/// Return the web address of one host name of a TCP service: `https://host`
/// when the service intercepts port 443, else `http://host` for port 80.
/// Wildcards give no link.
pub fn address_link(service: &Service, host: &str) -> Option<Url> {
    if host.contains('*')
        || !service
            .protocols
            .iter()
            .any(|p| p.eq_ignore_ascii_case("tcp"))
    {
        return None;
    }
    let has = |port: u16| {
        service
            .ports
            .iter()
            .any(|r| r.low <= port && port <= r.high)
    };
    let scheme = if has(443) {
        "https"
    } else if has(80) {
        "http"
    } else {
        return None;
    };
    let url = Url::parse(&format!("{scheme}://{host}/")).ok()?;
    (url.host_str() == Some(&host.to_ascii_lowercase())).then_some(url)
}

/// Find the web link of one host name of one service of one identity in a
/// fresh status. The window sends only the names; the URL is always built
/// here, and only for a host name the service lists.
pub fn link_in_status(
    status: &TunnelStatus,
    identifier: &str,
    service: &str,
    host: &str,
) -> Result<Url, String> {
    status
        .identities
        .iter()
        .find(|i| i.identifier == identifier && i.active)
        .ok_or("unknown identity")?
        .services
        .iter()
        .find(|s| s.name == service)
        .ok_or("unknown service")
        .and_then(|s| {
            s.addresses
                .iter()
                .filter_map(|a| a.host_name.as_deref())
                .find(|h| *h == host)
                .ok_or("unknown address")
                .and_then(|h| address_link(s, h).ok_or("address has no web link"))
        })
        .map_err(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::model::PortRange;

    fn service(hosts: &[&str], ports: &[(u16, u16)], protocols: &[&str]) -> Service {
        Service {
            name: "web".into(),
            protocols: protocols.iter().map(|p| (*p).into()).collect(),
            addresses: hosts
                .iter()
                .map(|h| Address {
                    host_name: Some((*h).into()),
                    ip: None,
                })
                .collect(),
            ports: ports
                .iter()
                .map(|&(low, high)| PortRange { low, high })
                .collect(),
            is_accessible: Some(true),
            ..Default::default()
        }
    }

    #[test]
    fn https_link_for_port_443() {
        let s = service(&["*.example", "git.example"], &[(443, 443)], &["TCP"]);
        assert_eq!(
            address_link(&s, "git.example").unwrap().as_str(),
            "https://git.example/"
        );
    }

    #[test]
    fn http_link_for_port_80_inside_a_range() {
        let s = service(&["git.example"], &[(1, 100)], &["tcp"]);
        assert_eq!(
            address_link(&s, "git.example").unwrap().as_str(),
            "http://git.example/"
        );
    }

    #[test]
    fn no_link_for_wildcards_udp_other_ports_or_odd_hosts() {
        assert!(address_link(
            &service(&["*.example"], &[(443, 443)], &["tcp"]),
            "*.example"
        )
        .is_none());
        assert!(address_link(
            &service(&["git.example"], &[(443, 443)], &["udp"]),
            "git.example"
        )
        .is_none());
        assert!(address_link(
            &service(&["git.example"], &[(22, 22)], &["tcp"]),
            "git.example"
        )
        .is_none());
        assert!(address_link(
            &service(&["evil.example/@x"], &[(443, 443)], &["tcp"]),
            "evil.example/@x"
        )
        .is_none());
    }

    #[test]
    fn view_lists_ports_addresses_and_protocols() {
        let mut s = service(
            &["git.example", "auth.example"],
            &[(443, 443), (8000, 8100)],
            &["TCP"],
        );
        s.addresses.push(Address {
            host_name: None,
            ip: Some("10.0.0.0/8".into()),
        });
        let view = ServiceView::from(&s);
        assert_eq!(view.ports, vec!["443", "8000-8100"]);
        assert_eq!(view.protocols, vec!["tcp"]);
        let links: Vec<(&str, Option<&str>)> = view
            .addresses
            .iter()
            .map(|a| (a.text.as_str(), a.link.as_deref()))
            .collect();
        assert_eq!(
            links,
            vec![
                ("git.example", Some("https://git.example/")),
                ("auth.example", Some("https://auth.example/")),
                ("10.0.0.0/8", None),
            ]
        );
    }

    #[test]
    fn link_in_status_only_for_listed_services_of_active_identities() {
        let mut identity = crate::ipc::model::Identity {
            identifier: "/ids/a.json".into(),
            active: true,
            services: vec![service(
                &["git.example", "auth.example"],
                &[(443, 443)],
                &["tcp"],
            )],
            ..Default::default()
        };
        let status = TunnelStatus {
            service_version: Default::default(),
            identities: vec![identity.clone()],
        };
        let link = |id: &str, svc: &str, host: &str| link_in_status(&status, id, svc, host);
        assert_eq!(
            link("/ids/a.json", "web", "auth.example").unwrap().as_str(),
            "https://auth.example/"
        );
        assert!(link("/ids/a.json", "web", "evil.example").is_err());
        assert!(link("/ids/a.json", "other", "git.example").is_err());
        assert!(link("/ids/b.json", "web", "git.example").is_err());
        identity.active = false;
        let inactive = TunnelStatus {
            service_version: Default::default(),
            identities: vec![identity],
        };
        assert!(link_in_status(&inactive, "/ids/a.json", "web", "git.example").is_err());
    }
}
