//! Application configuration read from environment variables.

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, anyhow};

use crate::modules::gifts::domain::GiftWeights;
use crate::modules::places::domain::Weights;

const DEFAULT_BIND_ADDR: &str = "0.0.0.0:8080";
/// Default request timeout (P9).
const DEFAULT_REQUEST_TIMEOUT_SECS: u64 = 15;
/// Default wait for the first (`auth`) message of a date plan WebSocket (P42).
const DEFAULT_WS_AUTH_TIMEOUT_SECS: u64 = 5;
/// How often the server pings an open date plan WebSocket (P42).
const WS_PING_PERIOD: Duration = Duration::from_secs(30);
/// Default access-token lifetime: 15 minutes (P3).
const DEFAULT_ACCESS_TOKEN_TTL_SECS: i64 = 900;
/// Shortest accepted `JWT_SECRET`, in bytes (the HS256 key size).
use crate::modules::auth::application::services::jwt::MIN_SECRET_BYTES as MIN_JWT_SECRET_BYTES;
/// Shortest accepted `KEYWORD_USER_SECRET`, in bytes (P15).
const MIN_KEYWORD_USER_SECRET_BYTES: usize = 32;
/// Marker of the placeholder secrets in `.env.example`; such a secret is
/// public, so it is refused outside plain-HTTP development.
const PLACEHOLDER_SECRET_MARKER: &str = "change-me";
/// Upper bound for the access token lifetime (one day), so `iat + ttl` cannot overflow.
const MAX_ACCESS_TOKEN_TTL_SECS: i64 = 86_400;
/// Default refresh-token lifetime: 30 days (P3).
const DEFAULT_REFRESH_TOKEN_TTL_DAYS: i64 = 30;
/// Upper bound for the refresh-token lifetime (one year), so
/// `chrono::Duration::days` and `now + ttl` cannot overflow.
const MAX_REFRESH_TOKEN_TTL_DAYS: i64 = 365;
/// Default SMTP server: Mailpit on the same machine (P6).
const DEFAULT_SMTP_HOST: &str = "localhost";
const DEFAULT_SMTP_PORT: u16 = 1025;
const DEFAULT_SMTP_FROM: &str = "dateNaow <no-reply@datenaow.local>";
/// Default password-reset link lifetime: 30 minutes (P6).
const DEFAULT_RESET_TOKEN_TTL_MINS: i64 = 30;
/// Upper bound for the reset link lifetime (one day).
const MAX_RESET_TOKEN_TTL_MINS: i64 = 1_440;
/// Default directory of uploaded files (P39); `/app/uploads` in Docker.
const DEFAULT_UPLOAD_DIR: &str = "./uploads";
/// Largest accepted place suggestion weight (P44); the smallest is 0.
const MAX_PLACE_WEIGHT: f64 = 100.0;
/// Upper bound of each gift selection weight (P54).
const MAX_GIFT_WEIGHT: i32 = 100;

/// How the connection to the SMTP server is protected (P74).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpTls {
    /// Plain SMTP: Mailpit in development only.
    None,
    /// STARTTLS, required: no fallback to plain text. Usually port 587.
    StartTls,
    /// TLS from the first byte. Usually port 465.
    Implicit,
}

/// Sign-in for the SMTP server. `Debug` hides both values: some providers
/// use the same secret token as username and password.
#[derive(Clone)]
pub struct SmtpCredentials {
    pub username: String,
    pub password: String,
}

impl fmt::Debug for SmtpCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpCredentials")
            .field("username", &"***")
            .field("password", &"***")
            .finish()
    }
}

/// Runtime configuration. `Debug` is written by hand so secrets never reach logs.
#[derive(Clone)]
pub struct Config {
    /// PostgreSQL connection string. Contains the database password.
    pub database_url: String,
    pub bind_addr: SocketAddr,
    /// Public address of the web app, used to build links in emails. Must
    /// be an `http://` or `https://` URL: its origin is the only `Origin`
    /// accepted by the date plan WebSocket (P42).
    pub app_base_url: String,
    /// Requests running longer than this are answered with 408 (P9).
    pub request_timeout: Duration,
    /// How long a new date plan WebSocket may stay silent before its first
    /// (`auth`) message; then it is closed with `4408` (P42). From
    /// `WS_AUTH_TIMEOUT_SECS`, default 5 seconds. A `Duration` so tests can
    /// use milliseconds.
    pub ws_auth_timeout: Duration,
    /// How often the server pings an open date plan WebSocket; a client
    /// that sends nothing (not even a pong) for two pings in a row is
    /// dropped. Always 30 seconds (P42), not read from the environment: a
    /// field only so tests can shorten it. Must not be zero.
    pub ws_ping_period: Duration,
    /// HS256 signing secret for access tokens, at least 32 bytes.
    pub jwt_secret: String,
    /// Access-token lifetime in seconds (P3).
    pub access_token_ttl_secs: i64,
    /// Refresh-token lifetime in days, counted from each sign-in or refresh (P3).
    pub refresh_token_ttl_days: i64,
    /// Argon2id memory cost in KiB (P4).
    pub argon2_memory_kib: u32,
    /// Argon2id number of passes (P4).
    pub argon2_iterations: u32,
    /// Argon2id degree of parallelism (P4).
    pub argon2_parallelism: u32,
    /// Adds `Secure` to the refresh cookie (P3). Default `true`.
    pub cookie_secure: bool,
    /// Read the client address from `X-Forwarded-For` (P5). Turn on only
    /// behind a reverse proxy that sets it. Default `false`.
    pub trust_proxy: bool,
    /// SMTP server for the password-reset email. Default `localhost`.
    pub smtp_host: String,
    /// Default 1025 (Mailpit). Set it explicitly when `smtp_tls` is not `None`.
    pub smtp_port: u16,
    /// From `SMTP_TLS`: `none` (default), `starttls` or `implicit`. `none` is
    /// refused when `cookie_secure` is on: the email holds a reset link.
    pub smtp_tls: SmtpTls,
    /// From `SMTP_USERNAME` and `SMTP_PASSWORD`, both or neither. Never set
    /// together with `SmtpTls::None`.
    pub smtp_credentials: Option<SmtpCredentials>,
    /// Sender mailbox. Default `dateNaow <no-reply@datenaow.local>`.
    pub smtp_from: String,
    /// Password-reset link lifetime in minutes (P6). Default 30.
    pub reset_token_ttl_mins: i64,
    /// Key of the per-phrase user hash in the unrecognised-phrase list (P15),
    /// at least 32 bytes. Rotating it requires
    /// `TRUNCATE unrecognized_keywords CASCADE` in the same deploy; otherwise
    /// old and new keys add up and one person counts twice.
    pub keyword_user_secret: String,
    /// Directory of uploaded files (P39). Place photos live in its `places`
    /// subdirectory, created on the first upload. Default `./uploads`.
    pub upload_dir: PathBuf,
    /// Weights of the place suggestion score (P34, P44), each 0-100, from
    /// `PLACE_WEIGHT_RATING`, `PLACE_WEIGHT_TAGS`, `PLACE_WEIGHT_DISTANCE`,
    /// `PLACE_WEIGHT_PRICE` and `PLACE_WEIGHT_DISLIKE`. Default
    /// `Weights::default()` (4/3/2/1/3).
    pub place_weights: Weights,
    /// Points of each gift selection criterion (spec §7.4, P54), each a
    /// whole number 0-100, from `GIFT_WEIGHT_VERY_WANTED`,
    /// `GIFT_WEIGHT_TAG`, `GIFT_WEIGHT_OCCASION`, `GIFT_WEIGHT_PRICE_FIT`
    /// and `GIFT_WEIGHT_REPEAT` (subtracted). Default
    /// `GiftWeights::default()` (3/2/1/1/3).
    pub gift_weights: GiftWeights,
}

