use std::sync::Arc;

use belka_api::{Api, INSTANCE_SOURCES};
use belka_protocol::{Instance, Instances, Network};
use sha2::{Digest, Sha256};

use crate::{
    store::{self, Settings, Store},
    ygg,
};

pub const YGG_DEFAULT: &str = "https://[200:da75:eb68:e589:12a9:ce76:3092:a3c8]:8443";

pub fn default_endpoint(network: Network) -> &'static str {
    match network {
        Network::Clear => belka_protocol::CLEARNET,
        Network::Ygg => YGG_DEFAULT,
    }
}

pub fn network_name(network: Network) -> &'static str {
    match network {
        Network::Clear => "Clearnet",
        Network::Ygg => "Yggdrasil",
    }
}

#[derive(Clone)]
pub struct Prepared {
    pub api: Api,
    pub node: Option<Arc<ygg::Node>>,
    pub ca: Arc<Vec<u8>>,
}

pub fn certificate_fingerprint(ca: &[u8]) -> Option<String> {
    (!ca.is_empty()).then(|| format!("{:x}", Sha256::digest(ca)))
}

pub async fn prepare(
    settings: &Settings,
    node: Option<Arc<ygg::Node>>,
    progress: impl Fn(&'static str, usize),
) -> Result<Prepared, &'static str> {
    let ca = if settings.ca.as_os_str().is_empty() {
        Vec::new()
    } else {
        let ca = tokio::fs::read(&settings.ca)
            .await
            .map_err(|_| "Could not read the selected certificate")?;
        if ca.is_empty() {
            return Err("The certificate file must contain at least one valid PEM trust anchor");
        }
        if settings.ca_sha256.is_some() && settings.ca_sha256 != certificate_fingerprint(&ca) {
            return Err("The selected certificate changed. Choose it again to trust it.");
        }
        ca
    };
    let (api, node) = match settings.network {
        Network::Ygg => {
            ygg::connect(&settings.endpoint, &settings.proxy, &ca, node, progress).await?
        }
        Network::Clear => {
            progress("Checking the instance…", 0);
            let api =
                Api::new(&settings.endpoint, Network::Clear, "", &ca).map_err(ygg::setup_error)?;
            ygg::probe(&api).await?;
            (api, None)
        }
    };
    Ok(Prepared {
        api: api.anonymous(),
        node,
        ca: Arc::new(ca),
    })
}

pub type Discovery = Vec<(&'static str, Instances)>;

pub fn merge(entries: &mut Vec<(Network, Instance)>, list: &Instances) {
    for (network, items) in [(Network::Clear, &list.clearnet), (Network::Ygg, &list.ygg)] {
        for item in items.iter().take(200) {
            let Ok(url) = Api::parse_origin(&item.url, network) else {
                continue;
            };
            if entries
                .iter()
                .any(|(net, entry)| *net == network && entry.url == url.as_str())
            {
                continue;
            }
            let name: String = item
                .name
                .chars()
                .filter(|ch| !ch.is_control())
                .take(100)
                .collect();
            entries.push((
                network,
                Instance {
                    name: if name.trim().is_empty() {
                        url.to_string()
                    } else {
                        name
                    },
                    url: url.to_string(),
                },
            ));
        }
    }
}

pub fn instances(
    store: Option<&Store>,
    network: Network,
    origin: &str,
    fresh: &[(&str, Instances)],
) -> Vec<(Network, Instance)> {
    let mut entries = Vec::new();
    if let Some(local) = store::directory()
        .and_then(|path| std::fs::read(path.join("instances.json")).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    {
        merge(&mut entries, &local);
    }
    if let Some(store) = store {
        merge(&mut entries, &store.instance_list("custom"));
    }
    for source in INSTANCE_SOURCES {
        let cache = if source == "current" {
            format!("current:{network:?}:{origin}")
        } else {
            source.to_owned()
        };
        if let Some((_, list)) = fresh.iter().find(|(key, _)| *key == source) {
            merge(&mut entries, list);
            if let Some(store) = store {
                store.save_instance_list(&cache, list);
            }
        } else if let Some(store) = store {
            merge(&mut entries, &store.instance_list(&cache));
        }
    }
    if let Ok(bundled) = serde_json::from_str(include_str!("../../../assets/instances.json")) {
        merge(&mut entries, &bundled);
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_priority_and_deduplication_use_canonical_origins_and_networks() {
        let local: Instances = serde_json::from_str(
            r#"{
            "clearnet": [{"name": "Local name", "url": "https://EXAMPLE.com:443"}]
        }"#,
        )
        .unwrap();
        let remote: Instances = serde_json::from_str(
            r#"{
            "clearnet": [
                {"name": "Remote name", "url": "https://example.com/"},
                {"name": "Invalid", "url": "https://example.com/not-an-origin"}
            ],
            "ygg": [{"name": "Mesh name", "url": "https://example.com"}]
        }"#,
        )
        .unwrap();
        let mut list = Vec::new();
        merge(&mut list, &local);
        merge(&mut list, &remote);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].1.name, "Local name");
        assert_eq!(list[1].0, Network::Ygg);
    }
}
