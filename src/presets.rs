use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthType {
    Bearer,
    Header,
    Basic,
}

impl AuthType {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuthType::Bearer => "bearer",
            AuthType::Header => "header",
            AuthType::Basic => "basic",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "bearer" => Some(AuthType::Bearer),
            "header" => Some(AuthType::Header),
            "basic" => Some(AuthType::Basic),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ServicePreset {
    pub name: &'static str,
    pub upstream_url: &'static str,
    pub auth_type: AuthType,
    pub auth_header: &'static str,
    pub env_token_var: &'static str,
    pub env_url_var: &'static str,
}

pub const PRESETS: &[ServicePreset] = &[
    ServicePreset {
        name: "github",
        upstream_url: "https://api.github.com",
        auth_type: AuthType::Bearer,
        auth_header: "Authorization",
        env_token_var: "GITHUB_TOKEN",
        env_url_var: "GITHUB_API_URL",
    },
    ServicePreset {
        name: "stripe",
        upstream_url: "https://api.stripe.com",
        auth_type: AuthType::Bearer,
        auth_header: "Authorization",
        env_token_var: "STRIPE_API_KEY",
        env_url_var: "STRIPE_API_BASE",
    },
    ServicePreset {
        name: "openai",
        upstream_url: "https://api.openai.com",
        auth_type: AuthType::Bearer,
        auth_header: "Authorization",
        env_token_var: "OPENAI_API_KEY",
        env_url_var: "OPENAI_BASE_URL",
    },
    ServicePreset {
        name: "anthropic",
        upstream_url: "https://api.anthropic.com",
        auth_type: AuthType::Header,
        auth_header: "X-API-Key",
        env_token_var: "ANTHROPIC_API_KEY",
        env_url_var: "ANTHROPIC_BASE_URL",
    },
    ServicePreset {
        name: "linear",
        upstream_url: "https://api.linear.app",
        auth_type: AuthType::Bearer,
        auth_header: "Authorization",
        env_token_var: "LINEAR_API_KEY",
        env_url_var: "LINEAR_API_URL",
    },
    ServicePreset {
        name: "slack",
        upstream_url: "https://slack.com/api",
        auth_type: AuthType::Bearer,
        auth_header: "Authorization",
        env_token_var: "SLACK_BOT_TOKEN",
        env_url_var: "SLACK_API_URL",
    },
];

pub fn find_preset(name: &str) -> Option<&'static ServicePreset> {
    let lower = name.to_ascii_lowercase();
    PRESETS.iter().find(|p| p.name == lower)
}