impl Config {
    /// Reads the configuration from the process environment.
    pub fn from_env() -> anyhow::Result<Self> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Reads the configuration through `lookup`, so it can be tested without
    /// touching the process environment.
    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> anyhow::Result<Self> {
        let required = |key: &str| {
            lookup(key)
                .filter(|value| !value.trim().is_empty())
                .ok_or_else(|| anyhow!("environment variable {key} must be set"))
        };

        let database_url = required("DATABASE_URL")?;
        let app_base_url = required("APP_BASE_URL")?;
        if web_origin(&app_base_url).is_none() {
            return Err(anyhow!(
                "APP_BASE_URL must be an http:// or https:// URL such as http://localhost:5173"
            ));
        }
        let bind_addr = lookup("BIND_ADDR")
            .unwrap_or_else(|| DEFAULT_BIND_ADDR.to_owned())
            .parse::<SocketAddr>()
            .context("BIND_ADDR must be a socket address such as 0.0.0.0:8080")?;
        let positive = |key: &str, default: u64| {
            optional_number(&lookup, key, default, |n: &u64| *n > 0)
                .ok_or_else(|| anyhow!("{key} must be a positive whole number"))
        };
        let request_timeout_secs = positive("REQUEST_TIMEOUT_SECS", DEFAULT_REQUEST_TIMEOUT_SECS)?;
        let ws_auth_timeout_secs = positive("WS_AUTH_TIMEOUT_SECS", DEFAULT_WS_AUTH_TIMEOUT_SECS)?;

        let jwt_secret = required("JWT_SECRET")?;
        if jwt_secret.len() < MIN_JWT_SECRET_BYTES {
            return Err(anyhow!(
                "JWT_SECRET must be at least {MIN_JWT_SECRET_BYTES} bytes long"
            ));
        }
        let keyword_user_secret = required("KEYWORD_USER_SECRET")?;
        if keyword_user_secret.len() < MIN_KEYWORD_USER_SECRET_BYTES {
            return Err(anyhow!(
                "KEYWORD_USER_SECRET must be at least {MIN_KEYWORD_USER_SECRET_BYTES} bytes long"
            ));
        }
        let access_token_ttl_secs = optional_number(
            &lookup,
            "ACCESS_TOKEN_TTL_SECS",
            DEFAULT_ACCESS_TOKEN_TTL_SECS,
            |n: &i64| (1..=MAX_ACCESS_TOKEN_TTL_SECS).contains(n),
        )
        .ok_or_else(|| {
            anyhow!(
                "ACCESS_TOKEN_TTL_SECS must be a whole number from 1 to {MAX_ACCESS_TOKEN_TTL_SECS}"
            )
        })?;
        let refresh_token_ttl_days = optional_number(
            &lookup,
            "REFRESH_TOKEN_TTL_DAYS",
            DEFAULT_REFRESH_TOKEN_TTL_DAYS,
            |n: &i64| (1..=MAX_REFRESH_TOKEN_TTL_DAYS).contains(n),
        )
        .ok_or_else(|| {
            anyhow!(
                "REFRESH_TOKEN_TTL_DAYS must be a whole number from 1 to {MAX_REFRESH_TOKEN_TTL_DAYS}"
            )
        })?;
        let argon2_number = |key: &str, default: u32| {
            optional_number(&lookup, key, default, |_: &u32| true)
                .ok_or_else(|| anyhow!("{key} must be a whole number"))
        };
        let flag = |key: &str, default: bool| {
            optional_bool(&lookup, key, default)
                .ok_or_else(|| anyhow!("{key} must be true or false"))
        };

        // `COOKIE_SECURE=false` is only for plain-HTTP development, so any
        // other configuration must not run with the committed dev secret.
        let cookie_secure = flag("COOKIE_SECURE", true)?;
        if cookie_secure {
            for (key, secret) in [
                ("JWT_SECRET", &jwt_secret),
                ("KEYWORD_USER_SECRET", &keyword_user_secret),
            ] {
                if secret
                    .to_ascii_lowercase()
                    .contains(PLACEHOLDER_SECRET_MARKER)
                {
                    return Err(anyhow!(
                        "{key} is the development placeholder from .env.example; \
                         set a long random secret (COOKIE_SECURE=false is for local development only)"
                    ));
                }
            }
        }

        let (smtp_tls, smtp_credentials) = smtp_security(&lookup, cookie_secure)?;

        let config = Self {
            database_url,
            bind_addr,
            app_base_url,
            request_timeout: Duration::from_secs(request_timeout_secs),
            ws_auth_timeout: Duration::from_secs(ws_auth_timeout_secs),
            ws_ping_period: WS_PING_PERIOD,
            jwt_secret,
            access_token_ttl_secs,
            refresh_token_ttl_days,
            argon2_memory_kib: argon2_number("ARGON2_MEMORY_KIB", argon2::Params::DEFAULT_M_COST)?,
            argon2_iterations: argon2_number("ARGON2_ITERATIONS", argon2::Params::DEFAULT_T_COST)?,
            argon2_parallelism: argon2_number(
                "ARGON2_PARALLELISM",
                argon2::Params::DEFAULT_P_COST,
            )?,
            cookie_secure,
            trust_proxy: flag("TRUST_PROXY", false)?,
            smtp_host: optional_text(&lookup, "SMTP_HOST", DEFAULT_SMTP_HOST),
            smtp_port: optional_number(&lookup, "SMTP_PORT", DEFAULT_SMTP_PORT, |n: &u16| *n > 0)
                .ok_or_else(|| anyhow!("SMTP_PORT must be a port number from 1 to 65535"))?,
            smtp_tls,
            smtp_credentials,
            smtp_from: optional_text(&lookup, "SMTP_FROM", DEFAULT_SMTP_FROM),
            reset_token_ttl_mins: optional_number(
                &lookup,
                "RESET_TOKEN_TTL_MINS",
                DEFAULT_RESET_TOKEN_TTL_MINS,
                |n: &i64| (1..=MAX_RESET_TOKEN_TTL_MINS).contains(n),
            )
            .ok_or_else(|| {
                anyhow!(
                    "RESET_TOKEN_TTL_MINS must be a whole number from 1 to {MAX_RESET_TOKEN_TTL_MINS}"
                )
            })?,
            keyword_user_secret,
            upload_dir: PathBuf::from(optional_text(&lookup, "UPLOAD_DIR", DEFAULT_UPLOAD_DIR)),
            place_weights: place_weights(&lookup)?,
            gift_weights: gift_weights(&lookup)?,
        };
        // Reject parameters Argon2 would refuse now, not at the first sign-up.
        config.argon2_params()?;
        Ok(config)
    }

