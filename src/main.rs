use std::io::{self, Read};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use chrono::Utc;
use clap::{CommandFactory, Parser};
use comfy_table::{Attribute, Cell, Color};
use serde_json::json;
use tracing_subscriber::EnvFilter;
use zeroize::Zeroizing;

use ephtokens::ca::LocalCa;
use ephtokens::cli::{
    AuthSchemeArg, Cli, Commands, LogsArgs, MintArgs, ModeArg, ProxyArgs, RevokeArgs, RunArgs,
    ServiceAddArgs, ServiceCommands, TokensArgs, UpdateArgs,
};
use ephtokens::config::{AppConfig, OperatingMode};
use ephtokens::output;
use ephtokens::policy::{ScopeRule, parse_duration, parse_scope_list};
use ephtokens::presets::{AuthType, PRESETS, find_preset};
use ephtokens::proxy::{ProxyState, bind_loopback, build_router, serve_proxy_with_connect};
use ephtokens::runner::{RunConfig, ServiceGrant, execute_run, parse_grant_flag};
use ephtokens::store::{ServiceRecord, Store, TokenRecord};
use ephtokens::token::generate_token;
use ephtokens::vault::{KeyringVault, SecretVault};

#[tokio::main]
async fn main() {
    init_tracing();
    if let Err(err) = run_cli().await {
        eprintln!("{} {err:#}", output::err_label("error:"));
        std::process::exit(1);
    }
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

async fn run_cli() -> Result<()> {
    let cli = Cli::parse();
    let as_json = cli.json;

    if let Some(Commands::Completions { shell }) = cli.command {
        let mut cmd = Cli::command();
        clap_complete::generate(shell, &mut cmd, "eph", &mut io::stdout());
        return Ok(());
    }

    let store = Arc::new(Store::open_default()?);
    let vault: Arc<dyn SecretVault> = Arc::new(KeyringVault);

    let command = match cli.command {
        Some(cmd) => cmd,
        None => {
            if !output::is_tty() || as_json {
                Cli::command().print_help()?;
                println!();
                return Ok(());
            }
            return run_interactive_menu(store, vault).await;
        }
    };

    dispatch_command(command, store, vault, as_json).await
}

async fn dispatch_command(
    command: Commands,
    store: Arc<Store>,
    vault: Arc<dyn SecretVault>,
    as_json: bool,
) -> Result<()> {
    match command {
        Commands::Setup => cmd_setup(&store, vault.as_ref(), as_json),
        Commands::Service { action } => match action {
            ServiceCommands::Add(args) => cmd_service_add(&store, vault.as_ref(), args, as_json),
            ServiceCommands::List => cmd_service_list(&store, vault.as_ref(), as_json),
            ServiceCommands::Remove { name } => {
                cmd_service_remove(&store, vault.as_ref(), &name, as_json)
            }
        },
        Commands::Mint(args) => cmd_mint(&store, vault.as_ref(), args, as_json),
        Commands::Tokens(args) => cmd_tokens(&store, args, as_json),
        Commands::Revoke(args) => cmd_revoke(&store, args, as_json),
        Commands::Proxy(args) => cmd_proxy(store, vault, args).await,
        Commands::Run(args) => cmd_run(store, vault, args).await,
        Commands::Logs(args) => cmd_logs(&store, args, as_json),
        Commands::Update(args) => cmd_update(args, as_json).await,
        Commands::Completions { .. } => unreachable!(),
    }
}

async fn run_interactive_menu(store: Arc<Store>, vault: Arc<dyn SecretVault>) -> Result<()> {
    cliclack::intro("ephtokens (eph) — Local Ephemeral Secrets")?;

    let action = cliclack::select("What would you like to do?")
        .item(
            "setup",
            "Setup wizard",
            "Choose proxy mode & configure presets",
        )
        .item(
            "mint",
            "Mint ephemeral token",
            "Create a scoped, short-lived eph_ token",
        )
        .item(
            "service_add",
            "Add service",
            "Store a real API key in the OS Keychain",
        )
        .item(
            "service_list",
            "List services",
            "View registered services & keychain status",
        )
        .item(
            "tokens",
            "List tokens",
            "Inspect active, expired, and revoked tokens",
        )
        .item(
            "revoke",
            "Revoke tokens",
            "Immediately revoke active tokens",
        )
        .item("logs", "View audit logs", "Inspect recent proxied requests")
        .item("proxy", "Start proxy", "Run standalone loopback proxy")
        .interact()?;

    cliclack::outro("")?;

    match action {
        "setup" => cmd_setup(&store, vault.as_ref(), false),
        "mint" => cmd_mint(
            &store,
            vault.as_ref(),
            MintArgs {
                service: None,
                ttl: "15m".to_string(),
                max_requests: None,
                allow: None,
                allow_all: false,
                label: None,
                port: 8787,
            },
            false,
        ),
        "service_add" => cmd_service_add(
            &store,
            vault.as_ref(),
            ServiceAddArgs {
                name: None,
                display_name: None,
                description: None,
                tags: None,
                url: None,
                auth: None,
                header: None,
                token_env: None,
                url_env: None,
                preset: None,
                secret_stdin: false,
            },
            false,
        ),
        "service_list" => cmd_service_list(&store, vault.as_ref(), false),
        "tokens" => cmd_tokens(&store, TokensArgs { service: None }, false),
        "revoke" => cmd_revoke(
            &store,
            RevokeArgs {
                token_id: None,
                all: false,
                service: None,
            },
            false,
        ),
        "logs" => cmd_logs(
            &store,
            LogsArgs {
                limit: 20,
                service: None,
            },
            false,
        ),
        "proxy" => {
            cmd_proxy(
                store,
                vault,
                ProxyArgs {
                    port: 8787,
                    mode: None,
                },
            )
            .await
        }
        _ => Ok(()),
    }
}

fn resolve_mode(arg: Option<ModeArg>, cfg: &AppConfig) -> OperatingMode {
    match arg {
        Some(ModeArg::Loopback) => OperatingMode::Loopback,
        Some(ModeArg::HttpsProxy) => OperatingMode::HttpsProxy,
        None => cfg.mode,
    }
}

fn cmd_setup(store: &Store, vault: &dyn SecretVault, as_json: bool) -> Result<()> {
    if !output::is_tty() || as_json {
        bail!("`eph setup` requires an interactive terminal (use `eph service add` for scripting)");
    }

    let mut cfg = AppConfig::load_default()?;
    cliclack::intro("ephtokens (eph) — Interactive Setup")?;

    let selected_mode = cliclack::select("Choose proxy operating mode")
        .initial_value(cfg.mode)
        .item(
            OperatingMode::Loopback,
            "Loopback URL Proxy (Recommended)",
            "Zero CA required — injects *_BASE_URL + eph_ tokens",
        )
        .item(
            OperatingMode::HttpsProxy,
            "Transparent HTTPS Proxy (Local CA)",
            "Intercepts HTTPS_PROXY traffic without changing base URLs",
        )
        .interact()?;

    cfg.mode = selected_mode;
    cfg.save_default()?;
    cliclack::log::success(format!(
        "Saved mode = {} ({})",
        cfg.mode.as_str(),
        AppConfig::config_path()?.display()
    ))?;

    if cfg.mode == OperatingMode::HttpsProxy {
        let ca = LocalCa::load_or_create(&AppConfig::ca_dir()?)?;
        cliclack::log::success(format!("Local Root CA ready: {}", ca.cert_path().display()))?;
        cliclack::log::info(
            "`eph run` automatically injects SSL_CERT_FILE, NODE_EXTRA_CA_CERTS, and REQUESTS_CA_BUNDLE.",
        )?;
        #[cfg(target_os = "macos")]
        cliclack::log::remark(format!(
            "Optional system-wide trust: sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain {}",
            ca.cert_path().display()
        ))?;
    }

    let mut multiselect = cliclack::multiselect(
        "Select built-in presets to configure (Space to toggle, Enter to continue)",
    )
    .required(false);

    for preset in PRESETS {
        let configured = store.get_service(preset.name)?.is_some() && vault.has_secret(preset.name);
        let hint = if configured {
            format!("{} [configured]", preset.upstream_url)
        } else {
            preset.upstream_url.to_string()
        };
        multiselect = multiselect.item(preset.name, preset.name, hint);
    }

    let chosen_names: Vec<&str> = multiselect.interact()?;
    for name in chosen_names {
        let Some(preset) = find_preset(name) else {
            continue;
        };
        let secret: String = cliclack::password(format!("Enter API key for '{}'", preset.name))
            .mask('•')
            .allow_empty()
            .interact()?;
        if secret.trim().is_empty() {
            cliclack::log::warning(format!("Skipped '{}' (empty secret).", preset.name))?;
            continue;
        }
        vault.set_secret(preset.name, secret.trim())?;
        store.upsert_service(&ServiceRecord {
            name: preset.name.to_string(),
            display_name: None,
            description: None,
            tags: Vec::new(),
            upstream_url: preset.upstream_url.to_string(),
            auth_type: preset.auth_type,
            auth_header: preset.auth_header.to_string(),
            env_token_var: Some(preset.env_token_var.to_string()),
            env_url_var: Some(preset.env_url_var.to_string()),
            created_at: Utc::now(),
        })?;
        cliclack::log::success(format!(
            "Configured '{}' -> {} [saved in OS Keychain]",
            preset.name, preset.upstream_url
        ))?;
    }

    cliclack::outro("Setup complete! Try `eph run <service> --allow \"GET:/**\" -- <command>`")?;
    Ok(())
}

fn cmd_service_add(
    store: &Store,
    vault: &dyn SecretVault,
    args: ServiceAddArgs,
    as_json: bool,
) -> Result<()> {
    let interactive = output::is_tty() && !args.secret_stdin && !as_json;

    let (name, preset_name, url_opt) = if args.name.is_none() && args.preset.is_none() {
        if !interactive {
            bail!("missing <name> (or specify --preset)");
        }
        cliclack::intro("Add Service")?;
        let mut sel = cliclack::select("Choose a built-in preset or custom service");
        for p in PRESETS {
            sel = sel.item(p.name, p.name, p.upstream_url);
        }
        sel = sel.item("__custom__", "Custom API", "Enter your own upstream URL");
        let choice = sel.interact()?;
        if choice == "__custom__" {
            let custom_name: String =
                cliclack::input("Service name (e.g. custom-api)").interact()?;
            let custom_url: String =
                cliclack::input("Upstream base URL (e.g. https://api.example.com)").interact()?;
            (custom_name, None, Some(custom_url))
        } else {
            (choice.to_string(), Some(choice.to_string()), None)
        }
    } else {
        (
            args.name.unwrap_or_else(|| args.preset.clone().unwrap()),
            args.preset,
            args.url,
        )
    };

    let preset = preset_name
        .as_deref()
        .map(|p| {
            find_preset(p).with_context(|| {
                format!(
                    "unknown preset '{p}' (supported: github, stripe, openai, anthropic, linear, slack)"
                )
            })
        })
        .transpose()?;

    let upstream_url = url_opt
        .or_else(|| preset.map(|p| p.upstream_url.to_string()))
        .context("missing --url (or specify --preset)")?;

    if !upstream_url.starts_with("https://") && !upstream_url.starts_with("http://") {
        bail!("upstream URL must start with https:// or http://");
    }

    let auth_type = match args.auth {
        Some(AuthSchemeArg::Bearer) => AuthType::Bearer,
        Some(AuthSchemeArg::Header) => AuthType::Header,
        Some(AuthSchemeArg::Basic) => AuthType::Basic,
        None => preset.map(|p| p.auth_type).unwrap_or(AuthType::Bearer),
    };

    let auth_header = args
        .header
        .or_else(|| preset.map(|p| p.auth_header.to_string()))
        .unwrap_or_else(|| match auth_type {
            AuthType::Header => "X-API-Key".to_string(),
            AuthType::Bearer | AuthType::Basic => "Authorization".to_string(),
        });

    let env_token_var = args
        .token_env
        .or_else(|| preset.map(|p| p.env_token_var.to_string()));
    let env_url_var = args
        .url_env
        .or_else(|| preset.map(|p| p.env_url_var.to_string()));

    let secret = read_secret(&name, args.secret_stdin, interactive)?;
    if secret.trim().is_empty() {
        bail!("secret cannot be empty");
    }

    vault.set_secret(&name, secret.trim())?;

    let tags: Vec<String> = args
        .tags
        .as_deref()
        .map(|raw| {
            raw.split(',')
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let record = ServiceRecord {
        name: name.clone(),
        display_name: args.display_name.clone(),
        description: args.description.clone(),
        tags: tags.clone(),
        upstream_url: upstream_url.clone(),
        auth_type,
        auth_header: auth_header.clone(),
        env_token_var,
        env_url_var,
        created_at: Utc::now(),
    };
    store.upsert_service(&record)?;

    if as_json {
        output::print_json(&json!({
            "service": name,
            "display_name": args.display_name,
            "description": args.description,
            "tags": tags,
            "upstream_url": upstream_url,
            "auth_type": auth_type.as_str(),
            "auth_header": auth_header,
            "keychain": "present"
        }));
    } else {
        println!(
            "{} '{}' -> {} ({}: {}) [secret stored in OS keychain]",
            output::ok_label("Added service"),
            output::bold_label(&name),
            output::cyan_label(&upstream_url),
            auth_type.as_str(),
            auth_header
        );
    }
    Ok(())
}

fn read_secret(service: &str, from_stdin: bool, interactive: bool) -> Result<Zeroizing<String>> {
    if from_stdin {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .context("failed reading secret from stdin")?;
        return Ok(Zeroizing::new(
            buf.trim_end_matches(&['\r', '\n'][..]).to_string(),
        ));
    }

    if interactive {
        let pw: String = cliclack::password(format!("Enter secret for service '{service}'"))
            .mask('•')
            .interact()?;
        return Ok(Zeroizing::new(pw));
    }

    let prompt = format!("Enter secret for service '{service}': ");
    let pw = rpassword::prompt_password(prompt).context("failed reading secret from terminal")?;
    Ok(Zeroizing::new(pw))
}

fn cmd_service_list(store: &Store, vault: &dyn SecretVault, as_json: bool) -> Result<()> {
    let services = store.list_services()?;
    if as_json {
        let items: Vec<_> = services
            .into_iter()
            .map(|svc| {
                let keychain = vault.has_secret(&svc.name);
                json!({
                    "name": svc.name,
                    "display_name": svc.display_name,
                    "description": svc.description,
                    "tags": svc.tags,
                    "upstream_url": svc.upstream_url,
                    "auth_type": svc.auth_type.as_str(),
                    "auth_header": svc.auth_header,
                    "keychain": keychain,
                })
            })
            .collect();
        output::print_json(&items);
        return Ok(());
    }

    if services.is_empty() {
        println!(
            "No services registered. Run `eph setup` or `eph service add <name> --preset github`."
        );
        return Ok(());
    }

    let mut table = output::new_table(&[
        "SERVICE",
        "NAME",
        "UPSTREAM URL",
        "AUTH",
        "TAGS",
        "DESCRIPTION",
        "KEYCHAIN",
    ]);
    for svc in services {
        let keychain_cell = if vault.has_secret(&svc.name) {
            Cell::new("present").fg(Color::Green)
        } else {
            Cell::new("missing").fg(Color::Red)
        };
        let tags_str = if svc.tags.is_empty() {
            "-".to_string()
        } else {
            svc.tags.join(", ")
        };
        table.add_row(vec![
            Cell::new(&svc.name).add_attribute(Attribute::Bold),
            Cell::new(svc.display_name.as_deref().unwrap_or("-")),
            Cell::new(svc.upstream_url),
            Cell::new(format!("{}: {}", svc.auth_type.as_str(), svc.auth_header)),
            Cell::new(tags_str).fg(Color::Cyan),
            Cell::new(svc.description.as_deref().unwrap_or("-")),
            keychain_cell,
        ]);
    }
    println!("{table}");
    Ok(())
}

fn cmd_service_remove(
    store: &Store,
    vault: &dyn SecretVault,
    name: &str,
    as_json: bool,
) -> Result<()> {
    let removed = store.remove_service(name)?;
    vault.delete_secret(name)?;
    if as_json {
        output::print_json(&json!({ "service": name, "removed": removed }));
    } else if removed {
        println!(
            "{} '{}' and deleted its OS keychain secret.",
            output::warn_label("Removed service"),
            output::bold_label(name)
        );
    } else {
        println!("Service '{name}' was not in SQLite; ensured OS keychain entry is deleted.");
    }
    Ok(())
}

fn cmd_mint(store: &Store, vault: &dyn SecretVault, args: MintArgs, as_json: bool) -> Result<()> {
    let interactive = output::is_tty() && !as_json && args.service.is_none();

    let service_name = match args.service {
        Some(s) => s,
        None => {
            if !output::is_tty() || as_json {
                bail!("missing <service>");
            }
            let services = store.list_services()?;
            if services.is_empty() {
                bail!("no services registered; run `eph setup` first");
            }
            cliclack::intro("Mint Ephemeral Token")?;
            let mut sel = cliclack::select("Select service");
            for s in &services {
                sel = sel.item(s.name.as_str(), s.name.as_str(), s.upstream_url.as_str());
            }
            sel.interact()?.to_string()
        }
    };

    let svc = store
        .get_service(&service_name)?
        .with_context(|| format!("service '{service_name}' is not registered"))?;
    if !vault.has_secret(&svc.name) {
        bail!(
            "no secret found in OS keychain for service '{}'; run `eph service add {}` first",
            svc.name,
            svc.name
        );
    }

    let (ttl_str, allow_str, allow_all) = if interactive {
        let ttl_in: String = cliclack::input("Token TTL (e.g. 30s, 15m, 2h, 1d)")
            .default_input(&args.ttl)
            .interact()?;
        let scope_in: String =
            cliclack::input("Allowed scopes (e.g. GET:/repos/*,GET:/user or * for all)")
                .default_input("GET:/**")
                .interact()?;
        if scope_in.trim() == "*" || scope_in.trim() == "*:/**" {
            (ttl_in, None, true)
        } else {
            (ttl_in, Some(scope_in), false)
        }
    } else {
        (args.ttl, args.allow, args.allow_all)
    };

    let (allowed_methods, allowed_paths) = if allow_all {
        (vec!["*".to_string()], vec!["/**".to_string()])
    } else if let Some(ref allow_val) = allow_str {
        parse_scope_list(allow_val)?
    } else {
        bail!(
            "least-privilege required: pass --allow \"GET:/path/*,...\" or --allow-all explicitly"
        );
    };

    let ttl = parse_duration(&ttl_str)?;
    let now = Utc::now();
    let expires_at = now + ttl;
    let generated = generate_token();

    let record = TokenRecord {
        id: generated.id.clone(),
        token_hash: generated.token_hash,
        service: svc.name.clone(),
        allowed_methods: allowed_methods.clone(),
        allowed_paths: allowed_paths.clone(),
        max_requests: args.max_requests,
        request_count: 0,
        expires_at,
        revoked_at: None,
        label: args.label,
        created_at: now,
    };
    store.insert_token(&record)?;

    let scopes: Vec<String> = allowed_methods
        .iter()
        .zip(allowed_paths.iter())
        .map(|(m, p)| format!("{m}:{p}"))
        .collect();
    let proxy_url = format!("http://127.0.0.1:{}/p/{}", args.port, svc.name);

    if as_json {
        output::print_json(&json!({
            "id": generated.id,
            "token": generated.raw_token,
            "service": svc.name,
            "proxy_url": proxy_url,
            "scopes": scopes,
            "expires_at": expires_at.to_rfc3339(),
            "max_requests": args.max_requests,
        }));
    } else {
        println!(
            "{} {}",
            output::dim_label("Token ID:  "),
            output::bold_label(&generated.id)
        );
        println!(
            "{} {}",
            output::dim_label("Token:     "),
            output::ok_label(&generated.raw_token)
        );
        println!(
            "{} {}",
            output::dim_label("Proxy URL: "),
            output::cyan_label(&proxy_url)
        );
        println!("{} {}", output::dim_label("Scopes:    "), scopes.join(", "));
        println!(
            "{} {}",
            output::dim_label("Expires at:"),
            expires_at.to_rfc3339()
        );
        if let Some(max) = args.max_requests {
            println!("{} {max}", output::dim_label("Max reqs:  "));
        }
    }
    Ok(())
}

fn cmd_tokens(store: &Store, args: TokensArgs, as_json: bool) -> Result<()> {
    let tokens = store.list_tokens(args.service.as_deref())?;
    let now = Utc::now();

    if as_json {
        let items: Vec<_> = tokens
            .into_iter()
            .map(|tok| {
                let status = if tok.revoked_at.is_some() {
                    "revoked"
                } else if now >= tok.expires_at {
                    "expired"
                } else if tok.max_requests.is_some_and(|m| tok.request_count >= m) {
                    "exhausted"
                } else {
                    "active"
                };
                json!({
                    "id": tok.id,
                    "service": tok.service,
                    "status": status,
                    "request_count": tok.request_count,
                    "max_requests": tok.max_requests,
                    "expires_at": tok.expires_at.to_rfc3339(),
                    "allowed_methods": tok.allowed_methods,
                    "allowed_paths": tok.allowed_paths,
                    "label": tok.label,
                })
            })
            .collect();
        output::print_json(&items);
        return Ok(());
    }

    if tokens.is_empty() {
        println!("No ephemeral tokens found.");
        return Ok(());
    }

    let mut table = output::new_table(&[
        "ID",
        "SERVICE",
        "STATUS",
        "REQUESTS",
        "EXPIRES IN",
        "SCOPES",
        "LABEL",
    ]);

    for tok in tokens {
        let (status, status_color) = if tok.revoked_at.is_some() {
            ("revoked", Color::Red)
        } else if now >= tok.expires_at {
            ("expired", Color::Yellow)
        } else if tok.max_requests.is_some_and(|m| tok.request_count >= m) {
            ("exhausted", Color::Yellow)
        } else {
            ("active", Color::Green)
        };

        let reqs = match tok.max_requests {
            Some(m) => format!("{}/{}", tok.request_count, m),
            None => format!("{}/inf", tok.request_count),
        };

        let expires_in = if now >= tok.expires_at {
            "expired".to_string()
        } else {
            let secs = (tok.expires_at - now).num_seconds();
            if secs >= 3600 {
                format!("{}h{}m", secs / 3600, (secs % 3600) / 60)
            } else if secs >= 60 {
                format!("{}m{}s", secs / 60, secs % 60)
            } else {
                format!("{secs}s")
            }
        };

        let scopes: Vec<String> = tok
            .allowed_methods
            .iter()
            .zip(tok.allowed_paths.iter())
            .map(|(m, p)| format!("{m}:{p}"))
            .collect();

        table.add_row(vec![
            Cell::new(tok.id).add_attribute(Attribute::Bold),
            Cell::new(tok.service),
            Cell::new(status).fg(status_color),
            Cell::new(reqs),
            Cell::new(expires_in),
            Cell::new(scopes.join(", ")),
            Cell::new(tok.label.as_deref().unwrap_or("-")),
        ]);
    }
    println!("{table}");
    Ok(())
}

fn cmd_revoke(store: &Store, args: RevokeArgs, as_json: bool) -> Result<()> {
    if args.all {
        let count = store.revoke_all()?;
        if as_json {
            output::print_json(&json!({ "revoked": count }));
        } else {
            println!("Revoked {count} active token(s).");
        }
        return Ok(());
    }
    if let Some(svc) = args.service {
        let count = store.revoke_by_service(&svc)?;
        if as_json {
            output::print_json(&json!({ "service": svc, "revoked": count }));
        } else {
            println!("Revoked {count} active token(s) for service '{svc}'.");
        }
        return Ok(());
    }
    if let Some(id) = args.token_id {
        let revoked = store.revoke_token(&id)?;
        if as_json {
            output::print_json(&json!({ "token_id": id, "revoked": revoked }));
        } else if revoked {
            println!("Revoked token '{id}'.");
        } else {
            println!("Token '{id}' was not found or already revoked.");
        }
        return Ok(());
    }

    if output::is_tty() && !as_json {
        let now = Utc::now();
        let active: Vec<_> = store
            .list_tokens(None)?
            .into_iter()
            .filter(|t| t.revoked_at.is_none() && t.expires_at > now)
            .collect();
        if active.is_empty() {
            println!("No active tokens to revoke.");
            return Ok(());
        }
        let mut ms = cliclack::multiselect("Select active tokens to revoke").required(false);
        for tok in &active {
            ms = ms.item(
                tok.id.as_str(),
                format!("{} ({})", tok.id, tok.service),
                tok.label.as_deref().unwrap_or("unlabeled"),
            );
        }
        let selected: Vec<&str> = ms.interact()?;
        for id in selected {
            let _ = store.revoke_token(id)?;
            println!("{} '{id}'", output::warn_label("Revoked"));
        }
        return Ok(());
    }

    bail!("specify <token_id>, --service <name>, or --all");
}

async fn cmd_proxy(store: Arc<Store>, vault: Arc<dyn SecretVault>, args: ProxyArgs) -> Result<()> {
    let cfg = AppConfig::load_default()?;
    let mode = resolve_mode(args.mode, &cfg);
    let (listener, local_addr) = bind_loopback(args.port).await?;
    let mut state = ProxyState::new(store, vault)?;

    if mode == OperatingMode::HttpsProxy {
        let ca = Arc::new(LocalCa::load_or_create(&AppConfig::ca_dir()?)?);
        state = state.with_ca(ca);
    }

    println!(
        "{} http://{local_addr} (mode: {})",
        output::ok_label("ephtokens proxy listening on"),
        mode.as_str()
    );
    println!(
        "{} http://{local_addr}/p/<service>/*",
        output::dim_label("Forwarding route:")
    );

    if mode == OperatingMode::HttpsProxy {
        serve_proxy_with_connect(listener, state, async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .context("proxy server error")?;
    } else {
        let router = build_router(state);
        axum::serve(listener, router)
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await
            .context("proxy server error")?;
    }
    Ok(())
}

async fn cmd_run(store: Arc<Store>, vault: Arc<dyn SecretVault>, args: RunArgs) -> Result<()> {
    let cfg = AppConfig::load_default()?;
    let mode = resolve_mode(args.mode, &cfg);
    let ca = if mode == OperatingMode::HttpsProxy {
        Some(Arc::new(LocalCa::load_or_create(&AppConfig::ca_dir()?)?))
    } else {
        None
    };

    let ttl = parse_duration(&args.ttl)?;
    let mut grants: Vec<ServiceGrant> = Vec::new();

    for raw_grant in &args.grants {
        grants.push(parse_grant_flag(raw_grant)?);
    }

    if let Some(service) = args.service {
        let rules = if args.allow_all {
            vec![ScopeRule {
                method: "*".to_string(),
                path_pattern: "/**".to_string(),
            }]
        } else if let Some(ref allow_str) = args.allow {
            let (methods, paths) = parse_scope_list(allow_str)?;
            methods
                .into_iter()
                .zip(paths)
                .map(|(method, path_pattern)| ScopeRule {
                    method,
                    path_pattern,
                })
                .collect()
        } else {
            bail!(
                "least-privilege required for '{service}': pass --allow \"GET:/path/*\" or --allow-all"
            );
        };
        grants.push(ServiceGrant { service, rules });
    }

    let code = execute_run(
        store,
        vault,
        RunConfig {
            grants,
            ttl,
            max_requests: args.max_requests,
            port: args.port,
            mode,
            ca,
            label: args.label,
            command: args.command,
        },
    )
    .await?;

    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}

fn cmd_logs(store: &Store, args: LogsArgs, as_json: bool) -> Result<()> {
    let logs = store.list_audit_logs(args.limit, args.service.as_deref())?;
    if as_json {
        output::print_json(&logs);
        return Ok(());
    }

    if logs.is_empty() {
        println!("No audit logs recorded yet.");
        return Ok(());
    }

    let mut table = output::new_table(&[
        "TIMESTAMP",
        "DECISION",
        "SERVICE",
        "METHOD",
        "PATH",
        "STATUS",
        "TOKEN",
        "LATENCY",
    ]);
    for entry in logs {
        let decision_color = match entry.decision.as_str() {
            "ALLOW" => Color::Green,
            "DENY_EXPIRED" | "DENY_QUOTA" => Color::Yellow,
            _ => Color::Red,
        };
        let status_cell = match entry.upstream_status {
            Some(s) if s < 400 => Cell::new(s).fg(Color::Green),
            Some(s) if s < 500 => Cell::new(s).fg(Color::Yellow),
            Some(s) => Cell::new(s).fg(Color::Red),
            None => Cell::new("-").fg(Color::DarkGrey),
        };
        table.add_row(vec![
            Cell::new(entry.timestamp.format("%Y-%m-%d %H:%M:%S").to_string()),
            Cell::new(&entry.decision).fg(decision_color),
            Cell::new(entry.service),
            Cell::new(entry.method).add_attribute(Attribute::Bold),
            Cell::new(entry.path),
            status_cell,
            Cell::new(entry.token_id.as_deref().unwrap_or("-")),
            Cell::new(format!("{}ms", entry.latency_ms)),
        ]);
    }
    println!("{table}");
    Ok(())
}

fn current_release_target() -> Result<(&'static str, &'static str)> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok(("aarch64-apple-darwin", "tar.gz")),
        ("macos", "x86_64") => Ok(("x86_64-apple-darwin", "tar.gz")),
        ("linux", "x86_64") => Ok(("x86_64-unknown-linux-gnu", "tar.gz")),
        ("linux", "aarch64") => Ok(("aarch64-unknown-linux-gnu", "tar.gz")),
        ("windows", "x86_64") => Ok(("x86_64-pc-windows-msvc", "zip")),
        (os, arch) => bail!("self-update is not supported on {os}/{arch}"),
    }
}

async fn cmd_update(args: UpdateArgs, as_json: bool) -> Result<()> {
    use sha2::{Digest, Sha256};

    let current = env!("CARGO_PKG_VERSION");
    let client = reqwest::Client::builder()
        .user_agent(format!("ephtokens/{current}"))
        .build()?;

    let release_body = client
        .get("https://api.github.com/repos/danish17/ephtokens/releases/latest")
        .send()
        .await
        .context("failed checking latest release on GitHub")?
        .error_for_status()
        .context("GitHub Releases API returned an error")?
        .text()
        .await?;
    let release: serde_json::Value = serde_json::from_str(&release_body)?;

    let tag = release
        .get("tag_name")
        .and_then(|v| v.as_str())
        .context("missing tag_name in GitHub release response")?;
    let latest = tag.trim_start_matches('v');

    if latest == current {
        if as_json {
            output::print_json(&json!({
                "current": current,
                "latest": latest,
                "update_available": false,
            }));
        } else {
            println!("{} (v{current})", output::ok_label("Already up to date"));
        }
        return Ok(());
    }

    if args.check {
        if as_json {
            output::print_json(&json!({
                "current": current,
                "latest": latest,
                "update_available": true,
            }));
        } else {
            println!(
                "Update available: v{current} -> {} (run `eph update` to install)",
                output::cyan_label(&format!("v{latest}"))
            );
        }
        return Ok(());
    }

    let (target, ext) = current_release_target()?;
    if ext == "zip" {
        bail!("on Windows, update via `npm i -g ephtokens@latest` or `cargo install ephtokens`");
    }

    let archive_name = format!("ephtokens-{target}.{ext}");
    let base_url = format!("https://github.com/danish17/ephtokens/releases/download/{tag}");

    println!(
        "Downloading {} ({target})...",
        output::cyan_label(&format!("v{latest}"))
    );

    let archive_bytes = client
        .get(format!("{base_url}/{archive_name}"))
        .send()
        .await?
        .error_for_status()
        .with_context(|| format!("failed downloading {archive_name}"))?
        .bytes()
        .await?;

    let checksums_text = client
        .get(format!("{base_url}/checksums.txt"))
        .send()
        .await?
        .error_for_status()
        .context("failed downloading checksums.txt")?
        .text()
        .await?;

    let expected_sha = checksums_text
        .lines()
        .find(|line| line.trim().ends_with(&archive_name))
        .and_then(|line| line.split_whitespace().next())
        .with_context(|| format!("checksum missing for {archive_name}"))?;

    let actual_sha = hex::encode(Sha256::digest(&archive_bytes));
    if !expected_sha.eq_ignore_ascii_case(&actual_sha) {
        bail!("SHA-256 checksum mismatch for {archive_name}");
    }

    let exe_path = std::env::current_exe().context("could not locate current eph binary")?;
    let exe_dir = exe_path
        .parent()
        .context("current executable has no parent directory")?;
    let tmp_dir = std::env::temp_dir().join(format!("eph-update-{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir)?;

    let archive_path = tmp_dir.join(&archive_name);
    std::fs::write(&archive_path, &archive_bytes)?;

    let status = std::process::Command::new("tar")
        .arg("-xzf")
        .arg(&archive_path)
        .arg("-C")
        .arg(&tmp_dir)
        .status()
        .context("failed invoking tar to extract update")?;
    if !status.success() {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        bail!("tar failed extracting {archive_name}");
    }

    let extracted_bin = tmp_dir.join("eph");
    let staged_bin = exe_dir.join(format!(".eph.new.{}", std::process::id()));
    std::fs::copy(&extracted_bin, &staged_bin).with_context(|| {
        format!(
            "failed writing updated binary to {} (try `curl -fsSL https://ephtokens.dev/install.sh | sh`)",
            exe_dir.display()
        )
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged_bin, std::fs::Permissions::from_mode(0o755))?;
    }

    std::fs::rename(&staged_bin, &exe_path)?;
    let _ = std::fs::remove_dir_all(&tmp_dir);

    if as_json {
        output::print_json(&json!({
            "updated": true,
            "previous": current,
            "current": latest,
            "path": exe_path,
        }));
    } else {
        println!(
            "{} eph v{current} -> {} ({})",
            output::ok_label("Updated"),
            output::cyan_label(&format!("v{latest}")),
            exe_path.display()
        );
    }
    Ok(())
}
