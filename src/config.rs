use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, net::SocketAddr};

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub admin: SocketAddr,
    pub listen: Vec<SocketAddr>,
    pub advertised: String,
    pub web: bool,
    pub max_sessions: usize,
    pub idle_seconds: u64,
    pub profiles: String,
    pub interfaces: HashMap<String, u32>,
    #[serde(skip_serializing)]
    pub webhook: Option<String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            admin: "127.0.0.1:9080".parse().unwrap(),
            listen: vec!["127.0.0.1:1080".parse().unwrap()],
            advertised: String::new(),
            web: true,
            max_sessions: 4096,
            idle_seconds: 300,
            profiles: "socket".into(),
            interfaces: HashMap::new(),
            webhook: None,
        }
    }
}
impl Config {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.admin.ip().is_loopback() && self.admin.port() > 0,
            "管理 API 只允许监听回环地址"
        );
        ensure!(
            !self.listen.is_empty() && self.listen.iter().all(|a| a.port() != 0),
            "需要指定 SOCKS5 端口"
        );
        ensure!(
            (1..=1_000_000).contains(&self.max_sessions)
                && (1..=86400).contains(&self.idle_seconds),
            "无效的并发或超时配置"
        );
        ensure!(
            matches!(self.profiles.as_str(), "socket" | "ebpf" | "off"),
            "profiles 必须是 socket、ebpf 或 off"
        );
        if self.profiles == "ebpf" {
            ensure!(cfg!(feature = "ebpf"), "请使用 --features ebpf 编译");
            ensure!(
                !self.interfaces.is_empty()
                    && self.interfaces.values().all(|v| matches!(v, 0 | 14)),
                "需配置出口接口和 L3 偏移 (0 或 14)"
            );
        }
        if let Some(url) = &self.webhook {
            let u = reqwest::Url::parse(url)?;
            ensure!(
                u.username().is_empty()
                    && u.password().is_none()
                    && (u.scheme() == "https"
                        || (u.scheme() == "http" && u.host_str() == Some("127.0.0.1"))),
                "Webhook 需使用 HTTPS 或本机测试地址"
            );
        }
        Ok(())
    }
}
pub fn addresses() -> Vec<(String, std::net::IpAddr)> {
    let mut all = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|a| {
            a.is_oper_up() && !a.is_loopback() && !a.ip().is_unspecified() && !a.ip().is_multicast()
        })
        .map(|a| (a.name.clone(), a.ip()))
        .collect::<Vec<_>>();
    all.sort();
    all
}
pub struct Profiles {
    #[cfg(feature = "ebpf")]
    hooks: HashMap<String, crate::ebpf::SynRewriter>,
}
impl Profiles {
    pub fn start(cfg: &Config) -> Result<Self> {
        if cfg.profiles == "ebpf" {
            cfg.validate()?;
        }
        #[cfg(feature = "ebpf")]
        let mut hooks = HashMap::new();
        #[cfg(feature = "ebpf")]
        if cfg.profiles == "ebpf" {
            for (name, &offset) in &cfg.interfaces {
                hooks.insert(
                    name.clone(),
                    crate::ebpf::SynRewriter::attach(name, offset)?,
                );
            }
        }
        Ok(Self {
            #[cfg(feature = "ebpf")]
            hooks,
        })
    }
    pub fn stats(&self) -> serde_json::Value {
        #[cfg(feature = "ebpf")]
        return self
            .hooks
            .iter()
            .map(|(name, h)| (name.clone(), h.stats_total()))
            .collect();
        #[cfg(not(feature = "ebpf"))]
        serde_json::json!({})
    }
}