    /// The origin (`scheme://host[:port]`) of `app_base_url`, as a browser
    /// sends it in the `Origin` header. `None` if `app_base_url` is not an
    /// http(s) URL, which `from_env` refuses.
    pub fn app_origin(&self) -> Option<String> {
        web_origin(&self.app_base_url)
    }

    /// The Argon2id parameters built from `argon2_*`.
    pub fn argon2_params(&self) -> anyhow::Result<argon2::Params> {
        argon2::Params::new(
            self.argon2_memory_kib,
            self.argon2_iterations,
            self.argon2_parallelism,
            None,
        )
        .map_err(|e| {
            anyhow!("ARGON2_MEMORY_KIB, ARGON2_ITERATIONS and ARGON2_PARALLELISM are invalid: {e}")
        })
    }
}

/// The origin of an `http://` or `https://` URL, serialised the way browsers
/// send it in `Origin` (RFC 6454): lowercase scheme and host, the port only
/// when it is not the scheme's default, no path. `None` for anything else,
/// including user info (`user@host`) and an empty or invalid port.
fn web_origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let default_port = match scheme.as_str() {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty()
        || authority.contains('@')
        || authority
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    // An IPv6 host is bracketed: `[::1]:8080`.
    let (host, port) = match authority.strip_prefix('[') {
        Some(bracketed) => {
            let (address, after) = bracketed.split_once(']')?;
            let port = match after {
                "" => None,
                _ => Some(after.strip_prefix(':')?),
            };
            (format!("[{address}]"), port)
        }
        None => match authority.split_once(':') {
            Some((host, port)) => (host.to_owned(), Some(port)),
            None => (authority.to_owned(), None),
        },
    };
    if host.is_empty() || host == "[]" {
        return None;
    }
    let port = match port {
        None => None,
        Some(port) => Some(port.parse::<u16>().ok().filter(|p| *p > 0)?),
    };
    let host = host.to_ascii_lowercase();
    Some(match port {
        Some(port) if port != default_port => format!("{scheme}://{host}:{port}"),
        _ => format!("{scheme}://{host}"),
    })
}

/// Parses an optional numeric variable. A missing or blank value gives
/// `default`; `None` means the value is present but unparsable or not `valid`.
fn optional_number<T: std::str::FromStr>(
    lookup: &impl Fn(&str) -> Option<String>,
    key: &str,
    default: T,
    valid: impl Fn(&T) -> bool,
) -> Option<T> {
    match lookup(key).filter(|value| !value.trim().is_empty()) {
        Some(value) => value.trim().parse::<T>().ok().filter(|n| valid(n)),
        None => Some(default),
    }
}

/// The place suggestion weights: each `PLACE_WEIGHT_*` variable is optional
/// and must be a finite number from 0 to 100 when set.
fn place_weights(lookup: &impl Fn(&str) -> Option<String>) -> anyhow::Result<Weights> {
    let defaults = Weights::default();
    let weight = |key: &str, default: f64| {
        optional_number(lookup, key, default, |n: &f64| {
            n.is_finite() && (0.0..=MAX_PLACE_WEIGHT).contains(n)
        })
        .ok_or_else(|| anyhow!("{key} must be a number from 0 to {MAX_PLACE_WEIGHT}"))
    };
    Ok(Weights {
        rating: weight("PLACE_WEIGHT_RATING", defaults.rating)?,
        tags: weight("PLACE_WEIGHT_TAGS", defaults.tags)?,
        distance: weight("PLACE_WEIGHT_DISTANCE", defaults.distance)?,
        price: weight("PLACE_WEIGHT_PRICE", defaults.price)?,
        dislike: weight("PLACE_WEIGHT_DISLIKE", defaults.dislike)?,
    })
}

/// The gift selection weights: each `GIFT_WEIGHT_*` variable is optional
/// and must be a whole number from 0 to 100 when set.
fn gift_weights(lookup: &impl Fn(&str) -> Option<String>) -> anyhow::Result<GiftWeights> {
    let defaults = GiftWeights::default();
    let weight = |key: &str, default: i32| {
        optional_number(lookup, key, default, |n: &i32| {
            (0..=MAX_GIFT_WEIGHT).contains(n)
        })
        .ok_or_else(|| anyhow!("{key} must be a whole number from 0 to {MAX_GIFT_WEIGHT}"))
    };
    Ok(GiftWeights {
        very_wanted: weight("GIFT_WEIGHT_VERY_WANTED", defaults.very_wanted)?,
        tag: weight("GIFT_WEIGHT_TAG", defaults.tag)?,
        occasion: weight("GIFT_WEIGHT_OCCASION", defaults.occasion)?,
        price_fit: weight("GIFT_WEIGHT_PRICE_FIT", defaults.price_fit)?,
        repeat: weight("GIFT_WEIGHT_REPEAT", defaults.repeat)?,
    })
}

