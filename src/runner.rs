use std::collections::BTreeMap;
use std::process::Stdio;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use chrono::{Duration, Utc};
use tokio::process::Command;
use tokio::sync::oneshot;

use crate::ca::LocalCa;
use crate::config::OperatingMode;
use crate::policy::ScopeRule;
use crate::proxy::{ProxyState, bind_loopback, build_router, serve_proxy_with_connect};
use crate::store::{Store, TokenRecord};
use crate::token::generate_token;
use crate::vault::SecretVault;

#[derive(Debug, Clone)]
pub struct ServiceGrant {
    pub service: String,
    pub rules: Vec<ScopeRule>,
}

pub fn parse_grant_flag(raw: &str) -> Result<ServiceGrant> {
    let (service, rest) = raw
        .split_once(':')
        .with_context(|| format!("invalid --grant '{raw}': expected <service>:<METHOD>:/path"))?;
    let service = service.trim();
    if service.is_empty() {
        bail!("invalid --grant '{raw}': empty service name");
    }
    let rule = ScopeRule::parse(rest)?;
    Ok(ServiceGrant {
        service: service.to_string(),
        rules: vec![rule],
    })
}

pub struct RunConfig {
    pub grants: Vec<ServiceGrant>,
    pub ttl: Duration,
    pub max_requests: Option<i64>,
    pub port: u16,
    pub mode: OperatingMode,
    pub ca: Option<Arc<LocalCa>>,
    pub label: Option<String>,
    pub command: Vec<String>,
}

