use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use futures_util::TryStreamExt;
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use serde_json::json;
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tower::ServiceExt;
use tracing::{error, info, warn};

use crate::ca::LocalCa;
use crate::policy::normalize_path;
use crate::presets::AuthType;
use crate::store::{AuditDecision, NewAuditEntry, ServiceRecord, Store, TokenCheckOutcome};
use crate::token::hash_token;
use crate::vault::{SecretVault, read_raw_secret};

#[derive(Clone)]
pub struct ProxyState {
    pub store: Arc<Store>,
    pub vault: Arc<dyn SecretVault>,
    pub client: reqwest::Client,
    pub ca: Option<Arc<LocalCa>>,
}

impl ProxyState {
    pub fn new(store: Arc<Store>, vault: Arc<dyn SecretVault>) -> Result<Self> {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(15))
            .build()
            .context("failed to build upstream HTTP client")?;
        Ok(Self {
            store,
            vault,
            client,
            ca: None,
        })
    }

    pub fn with_ca(mut self, ca: Arc<LocalCa>) -> Self {
        self.ca = Some(ca);
        self
    }
}

pub fn build_router(state: ProxyState) -> Router {
    Router::new()
        .route("/p/{service}", any(handle_proxy_root))
        .route("/p/{service}/{*rest}", any(handle_proxy_path))
        .with_state(state)
}

pub async fn bind_loopback(port: u16) -> Result<(TcpListener, SocketAddr)> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind loopback proxy to {addr}"))?;
    let local_addr = listener.local_addr()?;
    Ok((listener, local_addr))
}

/// Serve both `/p/{service}/*` loopback routes and `HTTP/HTTPS_PROXY` `CONNECT` tunnels.
pub async fn serve_proxy_with_connect<F>(
    listener: TcpListener,
    state: ProxyState,
    shutdown: F,
) -> Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    let router = build_router(state.clone());
    tokio::pin!(shutdown);

    loop {
        tokio::select! {
            _ = &mut shutdown => {
                break;
            }
            accepted = listener.accept() => {
                let (stream, _) = match accepted {
                    Ok(pair) => pair,
                    Err(e) => {
                        warn!(error = %e, "failed accepting loopback connection");
                        continue;
                    }
                };
                let state = state.clone();
                let router = router.clone();
                tokio::spawn(async move {
                    let io = TokioIo::new(stream);
                    let svc = service_fn(move |req: hyper::Request<Incoming>| {
                        let state = state.clone();
                        let router = router.clone();
                        async move {
                            if req.method() == Method::CONNECT {
                                Ok::<_, std::convert::Infallible>(handle_connect(state, req).await)
                            } else {
                                let axum_req = req.map(Body::new);
                                match router.oneshot(axum_req).await {
                                    Ok(resp) => Ok(resp),
                                    Err(err) => match err {},
                                }
                            }
                        }
                    });
                    if let Err(err) = hyper::server::conn::http1::Builder::new()
                        .preserve_header_case(true)
                        .serve_connection(io, svc)
                        .with_upgrades()
                        .await
                    {
                        warn!(error = %err, "proxy connection error");
                    }
                });
            }
        }
    }
    Ok(())
}