/// `SMTP_TLS`, `SMTP_USERNAME` and `SMTP_PASSWORD`, refusing every setup that
/// would send the password-reset link or the SMTP password in plain text
/// outside development (P74). Errors never repeat the values.
fn smtp_security(
    lookup: &impl Fn(&str) -> Option<String>,
    cookie_secure: bool,
) -> anyhow::Result<(SmtpTls, Option<SmtpCredentials>)> {
    let tls = match optional_text(lookup, "SMTP_TLS", "none")
        .to_ascii_lowercase()
        .as_str()
    {
        "none" => SmtpTls::None,
        "starttls" => SmtpTls::StartTls,
        "implicit" => SmtpTls::Implicit,
        _ => return Err(anyhow!("SMTP_TLS must be none, starttls or implicit")),
    };

    let set = |key: &str| lookup(key).filter(|value| !value.trim().is_empty());
    let credentials = match (set("SMTP_USERNAME"), set("SMTP_PASSWORD")) {
        (None, None) => None,
        (Some(username), Some(password)) => Some(SmtpCredentials {
            username: username.trim().to_owned(),
            password,
        }),
        (Some(_), None) => {
            return Err(anyhow!(
                "SMTP_USERNAME is set, so SMTP_PASSWORD must be too"
            ));
        }
        (None, Some(_)) => {
            return Err(anyhow!(
                "SMTP_PASSWORD is set, so SMTP_USERNAME must be too"
            ));
        }
    };

    if tls == SmtpTls::None {
        if credentials.is_some() {
            return Err(anyhow!(
                "SMTP_USERNAME and SMTP_PASSWORD need SMTP_TLS=starttls or implicit: \
                 they must not be sent in plain text"
            ));
        }
        if cookie_secure {
            return Err(anyhow!(
                "SMTP_TLS must be starttls or implicit: password-reset links must not be \
                 emailed in plain text (COOKIE_SECURE=false is for local development only)"
            ));
        }
    } else if !lookup("SMTP_HOST").is_none_or(|host| is_host_name(host.trim())) {
        // Checked here because lettre parses the name only when it connects.
        return Err(anyhow!(
            "SMTP_HOST must be a host name such as smtp.example.com when SMTP_TLS is on, \
             without a scheme or port"
        ));
    }
    Ok((tls, credentials))
}

/// Whether `host` is a DNS host name, which a TLS certificate can be checked
/// against. IP addresses are refused.
fn is_host_name(host: &str) -> bool {
    let valid_label = |label: &str| {
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    // A numeric last label means an IPv4 address.
    let numeric_end = host
        .rsplit('.')
        .next()
        .is_some_and(|label| label.bytes().all(|b| b.is_ascii_digit()));
    host.len() <= 253 && !numeric_end && host.split('.').all(valid_label)
}

/// An optional text variable, trimmed; a missing or blank value gives `default`.
fn optional_text(lookup: &impl Fn(&str) -> Option<String>, key: &str, default: &str) -> String {
    lookup(key)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_owned())
}

