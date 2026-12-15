use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "eph",
    version,
    about = "Local ephemeral token minter & loopback HTTP proxy backed by the OS Keychain"
)]
pub struct Cli {
    /// Emit machine-readable JSON output
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Interactive setup wizard: choose proxy mode and configure service presets
    Setup,
    /// Manage upstream services and OS Keychain secrets
    Service {
        #[command(subcommand)]
        action: ServiceCommands,
    },
    /// Mint a short-lived, scoped ephemeral token
    Mint(MintArgs),
    /// List active, expired, and revoked ephemeral tokens
    #[command(alias = "list")]
    Tokens(TokensArgs),
    /// Revoke ephemeral tokens immediately
    Revoke(RevokeArgs),
    /// Start or manage the local loopback HTTP proxy on 127.0.0.1
    Proxy(ProxyArgs),
    /// Wrap a command with ephemeral token(s), an in-process proxy, and auto-revocation on exit
    Run(RunArgs),
    /// Inspect recent proxied request audit logs
    Logs(LogsArgs),
    /// Generate shell completion scripts
    Completions {
        /// Target shell (bash, zsh, fish, powershell, elvish)
        shell: clap_complete::Shell,
    },
    /// Update eph to the latest GitHub Release (verifies SHA-256 checksum)
    Update(UpdateArgs),
    /// Uninstall eph and optionally remove local config, logs, and OS Keychain secrets
    Uninstall(UninstallArgs),
}

