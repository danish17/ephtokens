use chrono::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PolicyError {
    #[error("invalid duration '{0}': expected <number><s|m|h|d>, e.g. 30s, 15m, 2h, 1d")]
    InvalidDuration(String),
    #[error("invalid scope rule '{0}': expected METHOD:/path (e.g. GET:/repos/*)")]
    InvalidScope(String),
    #[error("invalid request path: {0}")]
    InvalidPath(String),
}

pub fn parse_duration(input: &str) -> Result<Duration, PolicyError> {
    let trimmed = input.trim();
    if trimmed.len() < 2 {
        return Err(PolicyError::InvalidDuration(input.to_string()));
    }
    let (num_str, unit) = trimmed.split_at(trimmed.len() - 1);
    let value: i64 = num_str
        .parse()
        .map_err(|_| PolicyError::InvalidDuration(input.to_string()))?;
    if value <= 0 {
        return Err(PolicyError::InvalidDuration(input.to_string()));
    }
    match unit {
        "s" => Ok(Duration::seconds(value)),
        "m" => Ok(Duration::minutes(value)),
        "h" => Ok(Duration::hours(value)),
        "d" => Ok(Duration::days(value)),
        _ => Err(PolicyError::InvalidDuration(input.to_string())),
    }
}

/// Normalize an incoming HTTP path to prevent `.` / `..` / encoded traversal bypasses.
/// Always returns a path starting with `/`.
pub fn normalize_path(raw_path: &str) -> Result<String, PolicyError> {
    if raw_path.contains('\0') || raw_path.contains('\\') {
        return Err(PolicyError::InvalidPath(
            "path contains forbidden characters".to_string(),
        ));
    }

    // Strip any query string if accidentally passed.
    let path_only = raw_path.split('?').next().unwrap_or(raw_path);

    let mut stack: Vec<String> = Vec::new();
    for segment in path_only.split('/') {
        if segment.is_empty() {
            continue;
        }
        // Decode percent-encoded dots/slashes in segment check to catch %2e%2e bypasses.
        let decoded = percent_decode_segment(segment)?;
        if decoded == "." {
            continue;
        }
        if decoded == ".." {
            stack.pop();
            continue;
        }
        if decoded.contains('/') || decoded.contains('\\') || decoded.contains('\0') {
            return Err(PolicyError::InvalidPath(
                "encoded slash or control char in path segment".to_string(),
            ));
        }
        stack.push(segment.to_string());
    }

    if stack.is_empty() {
        Ok("/".to_string())
    } else {
        Ok(format!("/{}", stack.join("/")))
    }
}

