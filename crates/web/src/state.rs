use crate::{api::Api, auth::Sessions, config::Config, theme::Theme};
use std::{ops::Deref, sync::Arc};

#[derive(Clone)]
pub struct App(Arc<Inner>);

pub struct Inner {
    pub api: Api,
    pub sessions: Sessions,
    pub theme: Theme,
    /// Changes with every deployment, so browsers fetch new assets.
    pub version: String,
    pub config: Config,
}

impl Deref for App {
    type Target = Inner;

    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl App {
    pub fn new(config: Config) -> anyhow::Result<App> {
        Ok(App(Arc::new(Inner {
            api: Api::new(&config.api_url),
            sessions: Sessions::new(&config)?,
            theme: Theme::watch(config.theme_file.clone())?,
            version: asset_version(&config.assets_dir),
            config,
        })))
    }
}

/// A fingerprint of the files that change when the site is built again.
fn asset_version(dir: &std::path::Path) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    for file in [
        "site.css",
        "sky.bin",
        "client/client.js",
        "client/client_bg.wasm",
    ] {
        hasher.update(std::fs::read(dir.join(file)).unwrap_or_default());
    }
    hasher
        .finalize()
        .iter()
        .take(5)
        .map(|b| format!("{b:02x}"))
        .collect()
}