#[derive(Debug, Subcommand)]
pub enum ServiceCommands {
    /// Register a service and store its real secret in the OS Keychain
    Add(ServiceAddArgs),
    /// List registered services and whether a secret exists in the OS Keychain
    List,
    /// Remove a service and delete its secret from the OS Keychain
    Remove {
        /// Service name to remove
        name: String,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum AuthSchemeArg {
    Bearer,
    Header,
    Basic,
}

#[derive(Debug, Args)]
pub struct ServiceAddArgs {
    /// Service name (e.g. github, openai, custom-api); interactive if omitted in a TTY
    pub name: Option<String>,
    /// Human-readable display name (e.g. "Work GitHub")
    #[arg(long = "display-name")]
    pub display_name: Option<String>,
    /// Optional description of this vault entry
    #[arg(long, alias = "desc")]
    pub description: Option<String>,
    /// Comma-separated tags (e.g. "work,prod")
    #[arg(long)]
    pub tags: Option<String>,
    /// Upstream base URL (e.g. https://api.github.com)
    #[arg(long)]
    pub url: Option<String>,
    /// Authentication scheme for upstream requests
    #[arg(long, value_enum)]
    pub auth: Option<AuthSchemeArg>,
    /// Custom header name when --auth=header (default: Authorization or X-API-Key)
    #[arg(long)]
    pub header: Option<String>,
    /// Default token env var name injected by `eph run`
    #[arg(long = "token-env")]
    pub token_env: Option<String>,
    /// Default base-URL env var name injected by `eph run`
    #[arg(long = "url-env")]
    pub url_env: Option<String>,
    /// Built-in service preset (github, stripe, openai, anthropic, linear, slack)
    #[arg(long)]
    pub preset: Option<String>,
    /// Read the secret value from stdin instead of an interactive prompt
    #[arg(long = "secret-stdin")]
    pub secret_stdin: bool,
}

#[derive(Debug, Args)]
pub struct MintArgs {
    /// Registered service name
    pub service: String,
    /// Token lifetime (e.g. 30s, 15m, 2h, 1d)
    #[arg(long, default_value = "15m")]
    pub ttl: String,
    /// Maximum number of allowed requests before automatic denial
    #[arg(long = "max-requests")]
    pub max_requests: Option<i64>,
    /// Comma-separated scope rules (e.g. "GET:/repos/*,GET:/user")
    #[arg(long)]
    pub allow: Option<String>,
    /// Allow all methods and paths (*:/**)
    #[arg(long = "allow-all")]
    pub allow_all: bool,
    /// Optional human-readable label for auditability
    #[arg(long)]
    pub label: Option<String>,
    /// Proxy port shown in the printed local URL
    #[arg(long, default_value_t = 8787)]
    pub port: u16,
}

#[derive(Debug, Args)]
pub struct TokensArgs {
    /// Filter by service name
    #[arg(long)]
    pub service: Option<String>,
}

#[derive(Debug, Args)]
pub struct RevokeArgs {
    /// Token ID to revoke (e.g. tok_8f3a1c2b)
    pub token_id: Option<String>,
    /// Revoke all active tokens
    #[arg(long)]
    pub all: bool,
    /// Revoke all active tokens for a specific service
    #[arg(long)]
    pub service: Option<String>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ModeArg {
    Loopback,
    HttpsProxy,
}

#[derive(Debug, Subcommand)]
pub enum ProxyCommands {
    /// Start the loopback proxy in the background (writes proxy.pid & proxy.log)
    Start(ProxyStartArgs),
    /// Stop the background loopback proxy
    Stop,
    /// Check whether the background loopback proxy is running
    Status,
}

#[derive(Debug, Args)]
pub struct ProxyStartArgs {
    /// Loopback port to bind on 127.0.0.1
    #[arg(long, default_value_t = 8787)]
    pub port: u16,
    /// Proxy operating mode override (defaults to config.toml)
    #[arg(long, value_enum)]
    pub mode: Option<ModeArg>,
}

#[derive(Debug, Args)]
pub struct ProxyArgs {
    #[command(subcommand)]
    pub action: Option<ProxyCommands>,
    /// Loopback port to bind on 127.0.0.1 (foreground mode)
    #[arg(long, default_value_t = 8787)]
    pub port: u16,
    /// Proxy operating mode override (defaults to config.toml)
    #[arg(long, value_enum)]
    pub mode: Option<ModeArg>,
}

#[derive(Debug, Args)]
pub struct RunArgs {
    /// Primary service name (optional when using --grant)
    pub service: Option<String>,
    /// Repeatable service grant in <service>:<METHOD>:/path form
    #[arg(long = "grant")]
    pub grants: Vec<String>,
    /// Token lifetime (e.g. 30s, 15m, 2h, 1d)
    #[arg(long, default_value = "15m")]
    pub ttl: String,
    /// Maximum requests per minted token
    #[arg(long = "max-requests")]
    pub max_requests: Option<i64>,
    /// Comma-separated scope rules for the positional <service>
    #[arg(long)]
    pub allow: Option<String>,
    /// Allow all methods and paths (*:/**) for the positional <service>
    #[arg(long = "allow-all")]
    pub allow_all: bool,
    /// Loopback proxy port (0 = ephemeral free port)
    #[arg(long, default_value_t = 0)]
    pub port: u16,
    /// Proxy operating mode override (defaults to config.toml)
    #[arg(long, value_enum)]
    pub mode: Option<ModeArg>,
    /// Optional label for minted token(s)
    #[arg(long)]
    pub label: Option<String>,
    /// Command and arguments to execute after `--`
    #[arg(last = true, required = true)]
    pub command: Vec<String>,
}

#[derive(Debug, Args)]
pub struct LogsArgs {
    /// Maximum number of audit log entries to show
    #[arg(long, default_value_t = 20)]
    pub limit: usize,
    /// Filter by service name
    #[arg(long)]
    pub service: Option<String>,
}

#[derive(Debug, Args)]
pub struct UpdateArgs {
    /// Only check if a newer version is available without installing
    #[arg(long)]
    pub check: bool,
}

#[derive(Debug, Args)]
pub struct UninstallArgs {
    /// Skip confirmation prompts
    #[arg(short = 'y', long)]
    pub yes: bool,
    /// Also remove ~/.config/ephtokens (DB, config, CA, logs) and OS Keychain secrets
    #[arg(long)]
    pub purge: bool,
}
