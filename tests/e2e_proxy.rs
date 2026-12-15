use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{any, get};
use chrono::{Duration, Utc};
use futures_util::StreamExt;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

use ephtokens::ca::LocalCa;
use ephtokens::config::OperatingMode;
use ephtokens::policy::ScopeRule;
use ephtokens::presets::AuthType;
use ephtokens::proxy::{ProxyState, bind_loopback, build_router, serve_proxy_with_connect};
use ephtokens::runner::{RunConfig, ServiceGrant, execute_run};
use ephtokens::store::{ServiceRecord, Store, TokenRecord};
use ephtokens::token::generate_token;
use ephtokens::vault::{MemoryVault, SecretVault};

#[derive(Clone)]
struct UpstreamState {
    hit_count: Arc<AtomicUsize>,
    expected_auth: String,
    auth_header_name: String,
}

async fn mock_upstream_handler(
    State(state): State<UpstreamState>,
    headers: HeaderMap,
) -> (StatusCode, String) {
    state.hit_count.fetch_add(1, Ordering::SeqCst);
    let got = headers
        .get(&state.auth_header_name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if got != state.expected_auth {
        return (
            StatusCode::UNAUTHORIZED,
            format!("unexpected auth header: {got}"),
        );
    }
    (StatusCode::OK, "upstream-ok".to_string())
}

async fn start_mock_upstream(
    expected_auth: &str,
    auth_header_name: &str,
) -> (String, Arc<AtomicUsize>) {
    let hit_count = Arc::new(AtomicUsize::new(0));
    let state = UpstreamState {
        hit_count: Arc::clone(&hit_count),
        expected_auth: expected_auth.to_string(),
        auth_header_name: auth_header_name.to_string(),
    };
    let app = Router::new()
        .route("/{*path}", any(mock_upstream_handler))
        .route("/", any(mock_upstream_handler))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (format!("http://{addr}"), hit_count)
}

async fn start_test_proxy(store: Arc<Store>, vault: Arc<dyn SecretVault>) -> String {
    let (listener, local_addr) = bind_loopback(0).await.unwrap();
    let state = ProxyState::new(store, vault).unwrap();
    let app = build_router(state);
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{local_addr}")
}

fn setup_service(
    store: &Store,
    vault: &dyn SecretVault,
    name: &str,
    upstream_url: &str,
    auth_type: AuthType,
    auth_header: &str,
    secret: &str,
) {
    vault.set_secret(name, secret).unwrap();
    store
        .upsert_service(&ServiceRecord {
            name: name.to_string(),
            display_name: None,
            description: None,
            tags: Vec::new(),
            upstream_url: upstream_url.to_string(),
            auth_type,
            auth_header: auth_header.to_string(),
            env_token_var: Some("GITHUB_TOKEN".to_string()),
            env_url_var: Some("GITHUB_API_URL".to_string()),
            created_at: Utc::now(),
        })
        .unwrap();
}

fn mint_test_token(
    store: &Store,
    service: &str,
    methods: Vec<&str>,
    paths: Vec<&str>,
    max_requests: Option<i64>,
    ttl: Duration,
) -> (String, String) {
    let generated = generate_token();
    let now = Utc::now();
    store
        .insert_token(&TokenRecord {
            id: generated.id.clone(),
            token_hash: generated.token_hash,
            service: service.to_string(),
            allowed_methods: methods.into_iter().map(String::from).collect(),
            allowed_paths: paths.into_iter().map(String::from).collect(),
            max_requests,
            request_count: 0,
            expires_at: now + ttl,
            revoked_at: None,
            label: Some("test".to_string()),
            created_at: now,
        })
        .unwrap();
    (generated.id, generated.raw_token)
}

#[tokio::test]
async fn valid_request_swaps_secret_and_blocks_disallowed_and_traversal() {
    let (upstream_url, hits) =
        start_mock_upstream("Bearer ghp_real_secret_123", "authorization").await;
    let store = Arc::new(Store::open_in_memory().unwrap());
    let vault: Arc<dyn SecretVault> = Arc::new(MemoryVault::new());
    setup_service(
        &store,
        vault.as_ref(),
        "github",
        &upstream_url,
        AuthType::Bearer,
        "Authorization",
        "ghp_real_secret_123",
    );

    let proxy_url = start_test_proxy(Arc::clone(&store), Arc::clone(&vault)).await;
    let (_id, raw_token) = mint_test_token(
        &store,
        "github",
        vec!["GET"],
        vec!["/repos/*"],
        None,
        Duration::minutes(5),
    );

    let client = reqwest::Client::new();

    // 1. Valid GET /repos/octocat/hello-world succeeds and upstream sees real secret.
    let resp = client
        .get(format!("{proxy_url}/p/github/repos/octocat/hello-world"))
        .bearer_auth(&raw_token)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.text().await.unwrap(), "upstream-ok");
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // 2. Disallowed DELETE returns 403 and never hits upstream.
    let resp = client
        .delete(format!("{proxy_url}/p/github/repos/octocat/hello-world"))
        .bearer_auth(&raw_token)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // 3. Out-of-scope path returns 403 and never hits upstream.
    let resp = client
        .get(format!("{proxy_url}/p/github/user"))
        .bearer_auth(&raw_token)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // 4. Path traversal attempt returns 403 and never hits upstream.
    let req = reqwest::Request::new(
        reqwest::Method::GET,
        reqwest::Url::parse(&format!(
            "{proxy_url}/p/github/repos/a/%2e%2e/%2e%2e/orgs/secret"
        ))
        .unwrap(),
    );
    let mut req = req;
    req.headers_mut().insert(
        reqwest::header::AUTHORIZATION,
        format!("Bearer {raw_token}").parse().unwrap(),
    );
    let resp = client.execute(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn custom_header_auth_quota_expiry_and_revocation() {
    let (upstream_url, hits) = start_mock_upstream("sk-ant-real-key", "x-api-key").await;
    let store = Arc::new(Store::open_in_memory().unwrap());
    let vault: Arc<dyn SecretVault> = Arc::new(MemoryVault::new());
    setup_service(
        &store,
        vault.as_ref(),
        "anthropic",
        &upstream_url,
        AuthType::Header,
        "X-API-Key",
        "sk-ant-real-key",
    );

    let proxy_url = start_test_proxy(Arc::clone(&store), Arc::clone(&vault)).await;
    let (tok_id, raw_token) = mint_test_token(
        &store,
        "anthropic",
        vec!["POST"],
        vec!["/v1/messages"],
        Some(2),
        Duration::minutes(5),
    );

    let client = reqwest::Client::new();

    // Quota: 2 allowed requests succeed using custom header X-API-Key: eph_...
    for _ in 0..2 {
        let resp = client
            .post(format!("{proxy_url}/p/anthropic/v1/messages"))
            .header("X-API-Key", &raw_token)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    // 3rd request exceeds --max-requests -> 403
    let resp = client
        .post(format!("{proxy_url}/p/anthropic/v1/messages"))
        .header("X-API-Key", &raw_token)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    // Revocation -> 403
    assert!(store.revoke_token(&tok_id).unwrap());
    let resp = client
        .post(format!("{proxy_url}/p/anthropic/v1/messages"))
        .header("X-API-Key", &raw_token)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // Expired token -> 401
    let (_exp_id, exp_raw) = mint_test_token(
        &store,
        "anthropic",
        vec!["POST"],
        vec!["/v1/messages"],
        None,
        Duration::seconds(-10),
    );
    let resp = client
        .post(format!("{proxy_url}/p/anthropic/v1/messages"))
        .header("X-API-Key", &exp_raw)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(hits.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn streaming_sse_passes_through_incrementally() {
    let (tx, rx) = mpsc::channel::<Result<axum::body::Bytes, std::io::Error>>(4);
    let tx_holder = Arc::new(tokio::sync::Mutex::new(Some(tx)));
    let rx_holder = Arc::new(tokio::sync::Mutex::new(Some(rx)));

    let app = Router::new().route(
        "/v1/stream",
        get({
            let rx_holder = Arc::clone(&rx_holder);
            move || async move {
                let rx = rx_holder.lock().await.take().unwrap();
                let stream = ReceiverStream::new(rx);
                Response::builder()
                    .status(StatusCode::OK)
                    .header("content-type", "text/event-stream")
                    .body(Body::from_stream(stream))
                    .unwrap()
            }
        }),
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let store = Arc::new(Store::open_in_memory().unwrap());
    let vault: Arc<dyn SecretVault> = Arc::new(MemoryVault::new());
    setup_service(
        &store,
        vault.as_ref(),
        "openai",
        &format!("http://{upstream_addr}"),
        AuthType::Bearer,
        "Authorization",
        "sk-real",
    );
    let proxy_url = start_test_proxy(Arc::clone(&store), Arc::clone(&vault)).await;
    let (_id, raw_token) = mint_test_token(
        &store,
        "openai",
        vec!["GET"],
        vec!["/v1/stream"],
        None,
        Duration::minutes(5),
    );

    let client = reqwest::Client::new();
    let sender = tx_holder.lock().await.take().unwrap();
    sender
        .send(Ok(axum::body::Bytes::from_static(b"data: chunk1\n\n")))
        .await
        .unwrap();

    let resp = client
        .get(format!("{proxy_url}/p/openai/v1/stream"))
        .bearer_auth(&raw_token)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let mut stream = resp.bytes_stream();
    // First chunk must arrive BEFORE the stream is closed!
    let first = tokio::time::timeout(std::time::Duration::from_secs(2), stream.next())
        .await
        .expect("timed out waiting for first SSE chunk")
        .unwrap()
        .unwrap();
    assert_eq!(first.as_ref(), b"data: chunk1\n\n");

    sender
        .send(Ok(axum::body::Bytes::from_static(b"data: chunk2\n\n")))
        .await
        .unwrap();
    drop(sender);

    let second = stream.next().await.unwrap().unwrap();
    assert_eq!(second.as_ref(), b"data: chunk2\n\n");
}

#[tokio::test]
async fn eph_run_injects_env_proxies_and_revokes_on_exit() {
    let (upstream_url, hits) = start_mock_upstream("Bearer ghp_run_secret", "authorization").await;
    let store = Arc::new(Store::open_in_memory().unwrap());
    let vault: Arc<dyn SecretVault> = Arc::new(MemoryVault::new());
    setup_service(
        &store,
        vault.as_ref(),
        "github",
        &upstream_url,
        AuthType::Bearer,
        "Authorization",
        "ghp_run_secret",
    );

    let code = execute_run(
        Arc::clone(&store),
        Arc::clone(&vault),
        RunConfig {
            grants: vec![ServiceGrant {
                service: "github".to_string(),
                rules: vec![ScopeRule::parse("GET:/repos/*").unwrap()],
            }],
            ttl: Duration::minutes(5),
            max_requests: Some(10),
            port: 0,
            mode: OperatingMode::Loopback,
            ca: None,
            label: Some("e2e-run".to_string()),
            command: vec![
                "sh".to_string(),
                "-c".to_string(),
                r#"test -n "$GITHUB_TOKEN" && test -n "$GITHUB_API_URL" && case "$GITHUB_TOKEN" in eph_*) true ;; *) exit 2 ;; esac && curl -sf -H "Authorization: Bearer $GITHUB_TOKEN" "$GITHUB_API_URL/repos/octocat/hello" >/dev/null"#.to_string(),
            ],
        },
    )
    .await
    .unwrap();

    assert_eq!(code, 0);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // Token must be automatically revoked after child exits.
    let tokens = store.list_tokens(Some("github")).unwrap();
    assert_eq!(tokens.len(), 1);
    assert!(tokens[0].revoked_at.is_some());
    assert_eq!(tokens[0].request_count, 1);
}

#[tokio::test]
async fn https_connect_proxy_mitm_swaps_secret_and_enforces_scope() {
    let (upstream_url, hits) =
        start_mock_upstream("Bearer ghp_connect_secret", "authorization").await;

    // Extract port from mock upstream URL and register a service whose upstream_url
    // uses `localhost` so CONNECT localhost:<port> matches it.
    let parsed = reqwest::Url::parse(&upstream_url).unwrap();
    let upstream_port = parsed.port().unwrap();
    let localhost_upstream = format!("http://localhost:{upstream_port}");

    let ca_dir = tempfile::tempdir().unwrap();
    let ca = Arc::new(LocalCa::load_or_create(ca_dir.path()).unwrap());
    let ca_pem = std::fs::read(ca.cert_path()).unwrap();
    let reqwest_ca = reqwest::Certificate::from_pem(&ca_pem).unwrap();

    let store = Arc::new(Store::open_in_memory().unwrap());
    let vault: Arc<dyn SecretVault> = Arc::new(MemoryVault::new());
    setup_service(
        &store,
        vault.as_ref(),
        "github",
        &localhost_upstream,
        AuthType::Bearer,
        "Authorization",
        "ghp_connect_secret",
    );

    let (listener, local_addr) = bind_loopback(0).await.unwrap();
    let state = ProxyState::new(Arc::clone(&store), Arc::clone(&vault))
        .unwrap()
        .with_ca(Arc::clone(&ca));
    tokio::spawn(async move {
        serve_proxy_with_connect(listener, state, std::future::pending())
            .await
            .unwrap();
    });

    let (_id, raw_token) = mint_test_token(
        &store,
        "github",
        vec!["GET"],
        vec!["/repos/*"],
        None,
        Duration::minutes(5),
    );

    let client = reqwest::Client::builder()
        .proxy(reqwest::Proxy::https(format!("http://{local_addr}")).unwrap())
        .add_root_certificate(reqwest_ca)
        .build()
        .unwrap();

    // Request targets https://localhost:<port>/repos/octocat/hello over HTTPS_PROXY CONNECT.
    // The proxy terminates TLS using the local CA, validates eph_..., swaps the secret,
    // and forwards to the mock upstream.
    let resp = client
        .get(format!(
            "https://localhost:{upstream_port}/repos/octocat/hello"
        ))
        .bearer_auth(&raw_token)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.text().await.unwrap(), "upstream-ok");
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // Out-of-scope DELETE over HTTPS_PROXY CONNECT is blocked with 403 and never hits upstream.
    let resp = client
        .delete(format!(
            "https://localhost:{upstream_port}/repos/octocat/hello"
        ))
        .bearer_auth(&raw_token)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // Unregistered host over HTTPS_PROXY CONNECT must be rejected (no open proxy / SSRF).
    let ssrf_attempt = client
        .get("https://169.254.169.254/latest/meta-data/")
        .bearer_auth(&raw_token)
        .send()
        .await;
    assert!(ssrf_attempt.is_err());
}

#[tokio::test]
async fn connection_nominated_headers_are_stripped_and_case_insensitive_bearer() {
    let seen_smuggled = Arc::new(AtomicUsize::new(0));
    let app = Router::new().route(
        "/repos/test",
        get({
            let seen_smuggled = Arc::clone(&seen_smuggled);
            move |headers: HeaderMap| {
                let seen_smuggled = Arc::clone(&seen_smuggled);
                async move {
                    if headers.contains_key("x-smuggled-header") {
                        seen_smuggled.fetch_add(1, Ordering::SeqCst);
                    }
                    (StatusCode::OK, "ok")
                }
            }
        }),
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let store = Arc::new(Store::open_in_memory().unwrap());
    let vault: Arc<dyn SecretVault> = Arc::new(MemoryVault::new());
    setup_service(
        &store,
        vault.as_ref(),
        "github",
        &format!("http://{upstream_addr}"),
        AuthType::Bearer,
        "Authorization",
        "ghp_real",
    );
    let proxy_url = start_test_proxy(Arc::clone(&store), Arc::clone(&vault)).await;
    let (_id, raw_token) = mint_test_token(
        &store,
        "github",
        vec!["GET"],
        vec!["/repos/*"],
        None,
        Duration::minutes(5),
    );

    let client = reqwest::Client::new();
    let resp = client
        .get(format!("{proxy_url}/p/github/repos/test"))
        .header("Authorization", format!("BEARER {raw_token}"))
        .header("Connection", "X-Smuggled-Header")
        .header("X-Smuggled-Header", "should-be-stripped")
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(seen_smuggled.load(Ordering::SeqCst), 0);
}