/// Parses an optional boolean variable (`true`/`false`, `1`/`0`, any case).
/// A missing or blank value gives `default`; `None` means it is unparsable.
fn optional_bool(
    lookup: &impl Fn(&str) -> Option<String>,
    key: &str,
    default: bool,
) -> Option<bool> {
    match lookup(key).filter(|value| !value.trim().is_empty()) {
        Some(value) => match value.trim().to_ascii_lowercase().as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        },
        None => Some(default),
    }
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &"***")
            .field("bind_addr", &self.bind_addr)
            .field("app_base_url", &self.app_base_url)
            .field("request_timeout", &self.request_timeout)
            .field("ws_auth_timeout", &self.ws_auth_timeout)
            .field("ws_ping_period", &self.ws_ping_period)
            .field("jwt_secret", &"***")
            .field("access_token_ttl_secs", &self.access_token_ttl_secs)
            .field("refresh_token_ttl_days", &self.refresh_token_ttl_days)
            .field("argon2_memory_kib", &self.argon2_memory_kib)
            .field("argon2_iterations", &self.argon2_iterations)
            .field("argon2_parallelism", &self.argon2_parallelism)
            .field("cookie_secure", &self.cookie_secure)
            .field("trust_proxy", &self.trust_proxy)
            .field("smtp_host", &self.smtp_host)
            .field("smtp_port", &self.smtp_port)
            .field("smtp_tls", &self.smtp_tls)
            .field("smtp_credentials", &self.smtp_credentials)
            .field("smtp_from", &self.smtp_from)
            .field("reset_token_ttl_mins", &self.reset_token_ttl_mins)
            .field("keyword_user_secret", &"***")
            .field("upload_dir", &self.upload_dir)
            .field("place_weights", &self.place_weights)
            .field("gift_weights", &self.gift_weights)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    const TEST_SECRET: &str = "test-jwt-secret-that-is-at-least-32-bytes";
    const TEST_KEYWORD_SECRET: &str = "test-keyword-user-secret-at-least-32-bytes";

    /// A lookup over `pairs`, with `JWT_SECRET`, `KEYWORD_USER_SECRET` and
    /// `SMTP_TLS` (needed because `COOKIE_SECURE` defaults to true) set unless
    /// `pairs` sets them.
    fn lookup_from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let mut map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        map.entry("JWT_SECRET".to_owned())
            .or_insert_with(|| TEST_SECRET.to_owned());
        map.entry("KEYWORD_USER_SECRET".to_owned())
            .or_insert_with(|| TEST_KEYWORD_SECRET.to_owned());
        map.entry("SMTP_TLS".to_owned())
            .or_insert_with(|| "starttls".to_owned());
        move |key| map.get(key).cloned()
    }

    /// The two required variables besides `JWT_SECRET`, plus `extra`.
    fn minimal_with(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
        let mut pairs = vec![
            ("DATABASE_URL", "postgres://localhost/db"),
            ("APP_BASE_URL", "http://localhost:5173"),
        ];
        pairs.extend_from_slice(extra);
        pairs
    }

    #[test]
    fn auth_settings_default() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[]))).unwrap();
        assert_eq!(config.jwt_secret, TEST_SECRET);
        assert_eq!(config.access_token_ttl_secs, 900);
        assert_eq!(config.refresh_token_ttl_days, 30);
        assert_eq!(config.argon2_memory_kib, argon2::Params::DEFAULT_M_COST);
        assert_eq!(config.argon2_iterations, argon2::Params::DEFAULT_T_COST);
        assert_eq!(config.argon2_parallelism, argon2::Params::DEFAULT_P_COST);
        let params = config.argon2_params().unwrap();
        assert_eq!(params.m_cost(), argon2::Params::DEFAULT_M_COST);
    }

    #[test]
    fn reads_auth_settings() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[
            ("ACCESS_TOKEN_TTL_SECS", "600"),
            ("REFRESH_TOKEN_TTL_DAYS", "14"),
            ("ARGON2_MEMORY_KIB", "65536"),
            ("ARGON2_ITERATIONS", "3"),
            ("ARGON2_PARALLELISM", "2"),
        ])))
        .unwrap();
        assert_eq!(config.access_token_ttl_secs, 600);
        assert_eq!(config.refresh_token_ttl_days, 14);
        assert_eq!(config.argon2_memory_kib, 65536);
        assert_eq!(config.argon2_iterations, 3);
        assert_eq!(config.argon2_parallelism, 2);
    }

    #[test]
    fn cookie_secure_and_trust_proxy_default_to_safe_values() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[]))).unwrap();
        assert!(config.cookie_secure);
        assert!(!config.trust_proxy);
    }

    #[test]
    fn reads_cookie_secure_and_trust_proxy() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[
            ("COOKIE_SECURE", "false"),
            ("TRUST_PROXY", " TRUE "),
        ])))
        .unwrap();
        assert!(!config.cookie_secure);
        assert!(config.trust_proxy);

        let config = Config::from_lookup(lookup_from(&minimal_with(&[
            ("COOKIE_SECURE", "0"),
            ("TRUST_PROXY", "1"),
        ])))
        .unwrap();
        assert!(!config.cookie_secure);
        assert!(config.trust_proxy);
    }

    #[test]
    fn email_settings_default() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[]))).unwrap();
        assert_eq!(config.smtp_host, "localhost");
        assert_eq!(config.smtp_port, 1025);
        assert_eq!(config.smtp_from, "dateNaow <no-reply@datenaow.local>");
        assert_eq!(config.reset_token_ttl_mins, 30);
    }

    #[test]
    fn reads_email_settings() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[
            ("SMTP_HOST", " mailpit "),
            ("SMTP_PORT", "2525"),
            ("SMTP_FROM", "Test <t@example.com>"),
            ("RESET_TOKEN_TTL_MINS", "60"),
        ])))
        .unwrap();
        assert_eq!(config.smtp_host, "mailpit");
        assert_eq!(config.smtp_port, 2525);
        assert_eq!(config.smtp_from, "Test <t@example.com>");
        assert_eq!(config.reset_token_ttl_mins, 60);
    }

    #[test]
    fn invalid_email_settings_are_an_error() {
        for (key, value) in [
            ("SMTP_PORT", "0"),
            ("SMTP_PORT", "65536"),
            ("SMTP_PORT", "abc"),
            ("RESET_TOKEN_TTL_MINS", "0"),
            ("RESET_TOKEN_TTL_MINS", "-1"),
            ("RESET_TOKEN_TTL_MINS", "1441"),
        ] {
            let result = Config::from_lookup(lookup_from(&minimal_with(&[(key, value)])));
            assert!(result.is_err(), "{key}={value} should be rejected");
        }
    }

    /// `minimal_with(extra)`, where `SMTP_TLS` is really absent unless
    /// `extra` sets it.
    fn config_with(extra: &[(&'static str, &'static str)]) -> anyhow::Result<Config> {
        let has_tls = extra.iter().any(|(key, _)| *key == "SMTP_TLS");
        let pairs = minimal_with(extra);
        let lookup = lookup_from(&pairs);
        Config::from_lookup(move |key| {
            if key == "SMTP_TLS" && !has_tls {
                return None;
            }
            lookup(key)
        })
    }

    /// `config_with(extra)` for plain-HTTP development.
    fn dev_config(extra: &[(&'static str, &'static str)]) -> anyhow::Result<Config> {
        let mut pairs = vec![("COOKIE_SECURE", "false")];
        pairs.extend_from_slice(extra);
        config_with(&pairs)
    }

    const TEST_SMTP_PASSWORD: &str = "smtp-canary-password";

    #[test]
    fn smtp_is_plain_and_anonymous_by_default_in_development() {
        let config = dev_config(&[]).unwrap();
        assert_eq!(config.smtp_tls, SmtpTls::None);
        assert!(config.smtp_credentials.is_none());

        // Blank values, as in an env file with `SMTP_TLS=`, count as unset.
        let config = dev_config(&[
            ("SMTP_TLS", " "),
            ("SMTP_USERNAME", ""),
            ("SMTP_PASSWORD", " "),
        ])
        .unwrap();
        assert_eq!(config.smtp_tls, SmtpTls::None);
        assert!(config.smtp_credentials.is_none());
    }

    #[test]
    fn reads_smtp_tls_in_any_case() {
        for (value, expected) in [
            ("none", SmtpTls::None),
            ("None", SmtpTls::None),
            ("starttls", SmtpTls::StartTls),
            (" StartTLS ", SmtpTls::StartTls),
            ("implicit", SmtpTls::Implicit),
            ("IMPLICIT", SmtpTls::Implicit),
        ] {
            let config = dev_config(&[("SMTP_TLS", value)]).unwrap();
            assert_eq!(config.smtp_tls, expected, "{value}");
        }
    }

    #[test]
    fn unknown_smtp_tls_is_an_error() {
        for value in ["true", "tls", "ssl", "start_tls", "opportunistic"] {
            let err = dev_config(&[("SMTP_TLS", value)]).unwrap_err();
            assert!(err.to_string().contains("SMTP_TLS"), "{value}: {err}");
        }
    }

    #[test]
    fn reads_smtp_credentials() {
        for tls in ["starttls", "implicit"] {
            let config = dev_config(&[
                ("SMTP_TLS", tls),
                ("SMTP_HOST", "smtp.example.com"),
                ("SMTP_USERNAME", " mailer "),
                ("SMTP_PASSWORD", " pass word "),
            ])
            .unwrap();
            let credentials = config.smtp_credentials.expect("credentials");
            assert_eq!(credentials.username, "mailer");
            // Kept as it is: a password may start or end with a space.
            assert_eq!(credentials.password, " pass word ");
        }
    }

    #[test]
    fn half_of_the_smtp_credentials_is_an_error() {
        for (extra, missing) in [
            (("SMTP_USERNAME", "mailer"), "SMTP_PASSWORD"),
            (("SMTP_PASSWORD", TEST_SMTP_PASSWORD), "SMTP_USERNAME"),
        ] {
            for tls in ["none", "starttls", "implicit"] {
                let err = dev_config(&[("SMTP_TLS", tls), extra]).unwrap_err();
                assert!(err.to_string().contains(missing), "{tls}: {err}");
                assert!(!format!("{err:?}").contains(TEST_SMTP_PASSWORD));
            }
        }
    }

    #[test]
    fn smtp_credentials_without_tls_are_an_error() {
        let credentials = [
            ("SMTP_USERNAME", "mailer"),
            ("SMTP_PASSWORD", TEST_SMTP_PASSWORD),
        ];
        let mut explicit = credentials.to_vec();
        explicit.push(("SMTP_TLS", "none"));
        for extra in [credentials.to_vec(), explicit] {
            let err = dev_config(&extra).unwrap_err();
            assert!(err.to_string().contains("SMTP_TLS"), "{err}");
            assert!(!format!("{err:?}").contains(TEST_SMTP_PASSWORD));
        }
    }

    #[test]
    fn smtp_tls_needs_a_host_name() {
        for tls in ["starttls", "implicit"] {
            for host in [
                "",
                "  ",
                "smtp example.com",
                "smtps://smtp.example.com",
                "smtp.example.com:465",
                "smtp.example.com/",
                "user@smtp.example.com",
                ".example.com",
                "smtp..example.com",
                "-smtp.example.com",
                "smtp-.example.com",
                "smtp.exämple.com",
                "127.0.0.1",
                "::1",
            ] {
                let err = dev_config(&[("SMTP_TLS", tls), ("SMTP_HOST", host)])
                    .expect_err("invalid host name");
                assert!(
                    err.to_string().contains("SMTP_HOST"),
                    "{tls} {host:?}: {err}"
                );
            }
            for host in ["smtp.example.com", " SMTP-1.Example.COM ", "mailpit"] {
                let config = dev_config(&[("SMTP_TLS", tls), ("SMTP_HOST", host)]).unwrap();
                assert_eq!(config.smtp_host, host.trim());
            }
        }
        let long_label = format!("{}.example.com", "a".repeat(64));
        let long_name = ["a".repeat(63).as_str(); 4].join(".");
        assert!(!is_host_name(&long_label));
        assert!(!is_host_name(&long_name));
    }

    #[test]
    fn plain_smtp_host_is_not_checked() {
        // `.env.example` uses an address.
        let config = dev_config(&[("SMTP_HOST", "127.0.0.1")]).unwrap();
        assert_eq!(config.smtp_host, "127.0.0.1");
    }

    #[test]
    fn plain_smtp_is_rejected_when_cookies_are_secure() {
        for secure in [None, Some("true")] {
            // `None`: the variable is absent, the likeliest mistake.
            for tls in [None, Some(""), Some("none")] {
                let mut extra = Vec::new();
                extra.extend(secure.map(|value| ("COOKIE_SECURE", value)));
                extra.extend(tls.map(|value| ("SMTP_TLS", value)));
                let err = config_with(&extra).unwrap_err();
                assert!(err.to_string().contains("SMTP_TLS"), "{err}");
            }
        }
        for tls in ["starttls", "implicit"] {
            let config = Config::from_lookup(lookup_from(&minimal_with(&[
                ("SMTP_TLS", tls),
                ("COOKIE_SECURE", "true"),
            ])));
            assert!(config.is_ok(), "{tls}");
        }
    }

    #[test]
    fn debug_redacts_smtp_credentials() {
        let config = dev_config(&[
            ("SMTP_TLS", "implicit"),
            ("SMTP_USERNAME", "canary-username"),
            ("SMTP_PASSWORD", TEST_SMTP_PASSWORD),
        ])
        .unwrap();
        for debug in [format!("{config:?}"), format!("{config:#?}")] {
            assert!(!debug.contains(TEST_SMTP_PASSWORD));
            assert!(!debug.contains("canary-username"));
            assert!(debug.contains("smtp_tls: Implicit"));
            assert!(debug.contains("password: \"***\""));
        }
    }

    #[test]
    fn invalid_flags_are_an_error() {
        for key in ["COOKIE_SECURE", "TRUST_PROXY"] {
            for value in ["yes", "2", "on"] {
                let result = Config::from_lookup(lookup_from(&minimal_with(&[(key, value)])));
                assert!(result.is_err(), "{key}={value} should be rejected");
            }
        }
    }

    #[test]
    fn upload_dir_defaults_and_can_be_set() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[]))).unwrap();
        assert_eq!(config.upload_dir, PathBuf::from("./uploads"));

        let config = Config::from_lookup(lookup_from(&minimal_with(&[(
            "UPLOAD_DIR",
            " /app/uploads ",
        )])))
        .unwrap();
        assert_eq!(config.upload_dir, PathBuf::from("/app/uploads"));
    }

    #[test]
    fn place_weights_default_to_the_recommendation_defaults() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[]))).unwrap();
        assert_eq!(config.place_weights, Weights::default());
        assert_eq!(
            config.place_weights,
            Weights {
                rating: 4.0,
                tags: 3.0,
                distance: 2.0,
                price: 1.0,
                dislike: 3.0,
            }
        );
    }

    #[test]
    fn reads_place_weights() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[
            ("PLACE_WEIGHT_RATING", "0"),
            ("PLACE_WEIGHT_TAGS", " 2.5 "),
            ("PLACE_WEIGHT_DISTANCE", "100"),
            ("PLACE_WEIGHT_PRICE", "7"),
            ("PLACE_WEIGHT_DISLIKE", ""),
        ])))
        .unwrap();
        assert_eq!(
            config.place_weights,
            Weights {
                rating: 0.0,
                tags: 2.5,
                distance: 100.0,
                price: 7.0,
                dislike: 3.0,
            }
        );
    }

    #[test]
    fn config_rejects_negative_weight() {
        for key in [
            "PLACE_WEIGHT_RATING",
            "PLACE_WEIGHT_TAGS",
            "PLACE_WEIGHT_DISTANCE",
            "PLACE_WEIGHT_PRICE",
            "PLACE_WEIGHT_DISLIKE",
        ] {
            for bad in ["-1", "-0.5", "100.01", "1000", "abc", "NaN", "inf", "-inf"] {
                let err = Config::from_lookup(lookup_from(&minimal_with(&[(key, bad)])))
                    .expect_err("invalid weight");
                assert!(
                    err.to_string().contains(key),
                    "{key}={bad}: error should name the variable, got {err}"
                );
            }
        }
    }

    #[test]
    fn gift_weights_default_to_the_selection_defaults() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[]))).unwrap();
        assert_eq!(config.gift_weights, GiftWeights::default());
        assert_eq!(
            config.gift_weights,
            GiftWeights {
                very_wanted: 3,
                tag: 2,
                occasion: 1,
                price_fit: 1,
                repeat: 3,
            }
        );
    }

    #[test]
    fn reads_gift_weights() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[
            ("GIFT_WEIGHT_VERY_WANTED", "0"),
            ("GIFT_WEIGHT_TAG", " 5 "),
            ("GIFT_WEIGHT_OCCASION", "100"),
            ("GIFT_WEIGHT_PRICE_FIT", "7"),
            ("GIFT_WEIGHT_REPEAT", ""),
        ])))
        .unwrap();
        assert_eq!(
            config.gift_weights,
            GiftWeights {
                very_wanted: 0,
                tag: 5,
                occasion: 100,
                price_fit: 7,
                repeat: 3,
            }
        );
    }

    #[test]
    fn config_rejects_negative_gift_weight() {
        for key in [
            "GIFT_WEIGHT_VERY_WANTED",
            "GIFT_WEIGHT_TAG",
            "GIFT_WEIGHT_OCCASION",
            "GIFT_WEIGHT_PRICE_FIT",
            "GIFT_WEIGHT_REPEAT",
        ] {
            for bad in ["-1", "101", "1.5", "abc", "1e2", "NaN"] {
                let err = Config::from_lookup(lookup_from(&minimal_with(&[(key, bad)])))
                    .expect_err("invalid weight");
                assert!(
                    err.to_string().contains(key),
                    "{key}={bad}: error should name the variable, got {err}"
                );
            }
        }
    }

    #[test]
    fn missing_jwt_secret_is_an_error() {
        let err =
            Config::from_lookup(lookup_from(&minimal_with(&[("JWT_SECRET", "  ")]))).unwrap_err();
        assert!(err.to_string().contains("JWT_SECRET"));
    }

    #[test]
    fn jwt_secret_shorter_than_32_bytes_is_an_error() {
        let short = "a".repeat(31);
        let pairs = [
            ("DATABASE_URL", "postgres://localhost/db"),
            ("APP_BASE_URL", "http://localhost:5173"),
            ("JWT_SECRET", short.as_str()),
        ];
        let err = Config::from_lookup(lookup_from(&pairs)).unwrap_err();
        assert!(err.to_string().contains("JWT_SECRET"));
        assert!(
            !err.to_string().contains(&short),
            "error must not echo the secret"
        );

        let exact = "a".repeat(32);
        let pairs = [
            ("DATABASE_URL", "postgres://localhost/db"),
            ("APP_BASE_URL", "http://localhost:5173"),
            ("JWT_SECRET", exact.as_str()),
        ];
        assert!(Config::from_lookup(lookup_from(&pairs)).is_ok());
    }

    const PLACEHOLDER_SECRET: &str = "dev-only-insecure-jwt-secret-change-me-0123456789";

    #[test]
    fn placeholder_jwt_secret_is_rejected_when_cookies_are_secure() {
        for secure in [None, Some("true")] {
            let mut pairs = minimal_with(&[("JWT_SECRET", PLACEHOLDER_SECRET)]);
            if let Some(value) = secure {
                pairs.push(("COOKIE_SECURE", value));
            }
            let err = Config::from_lookup(lookup_from(&pairs)).unwrap_err();
            assert!(err.to_string().contains("JWT_SECRET"), "{err}");
            assert!(
                !err.to_string().contains(PLACEHOLDER_SECRET),
                "error must not echo the secret"
            );
        }
    }

    #[test]
    fn placeholder_jwt_secret_is_allowed_for_plain_http_development() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[
            ("JWT_SECRET", PLACEHOLDER_SECRET),
            ("COOKIE_SECURE", "false"),
        ])))
        .unwrap();
        assert!(!config.cookie_secure);
        assert_eq!(config.jwt_secret, PLACEHOLDER_SECRET);
    }

    #[test]
    fn missing_keyword_user_secret_is_an_error() {
        let err = Config::from_lookup(lookup_from(&minimal_with(&[("KEYWORD_USER_SECRET", " ")])))
            .unwrap_err();
        assert!(err.to_string().contains("KEYWORD_USER_SECRET"));
    }

    #[test]
    fn keyword_user_secret_shorter_than_32_bytes_is_rejected() {
        let short = "k".repeat(31);
        let pairs = [
            ("DATABASE_URL", "postgres://localhost/db"),
            ("APP_BASE_URL", "http://localhost:5173"),
            ("KEYWORD_USER_SECRET", short.as_str()),
        ];
        let err = Config::from_lookup(lookup_from(&pairs)).unwrap_err();
        assert!(err.to_string().contains("KEYWORD_USER_SECRET"), "{err}");
        assert!(
            !err.to_string().contains(&short),
            "error must not echo the secret"
        );

        let exact = "k".repeat(32);
        let pairs = [
            ("DATABASE_URL", "postgres://localhost/db"),
            ("APP_BASE_URL", "http://localhost:5173"),
            ("KEYWORD_USER_SECRET", exact.as_str()),
        ];
        let config = Config::from_lookup(lookup_from(&pairs)).unwrap();
        assert_eq!(config.keyword_user_secret, exact);
    }

    const PLACEHOLDER_KEYWORD_SECRET: &str =
        "dev-only-insecure-keyword-secret-change-me-0123456789";

    #[test]
    fn placeholder_keyword_user_secret_is_rejected_when_cookies_are_secure() {
        let err = Config::from_lookup(lookup_from(&minimal_with(&[(
            "KEYWORD_USER_SECRET",
            PLACEHOLDER_KEYWORD_SECRET,
        )])))
        .unwrap_err();
        assert!(err.to_string().contains("KEYWORD_USER_SECRET"), "{err}");
        assert!(!err.to_string().contains(PLACEHOLDER_KEYWORD_SECRET));

        let config = Config::from_lookup(lookup_from(&minimal_with(&[
            ("KEYWORD_USER_SECRET", PLACEHOLDER_KEYWORD_SECRET),
            ("COOKIE_SECURE", "false"),
        ])))
        .unwrap();
        assert_eq!(config.keyword_user_secret, PLACEHOLDER_KEYWORD_SECRET);
    }

    #[test]
    fn debug_hides_keyword_user_secret() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[]))).unwrap();
        let debug = format!("{config:?}");
        assert!(!debug.contains(TEST_KEYWORD_SECRET));
        assert!(debug.contains("keyword_user_secret: \"***\""));
    }

    #[test]
    fn invalid_access_token_ttl_is_an_error() {
        for value in ["0", "-5", "abc", "86401", "9223372036854775807"] {
            let result = Config::from_lookup(lookup_from(&minimal_with(&[(
                "ACCESS_TOKEN_TTL_SECS",
                value,
            )])));
            assert!(result.is_err(), "{value} should be rejected");
        }
    }

    #[test]
    fn invalid_refresh_token_ttl_is_an_error() {
        for value in ["0", "-1", "abc", "1.5", "366", "9223372036854775807"] {
            let result = Config::from_lookup(lookup_from(&minimal_with(&[(
                "REFRESH_TOKEN_TTL_DAYS",
                value,
            )])));
            assert!(result.is_err(), "{value} should be rejected");
        }
        let max = Config::from_lookup(lookup_from(&minimal_with(&[(
            "REFRESH_TOKEN_TTL_DAYS",
            "365",
        )])))
        .unwrap();
        assert_eq!(max.refresh_token_ttl_days, 365);
    }

    #[test]
    fn invalid_argon2_params_are_an_error() {
        for (key, value) in [
            ("ARGON2_MEMORY_KIB", "abc"),
            ("ARGON2_MEMORY_KIB", "4"),
            ("ARGON2_ITERATIONS", "0"),
            ("ARGON2_PARALLELISM", "0"),
            ("ARGON2_PARALLELISM", "-1"),
        ] {
            let result = Config::from_lookup(lookup_from(&minimal_with(&[(key, value)])));
            assert!(result.is_err(), "{key}={value} should be rejected");
        }
    }

    #[test]
    fn debug_redacts_jwt_secret() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[]))).unwrap();
        let debug = format!("{config:?}");
        assert!(!debug.contains(TEST_SECRET));
        assert!(debug.contains("jwt_secret: \"***\""));
    }

    #[test]
    fn reads_all_fields() {
        let config = Config::from_lookup(lookup_from(&[
            ("DATABASE_URL", "postgres://u:p@localhost/db"),
            ("BIND_ADDR", "127.0.0.1:9000"),
            ("APP_BASE_URL", "http://localhost:5173"),
        ]))
        .unwrap();
        assert_eq!(config.database_url, "postgres://u:p@localhost/db");
        assert_eq!(config.bind_addr, SocketAddr::from(([127, 0, 0, 1], 9000)));
        assert_eq!(config.app_base_url, "http://localhost:5173");
    }

    #[test]
    fn bind_addr_defaults_when_missing() {
        let config = Config::from_lookup(lookup_from(&[
            ("DATABASE_URL", "postgres://localhost/db"),
            ("APP_BASE_URL", "http://localhost:5173"),
        ]))
        .unwrap();
        assert_eq!(config.bind_addr, SocketAddr::from(([0, 0, 0, 0], 8080)));
        assert_eq!(config.request_timeout, Duration::from_secs(15));
    }

    #[test]
    fn reads_request_timeout() {
        let config = Config::from_lookup(lookup_from(&[
            ("DATABASE_URL", "postgres://localhost/db"),
            ("APP_BASE_URL", "http://localhost:5173"),
            ("REQUEST_TIMEOUT_SECS", "30"),
        ]))
        .unwrap();
        assert_eq!(config.request_timeout, Duration::from_secs(30));
    }

    #[test]
    fn invalid_request_timeout_is_an_error() {
        for value in ["0", "-1", "abc", "1.5"] {
            let result = Config::from_lookup(lookup_from(&[
                ("DATABASE_URL", "postgres://localhost/db"),
                ("APP_BASE_URL", "http://localhost:5173"),
                ("REQUEST_TIMEOUT_SECS", value),
            ]));
            assert!(result.is_err(), "{value} should be rejected");
        }
    }

    #[test]
    fn web_origin_is_scheme_host_and_port() {
        for (url, origin) in [
            ("http://localhost:5173", "http://localhost:5173"),
            ("http://localhost:5173/", "http://localhost:5173"),
            (
                " HTTPS://App.Example.COM/path?q=1#x ",
                "https://app.example.com",
            ),
            ("https://example.com:443/", "https://example.com"),
            ("http://example.com:80", "http://example.com"),
            ("http://example.com:443", "http://example.com:443"),
            ("http://127.0.0.1:8080", "http://127.0.0.1:8080"),
            ("http://[::1]:5173/", "http://[::1]:5173"),
            ("http://[::1]", "http://[::1]"),
        ] {
            assert_eq!(web_origin(url).as_deref(), Some(origin), "{url}");
        }
    }

    #[test]
    fn web_origin_refuses_what_is_not_an_http_url() {
        for url in [
            "",
            "localhost:5173",
            "ftp://example.com",
            "ws://example.com",
            "http://",
            "http:///path",
            "http://user@example.com",
            "http://example.com:",
            "http://example.com:0",
            "http://example.com:65536",
            "http://example.com:abc",
            "http://exa mple.com",
            "http://[::1",
            "http://[::1]x",
            "http://[]:80",
        ] {
            assert_eq!(web_origin(url), None, "{url:?}");
        }
    }

    #[test]
    fn app_base_url_must_be_an_http_url() {
        let err = Config::from_lookup(lookup_from(&[
            ("DATABASE_URL", "postgres://localhost/db"),
            ("APP_BASE_URL", "localhost:5173"),
        ]))
        .unwrap_err();
        assert!(err.to_string().contains("APP_BASE_URL"), "{err}");

        let config = Config::from_lookup(lookup_from(&minimal_with(&[]))).unwrap();
        assert_eq!(
            config.app_origin().as_deref(),
            Some("http://localhost:5173")
        );
    }

    #[test]
    fn ws_auth_timeout_defaults_to_five_seconds() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[]))).unwrap();
        assert_eq!(config.ws_auth_timeout, Duration::from_secs(5));
    }

    #[test]
    fn ws_ping_period_is_thirty_seconds() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[]))).unwrap();
        assert_eq!(config.ws_ping_period, Duration::from_secs(30));
    }

    #[test]
    fn reads_ws_auth_timeout() {
        let config = Config::from_lookup(lookup_from(&minimal_with(&[(
            "WS_AUTH_TIMEOUT_SECS",
            " 10 ",
        )])))
        .unwrap();
        assert_eq!(config.ws_auth_timeout, Duration::from_secs(10));
    }

    #[test]
    fn invalid_ws_auth_timeout_is_an_error() {
        for value in ["0", "-1", "abc", "1.5"] {
            let err = Config::from_lookup(lookup_from(&minimal_with(&[(
                "WS_AUTH_TIMEOUT_SECS",
                value,
            )])))
            .expect_err("invalid timeout");
            assert!(
                err.to_string().contains("WS_AUTH_TIMEOUT_SECS"),
                "{value}: {err}"
            );
        }
    }

    #[test]
    fn missing_database_url_is_an_error() {
        let err = Config::from_lookup(lookup_from(&[("APP_BASE_URL", "http://x")])).unwrap_err();
        assert!(err.to_string().contains("DATABASE_URL"));
    }

    #[test]
    fn invalid_bind_addr_is_an_error() {
        let result = Config::from_lookup(lookup_from(&[
            ("DATABASE_URL", "postgres://localhost/db"),
            ("APP_BASE_URL", "http://localhost:5173"),
            ("BIND_ADDR", "not-an-address"),
        ]));
        assert!(result.is_err());
    }

    #[test]
    fn debug_redacts_database_url() {
        let config = Config::from_lookup(lookup_from(&[
            ("DATABASE_URL", "postgres://user:s3cret@localhost/db"),
            ("APP_BASE_URL", "http://localhost:5173"),
        ]))
        .unwrap();
        let debug = format!("{config:?}");
        assert!(!debug.contains("s3cret"));
        assert!(debug.contains("database_url: \"***\""));
    }
}