pub async fn execute_run(
    store: Arc<Store>,
    vault: Arc<dyn SecretVault>,
    config: RunConfig,
) -> Result<i32> {
    if config.command.is_empty() {
        bail!("no command specified after --");
    }
    if config.grants.is_empty() {
        bail!("no service grants specified; provide <service> with --allow/--allow-all or --grant");
    }

    // Group grants by service so multiple --grant flags for the same service merge into one token.
    let mut grouped: BTreeMap<String, Vec<ScopeRule>> = BTreeMap::new();
    for grant in config.grants {
        grouped
            .entry(grant.service)
            .or_default()
            .extend(grant.rules);
    }

    // Verify all services exist and have secrets in the vault before minting.
    let mut service_records = Vec::with_capacity(grouped.len());
    for (svc_name, rules) in grouped {
        let svc = store
            .get_service(&svc_name)?
            .with_context(|| format!("service '{svc_name}' is not registered"))?;
        if !vault.has_secret(&svc.name) {
            bail!(
                "no secret found in OS keychain for service '{}'; run `eph service add {}` first",
                svc.name,
                svc.name
            );
        }
        service_records.push((svc, rules));
    }

    // Bind in-process loopback proxy.
    let (listener, local_addr) = bind_loopback(config.port).await?;
    let mut proxy_state = ProxyState::new(Arc::clone(&store), Arc::clone(&vault))?;
    if let Some(ref ca) = config.ca {
        proxy_state = proxy_state.with_ca(Arc::clone(ca));
    }
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let server_handle = if config.mode == OperatingMode::HttpsProxy {
        tokio::spawn(async move {
            let _ = serve_proxy_with_connect(listener, proxy_state, async {
                let _ = shutdown_rx.await;
            })
            .await;
        })
    } else {
        let router = build_router(proxy_state);
        tokio::spawn(async move {
            let _ = axum::serve(listener, router)
                .with_graceful_shutdown(async {
                    let _ = shutdown_rx.await;
                })
                .await;
        })
    };

    // Mint ephemeral tokens for each service.
    let now = Utc::now();
    let expires_at = now + config.ttl;
    let mut minted_ids = Vec::with_capacity(service_records.len());
    let mut env_vars: Vec<(String, String)> = Vec::new();

    for (idx, (svc, rules)) in service_records.iter().enumerate() {
        let generated = generate_token();
        let allowed_methods = rules.iter().map(|r| r.method.clone()).collect();
        let allowed_paths = rules.iter().map(|r| r.path_pattern.clone()).collect();

        let record = TokenRecord {
            id: generated.id.clone(),
            token_hash: generated.token_hash,
            service: svc.name.clone(),
            allowed_methods,
            allowed_paths,
            max_requests: config.max_requests,
            request_count: 0,
            expires_at,
            revoked_at: None,
            label: config
                .label
                .clone()
                .or_else(|| Some(format!("eph-run:{}", config.command[0]))),
            created_at: now,
        };
        store.insert_token(&record)?;
        minted_ids.push(generated.id);

        let base_url = match config.mode {
            OperatingMode::Loopback => format!("http://{local_addr}/p/{}", svc.name),
            OperatingMode::HttpsProxy => svc.upstream_url.clone(),
        };
        if let Some(ref var) = svc.env_token_var {
            env_vars.push((var.clone(), generated.raw_token.clone()));
        }
        if let Some(ref var) = svc.env_url_var
            && config.mode == OperatingMode::Loopback
        {
            env_vars.push((var.clone(), base_url.clone()));
        }
        let upper = svc.name.to_ascii_uppercase().replace('-', "_");
        env_vars.push((format!("EPH_TOKEN_{upper}"), generated.raw_token.clone()));
        env_vars.push((format!("EPH_BASE_URL_{upper}"), base_url.clone()));

        if idx == 0 {
            env_vars.push(("EPH_TOKEN".to_string(), generated.raw_token));
            env_vars.push(("EPH_BASE_URL".to_string(), base_url));
        }
    }

    if config.mode == OperatingMode::HttpsProxy {
        let proxy_url = format!("http://{local_addr}");
        env_vars.push(("HTTPS_PROXY".to_string(), proxy_url.clone()));
        env_vars.push(("HTTP_PROXY".to_string(), proxy_url.clone()));
        env_vars.push(("https_proxy".to_string(), proxy_url.clone()));
        env_vars.push(("http_proxy".to_string(), proxy_url));
        env_vars.push(("NO_PROXY".to_string(), "localhost,127.0.0.1".to_string()));
        if let Some(ref ca) = config.ca {
            let ca_str = ca.cert_path().to_string_lossy().to_string();
            env_vars.push(("SSL_CERT_FILE".to_string(), ca_str.clone()));
            env_vars.push(("NODE_EXTRA_CA_CERTS".to_string(), ca_str.clone()));
            env_vars.push(("REQUESTS_CA_BUNDLE".to_string(), ca_str.clone()));
            env_vars.push(("CURL_CA_BUNDLE".to_string(), ca_str));
        }
    }

    let mut cmd = Command::new(&config.command[0]);
    cmd.args(&config.command[1..])
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .envs(env_vars);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            for id in &minted_ids {
                let _ = store.revoke_token(id);
            }
            let _ = shutdown_tx.send(());
            let _ = server_handle.await;
            return Err(e).with_context(|| format!("failed to spawn '{}'", config.command[0]));
        }
    };

    let exit_code = wait_with_signal_forwarding(&mut child).await?;

    // Immediately revoke all ephemeral tokens and stop the proxy.
    for id in &minted_ids {
        let _ = store.revoke_token(id);
    }
    let _ = shutdown_tx.send(());
    let _ = server_handle.await;

    Ok(exit_code)
}

async fn wait_with_signal_forwarding(child: &mut tokio::process::Child) -> Result<i32> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut sigint = signal(SignalKind::interrupt())?;
        let mut sigterm = signal(SignalKind::terminate())?;

        loop {
            tokio::select! {
                status = child.wait() => {
                    let status = status?;
                    return Ok(status.code().unwrap_or(1));
                }
                _ = sigint.recv() => {
                    if let Some(pid) = child.id() {
                        forward_unix_signal(pid, "-INT");
                    }
                }
                _ = sigterm.recv() => {
                    if let Some(pid) = child.id() {
                        forward_unix_signal(pid, "-TERM");
                    }
                }
            }
        }
    }

    #[cfg(not(unix))]
    {
        tokio::select! {
            status = child.wait() => {
                let status = status?;
                Ok(status.code().unwrap_or(1))
            }
            _ = tokio::signal::ctrl_c() => {
                let _ = child.kill().await;
                let status = child.wait().await?;
                Ok(status.code().unwrap_or(130))
            }
        }
    }
}

#[cfg(unix)]
fn forward_unix_signal(pid: u32, sig_flag: &str) {
    let _ = std::process::Command::new("kill")
        .arg(sig_flag)
        .arg(pid.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