async fn handle_connect(state: ProxyState, req: hyper::Request<Incoming>) -> Response {
    let Some(authority) = req.uri().authority().map(|a| a.to_string()) else {
        return json_error(
            StatusCode::BAD_REQUEST,
            "INVALID_CONNECT",
            "CONNECT request missing host:port authority",
        );
    };

    let host = authority
        .split(':')
        .next()
        .unwrap_or(&authority)
        .to_string();

    let matched_service = state.store.find_service_by_host(&host).ok().flatten();

    if let (Some(svc), Some(ca)) = (matched_service, state.ca.clone()) {
        let server_cfg = match ca.server_config_for_host(&host) {
            Ok(c) => c,
            Err(e) => {
                error!(host = %host, error = %e, "failed generating leaf cert for CONNECT MITM");
                return json_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "CA_ERROR",
                    "failed generating TLS certificate",
                );
            }
        };

        tokio::spawn(async move {
            match hyper::upgrade::on(req).await {
                Ok(upgraded) => {
                    let acceptor = TlsAcceptor::from(server_cfg);
                    match acceptor.accept(TokioIo::new(upgraded)).await {
                        Ok(tls_stream) => {
                            let svc_name = svc.name.clone();
                            let inner_svc =
                                service_fn(move |inner_req: hyper::Request<Incoming>| {
                                    let state = state.clone();
                                    let svc_name = svc_name.clone();
                                    async move {
                                        let axum_req = inner_req.map(Body::new);
                                        let path_trimmed = axum_req
                                            .uri()
                                            .path()
                                            .trim_start_matches('/')
                                            .to_string();
                                        let rest = if path_trimmed.is_empty() {
                                            None
                                        } else {
                                            Some(path_trimmed)
                                        };
                                        Ok::<_, std::convert::Infallible>(
                                            proxy_inner(state, svc_name, rest, axum_req).await,
                                        )
                                    }
                                });
                            if let Err(e) = hyper::server::conn::http1::Builder::new()
                                .preserve_header_case(true)
                                .serve_connection(TokioIo::new(tls_stream), inner_svc)
                                .await
                            {
                                warn!(host = %host, error = %e, "MITM HTTP/1 connection ended");
                            }
                        }
                        Err(e) => {
                            warn!(host = %host, error = %e, "TLS handshake failed in CONNECT MITM");
                        }
                    }
                }
                Err(e) => {
                    warn!(host = %host, error = %e, "HTTP CONNECT upgrade failed");
                }
            }
        });

        Response::builder()
            .status(StatusCode::OK)
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::OK.into_response())
    } else {
        // Least-privilege: do not act as an open proxy to unregistered hosts, loopback, or LAN IPs.
        warn!(host = %host, "blocked CONNECT to unregistered host");
        json_error(
            StatusCode::FORBIDDEN,
            "DENY_UNREGISTERED_HOST",
            &format!("CONNECT tunnel to unregistered host '{host}' is not allowed"),
        )
    }
}

async fn handle_proxy_root(
    State(state): State<ProxyState>,
    Path(service): Path<String>,
    req: Request,
) -> Response {
    proxy_inner(state, service, None, req).await
}

async fn handle_proxy_path(
    State(state): State<ProxyState>,
    Path((service, rest)): Path<(String, String)>,
    req: Request,
) -> Response {
    proxy_inner(state, service, Some(rest), req).await
}