fn percent_decode_segment(seg: &str) -> Result<String, PolicyError> {
    let bytes = seg.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(PolicyError::InvalidPath(
                    "malformed percent encoding".to_string(),
                ));
            }
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3])
                .map_err(|_| PolicyError::InvalidPath("invalid utf-8 in path".to_string()))?;
            let byte = u8::from_str_radix(hex, 16).map_err(|_| {
                PolicyError::InvalidPath("invalid hex in percent encoding".to_string())
            })?;
            out.push(byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out)
        .map_err(|_| PolicyError::InvalidPath("non-utf8 percent-decoded segment".to_string()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeRule {
    pub method: String,
    pub path_pattern: String,
}

impl ScopeRule {
    pub fn parse(raw: &str) -> Result<Self, PolicyError> {
        let trimmed = raw.trim();
        let (method, path) = trimmed
            .split_once(':')
            .ok_or_else(|| PolicyError::InvalidScope(raw.to_string()))?;
        let method = method.trim().to_ascii_uppercase();
        if method.is_empty() {
            return Err(PolicyError::InvalidScope(raw.to_string()));
        }
        let path_trim = path.trim();
        if !path_trim.starts_with('/') {
            return Err(PolicyError::InvalidScope(raw.to_string()));
        }
        Ok(Self {
            method,
            path_pattern: path_trim.to_string(),
        })
    }

    pub fn matches(&self, method: &str, normalized_path: &str) -> bool {
        let method_ok = self.method == "*" || self.method.eq_ignore_ascii_case(method);
        method_ok && path_matches(&self.path_pattern, normalized_path)
    }
}

pub fn parse_scope_list(raw: &str) -> Result<(Vec<String>, Vec<String>), PolicyError> {
    let mut methods = Vec::new();
    let mut paths = Vec::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let rule = ScopeRule::parse(trimmed)?;
        methods.push(rule.method);
        paths.push(rule.path_pattern);
    }
    if methods.is_empty() {
        return Err(PolicyError::InvalidScope(raw.to_string()));
    }
    Ok((methods, paths))
}

/// Check if a normalized path matches the stored `(allowed_methods, allowed_paths)` pairs.
/// Pairs are aligned by index when minted from `--allow`, or treated as a cross-product
/// if lengths differ.
pub fn is_request_allowed(
    allowed_methods: &[String],
    allowed_paths: &[String],
    method: &str,
    normalized_path: &str,
) -> bool {
    if allowed_methods.len() == allowed_paths.len() {
        allowed_methods
            .iter()
            .zip(allowed_paths.iter())
            .any(|(m, p)| {
                (m == "*" || m.eq_ignore_ascii_case(method)) && path_matches(p, normalized_path)
            })
    } else {
        let method_ok = allowed_methods
            .iter()
            .any(|m| m == "*" || m.eq_ignore_ascii_case(method));
        let path_ok = allowed_paths
            .iter()
            .any(|p| path_matches(p, normalized_path));
        method_ok && path_ok
    }
}

/// Match a normalized path against a glob pattern:
/// - `/**` matches any path starting with `/`
/// - `/prefix/**` or trailing `/prefix/*` matches `/prefix/...`
/// - Middle `*` segments (e.g. `/repos/*/pulls`) match a single path segment
/// - Exact strings match literally
pub fn path_matches(pattern: &str, path: &str) -> bool {
    if pattern == "/**" || pattern == "*" {
        return path.starts_with('/');
    }
    if let Some(prefix) = pattern.strip_suffix("/**") {
        return path == prefix || path.starts_with(&format!("{prefix}/"));
    }
    if let Some(prefix) = pattern.strip_suffix("/*") {
        return path.starts_with(&format!("{prefix}/"));
    }

    let pat_segs: Vec<&str> = pattern.trim_start_matches('/').split('/').collect();
    let path_segs: Vec<&str> = path.trim_start_matches('/').split('/').collect();

    if pat_segs.len() != path_segs.len() {
        return false;
    }

    pat_segs
        .iter()
        .zip(path_segs.iter())
        .all(|(pat, seg)| glob_segment_match(pat, seg))
}

fn glob_segment_match(pattern: &str, text: &str) -> bool {
    if pattern == "*" {
        return !text.is_empty();
    }
    if !pattern.contains('*') {
        return pattern == text;
    }
    // Simple wildcard matcher within a single segment.
    let parts: Vec<&str> = pattern.split('*').collect();
    let mut rest = text;
    for (idx, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if idx == 0 {
            if !rest.starts_with(part) {
                return false;
            }
            rest = &rest[part.len()..];
        } else if idx == parts.len() - 1 {
            return rest.ends_with(part);
        } else if let Some(pos) = rest.find(part) {
            rest = &rest[pos + part.len()..];
        } else {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_parsing() {
        assert_eq!(parse_duration("30s").unwrap(), Duration::seconds(30));
        assert_eq!(parse_duration("15m").unwrap(), Duration::minutes(15));
        assert_eq!(parse_duration("2h").unwrap(), Duration::hours(2));
        assert_eq!(parse_duration("1d").unwrap(), Duration::days(1));
        assert!(parse_duration("0m").is_err());
        assert!(parse_duration("15x").is_err());
        assert!(parse_duration("m").is_err());
    }

    #[test]
    fn path_traversal_normalization() {
        assert_eq!(
            normalize_path("/repos/a/../../orgs/secret").unwrap(),
            "/orgs/secret"
        );
        assert_eq!(
            normalize_path("/repos/a/%2e%2e/%2e%2e/orgs/secret").unwrap(),
            "/orgs/secret"
        );
        assert_eq!(
            normalize_path("/repos/./owner//repo").unwrap(),
            "/repos/owner/repo"
        );
        assert_eq!(normalize_path("/../../etc/passwd").unwrap(), "/etc/passwd");
        assert!(normalize_path("/repos/foo%2fbar").is_err());
    }

    #[test]
    fn scope_matching_and_traversal_block() {
        let (methods, paths) = parse_scope_list("GET:/repos/*,GET:/user").unwrap();
        let normalized_good = normalize_path("/repos/octocat/hello-world").unwrap();
        assert!(is_request_allowed(
            &methods,
            &paths,
            "GET",
            &normalized_good
        ));
        assert!(!is_request_allowed(
            &methods,
            &paths,
            "DELETE",
            &normalized_good
        ));

        let normalized_traversal = normalize_path("/repos/a/../../orgs/secret").unwrap();
        assert!(!is_request_allowed(
            &methods,
            &paths,
            "GET",
            &normalized_traversal
        ));

        let normalized_user = normalize_path("/user").unwrap();
        assert!(is_request_allowed(
            &methods,
            &paths,
            "GET",
            &normalized_user
        ));
    }

    #[test]
    fn single_segment_wildcard() {
        assert!(path_matches("/repos/*/pulls", "/repos/foo/pulls"));
        assert!(!path_matches("/repos/*/pulls", "/repos/foo/bar/pulls"));
        assert!(path_matches("/**", "/anything/at/all"));
    }
}