async fn proxy_inner(
    state: ProxyState,
    service_name: String,
    rest: Option<String>,
    req: Request,
) -> Response {
    let started = Instant::now();
    let method = req.method().clone();
    let uri = req.uri().clone();
    let headers = req.headers().clone();

    let raw_candidate = match rest.as_deref() {
        Some(r) if !r.is_empty() => format!("/{r}"),
        _ => "/".to_string(),
    };

    let normalized_path = match normalize_path(&raw_candidate) {
        Ok(p) => p,
        Err(e) => {
            let latency = started.elapsed().as_millis() as i64;
            let _ = state.store.record_audit(&NewAuditEntry {
                token_id: None,
                service: &service_name,
                method: method.as_str(),
                path: &raw_candidate,
                decision: AuditDecision::DenyScope,
                upstream_status: None,
                latency_ms: latency,
            });
            return json_error(StatusCode::FORBIDDEN, "DENY_SCOPE", &e.to_string());
        }
    };

    let service_meta = match state.store.get_service(&service_name) {
        Ok(svc) => svc,
        Err(e) => {
            error!(error = %e, "database error looking up service");
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                "internal store error",
            );
        }
    };

    let custom_header = service_meta
        .as_ref()
        .map(|s| s.auth_header.as_str())
        .filter(|h| !h.eq_ignore_ascii_case("authorization"));

    let Some(raw_token) = extract_ephemeral_token(&headers, custom_header) else {
        let latency = started.elapsed().as_millis() as i64;
        let _ = state.store.record_audit(&NewAuditEntry {
            token_id: None,
            service: &service_name,
            method: method.as_str(),
            path: &normalized_path,
            decision: AuditDecision::DenyInvalid,
            upstream_status: None,
            latency_ms: latency,
        });
        return json_error(
            StatusCode::UNAUTHORIZED,
            "DENY_INVALID",
            "missing ephemeral token (expected Authorization: Bearer eph_..., X-Eph-Token, or service auth header)",
        );
    };

    let token_hash = hash_token(&raw_token);
    let outcome = match state.store.validate_and_consume_token(
        &token_hash,
        &service_name,
        method.as_str(),
        &normalized_path,
    ) {
        Ok(o) => o,
        Err(e) => {
            error!(error = %e, "failed validating ephemeral token");
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                "internal validation error",
            );
        }
    };

    let (token_id, svc) = match outcome {
        TokenCheckOutcome::Allowed { token_id, service } => (token_id, service),
        TokenCheckOutcome::Denied {
            token_id,
            decision,
            reason,
        } => {
            let latency = started.elapsed().as_millis() as i64;
            let _ = state.store.record_audit(&NewAuditEntry {
                token_id: token_id.as_deref(),
                service: &service_name,
                method: method.as_str(),
                path: &normalized_path,
                decision,
                upstream_status: None,
                latency_ms: latency,
            });
            let status = match decision {
                AuditDecision::DenyInvalid | AuditDecision::DenyExpired => StatusCode::UNAUTHORIZED,
                AuditDecision::DenyRevoked
                | AuditDecision::DenyQuota
                | AuditDecision::DenyScope
                | AuditDecision::Allow => StatusCode::FORBIDDEN,
            };
            warn!(
                service = %service_name,
                method = %method,
                path = %normalized_path,
                decision = %decision.as_str(),
                "blocked request"
            );
            return json_error(status, decision.as_str(), &reason);
        }
    };

    let secret = match read_raw_secret(state.vault.as_ref(), &svc.name) {
        Ok(s) => s,
        Err(e) => {
            error!(service = %svc.name, error = %e, "failed reading secret from vault");
            let latency = started.elapsed().as_millis() as i64;
            let _ = state.store.record_audit(&NewAuditEntry {
                token_id: Some(&token_id),
                service: &svc.name,
                method: method.as_str(),
                path: &normalized_path,
                decision: AuditDecision::Allow,
                upstream_status: Some(StatusCode::BAD_GATEWAY.as_u16()),
                latency_ms: latency,
            });
            return json_error(
                StatusCode::BAD_GATEWAY,
                "VAULT_ERROR",
                "upstream secret is not available in OS keychain",
            );
        }
    };

    let target_url = build_upstream_url(&svc, &normalized_path, uri.query());
    let mut out_headers = filter_request_headers(&headers, &svc.auth_header);
    if let Err(e) = inject_upstream_auth(&mut out_headers, &svc, &secret) {
        error!(service = %svc.name, error = %e, "failed injecting upstream auth header");
        return json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "AUTH_INJECT_ERROR",
            "failed to construct upstream authorization header",
        );
    }

    let reqwest_method = match reqwest::Method::from_bytes(method.as_str().as_bytes()) {
        Ok(m) => m,
        Err(_) => {
            return json_error(
                StatusCode::BAD_REQUEST,
                "INVALID_METHOD",
                "unsupported HTTP method",
            );
        }
    };

    let body_stream = req
        .into_body()
        .into_data_stream()
        .map_err(std::io::Error::other);
    let upstream_body = reqwest::Body::wrap_stream(body_stream);

    let upstream_resp = match state
        .client
        .request(reqwest_method, &target_url)
        .headers(out_headers)
        .body(upstream_body)
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            let latency = started.elapsed().as_millis() as i64;
            let _ = state.store.record_audit(&NewAuditEntry {
                token_id: Some(&token_id),
                service: &svc.name,
                method: method.as_str(),
                path: &normalized_path,
                decision: AuditDecision::Allow,
                upstream_status: Some(StatusCode::BAD_GATEWAY.as_u16()),
                latency_ms: latency,
            });
            warn!(service = %svc.name, error = %e, "upstream request failed");
            return json_error(
                StatusCode::BAD_GATEWAY,
                "UPSTREAM_ERROR",
                &format!("upstream request failed: {e}"),
            );
        }
    };

    let status =
        StatusCode::from_u16(upstream_resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let resp_headers = filter_response_headers(upstream_resp.headers());

    let latency = started.elapsed().as_millis() as i64;
    let _ = state.store.record_audit(&NewAuditEntry {
        token_id: Some(&token_id),
        service: &svc.name,
        method: method.as_str(),
        path: &normalized_path,
        decision: AuditDecision::Allow,
        upstream_status: Some(status.as_u16()),
        latency_ms: latency,
    });
    info!(
        service = %svc.name,
        method = %method,
        path = %normalized_path,
        status = status.as_u16(),
        latency_ms = latency,
        "proxied request"
    );

    let stream = upstream_resp.bytes_stream().map_err(std::io::Error::other);
    let mut builder = Response::builder().status(status);
    for (k, v) in resp_headers.iter() {
        builder = builder.header(k, v);
    }
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn extract_ephemeral_token(headers: &HeaderMap, custom_header: Option<&str>) -> Option<String> {
    if let Some(val) = headers.get("x-eph-token").and_then(|v| v.to_str().ok()) {
        let trimmed = val.trim();
        if trimmed.starts_with("eph_") {
            return Some(trimmed.to_string());
        }
    }

    if let Some(val) = headers
        .get(http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        let trimmed = val.trim();
        if let Some((scheme, token)) = trimmed.split_once(' ')
            && scheme.eq_ignore_ascii_case("bearer")
        {
            let tok = token.trim();
            if tok.starts_with("eph_") {
                return Some(tok.to_string());
            }
        }
    }

    if let Some(hdr_name) = custom_header
        && let Some(val) = headers.get(hdr_name).and_then(|v| v.to_str().ok())
    {
        let trimmed = val.trim();
        if trimmed.starts_with("eph_") {
            return Some(trimmed.to_string());
        }
    }

    None
}

fn build_upstream_url(svc: &ServiceRecord, normalized_path: &str, query: Option<&str>) -> String {
    let base = svc.upstream_url.trim_end_matches('/');
    let path_part = if normalized_path == "/" {
        ""
    } else {
        normalized_path
    };
    match query {
        Some(q) if !q.is_empty() => format!("{base}{path_part}?{q}"),
        _ => format!("{base}{path_part}"),
    }
}

fn is_hop_by_hop(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "connection"
            | "keep-alive"
            | "proxy-authenticate"
            | "proxy-authorization"
            | "te"
            | "trailers"
            | "transfer-encoding"
            | "upgrade"
    )
}

fn connection_nominated_headers(headers: &HeaderMap) -> Vec<String> {
    headers
        .get_all(http::header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(','))
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
        .collect()
}

fn connection_nominated_reqwest_headers(headers: &reqwest::header::HeaderMap) -> Vec<String> {
    headers
        .get_all(reqwest::header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(','))
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
        .collect()
}

fn filter_request_headers(
    headers: &HeaderMap,
    service_auth_header: &str,
) -> reqwest::header::HeaderMap {
    let nominated = connection_nominated_headers(headers);
    let mut out = reqwest::header::HeaderMap::new();
    for (name, value) in headers.iter() {
        let lower = name.as_str().to_ascii_lowercase();
        if is_hop_by_hop(&lower)
            || nominated.iter().any(|n| n == &lower)
            || lower == "host"
            || lower == "authorization"
            || lower == "x-eph-token"
            || lower == service_auth_header.to_ascii_lowercase()
            || lower == "content-length"
        {
            continue;
        }
        if let (Ok(rn), Ok(rv)) = (
            reqwest::header::HeaderName::from_bytes(name.as_str().as_bytes()),
            reqwest::header::HeaderValue::from_bytes(value.as_bytes()),
        ) {
            out.append(rn, rv);
        }
    }
    out
}

fn filter_response_headers(headers: &reqwest::header::HeaderMap) -> HeaderMap {
    let nominated = connection_nominated_reqwest_headers(headers);
    let mut out = HeaderMap::new();
    for (name, value) in headers.iter() {
        let lower = name.as_str().to_ascii_lowercase();
        if is_hop_by_hop(&lower)
            || nominated.iter().any(|n| n == &lower)
            || lower == "content-length"
        {
            continue;
        }
        if let (Ok(an), Ok(av)) = (
            HeaderName::from_bytes(name.as_str().as_bytes()),
            HeaderValue::from_bytes(value.as_bytes()),
        ) {
            out.append(an, av);
        }
    }
    out
}

fn inject_upstream_auth(
    headers: &mut reqwest::header::HeaderMap,
    svc: &ServiceRecord,
    secret: &str,
) -> Result<()> {
    match svc.auth_type {
        AuthType::Bearer => {
            let val = reqwest::header::HeaderValue::from_str(&format!("Bearer {secret}"))?;
            headers.insert(reqwest::header::AUTHORIZATION, val);
        }
        AuthType::Header => {
            let name = reqwest::header::HeaderName::from_bytes(svc.auth_header.as_bytes())?;
            let val = reqwest::header::HeaderValue::from_str(secret)?;
            headers.insert(name, val);
        }
        AuthType::Basic => {
            let encoded = STANDARD.encode(secret.as_bytes());
            let val = reqwest::header::HeaderValue::from_str(&format!("Basic {encoded}"))?;
            headers.insert(reqwest::header::AUTHORIZATION, val);
        }
    }
    Ok(())
}

fn json_error(status: StatusCode, code: &str, message: &str) -> Response {
    let body = serde_json::to_string(&json!({
        "error": code,
        "message": message,
    }))
    .unwrap_or_else(|_| "{\"error\":\"INTERNAL_ERROR\"}".to_string());
    (
        status,
        [(http::header::CONTENT_TYPE, "application/json")],
        body,
    )
        .into_response()
}
