use std::collections::HashMap;
use std::fmt;
use std::net::SocketAddr;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use thiserror::Error;
use url::Url;

const FILE_KEY_PREFIX: &str = "FILE_ENCRYPTION_KEY_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Dev,
    Prod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailMode {
    Log,
    Smtp,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required environment variable: {0}")]
    Missing(&'static str),
    #[error("invalid value for {name}: {reason}")]
    Invalid { name: &'static str, reason: String },
    #[error("invalid file encryption key {env_name}: {reason}")]
    InvalidFileKey { env_name: String, reason: String },
}

#[derive(Clone)]
pub struct Config {
    pub app_env: AppEnv,
    pub bind_addr: SocketAddr,
    pub database_url: String,
    pub supabase_url: Url,
    pub supabase_secret_key: String,
    pub supabase_bucket: String,
    pub jwt_secret: Vec<u8>,
    pub active_key_id: String,
    pub file_encryption_keys: HashMap<String, [u8; 32]>,
    pub admin_email: Option<String>,
    pub admin_password: Option<String>,
    pub smtp_host: Option<String>,
    pub smtp_port: u16,
    pub smtp_username: Option<String>,
    pub smtp_password: Option<String>,
    pub mail_from: Option<String>,
    pub mail_reply_to: Option<String>,
    pub mail_mode: MailMode,
    pub reset_token_minutes: u64,
    pub invite_token_hours: u64,
    pub frontend_url: Url,
    pub cors_allowed_origins: Vec<String>,
    pub legal_terms_version: String,
    pub legal_privacy_version: String,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("app_env", &self.app_env)
            .field("bind_addr", &self.bind_addr)
            .field("database_url", &"[REDACTED]")
            .field("supabase_url", &self.supabase_url.as_str())
            .field("supabase_secret_key", &"[REDACTED]")
            .field("supabase_bucket", &self.supabase_bucket)
            .field("jwt_secret", &"[REDACTED]")
            .field("active_key_id", &self.active_key_id)
            .field(
                "file_encryption_key_ids",
                &self.file_encryption_keys.keys().collect::<Vec<_>>(),
            )
            .field("admin_email", &self.admin_email)
            .field(
                "admin_password",
                &self.admin_password.as_ref().map(|_| "[REDACTED]"),
            )
            .field("smtp_host", &self.smtp_host)
            .field("smtp_port", &self.smtp_port)
            .field("smtp_username", &self.smtp_username)
            .field(
                "smtp_password",
                &self.smtp_password.as_ref().map(|_| "[REDACTED]"),
            )
            .field("mail_from", &self.mail_from)
            .field("mail_reply_to", &self.mail_reply_to)
            .field("mail_mode", &self.mail_mode)
            .field("reset_token_minutes", &self.reset_token_minutes)
            .field("invite_token_hours", &self.invite_token_hours)
            .field("frontend_url", &self.frontend_url.as_str())
            .field("cors_allowed_origins", &self.cors_allowed_origins)
            .field("legal_terms_version", &self.legal_terms_version)
            .field("legal_privacy_version", &self.legal_privacy_version)
            .finish()
    }
}

impl Config {
    /// Load configuration from process environment variables.
    /// In non-prod environments, loads `.env` via `dotenvy` if present.
    pub fn from_env() -> Result<Self, ConfigError> {
        let pre_env = std::env::var("APP_ENV").ok();
        if !matches!(pre_env.as_deref(), Some("prod")) {
            let _ = dotenvy::dotenv();
        }
        Self::from_pairs(std::env::vars())
    }

    /// Build and validate configuration from an iterator of `(key, value)` pairs.
    pub fn from_pairs<I>(vars: I) -> Result<Self, ConfigError>
    where
        I: IntoIterator<Item = (String, String)>,
    {
        let map: HashMap<String, String> = vars.into_iter().collect();

        let app_env = match get_opt(&map, "APP_ENV").as_deref() {
            None | Some("dev") => AppEnv::Dev,
            Some("prod") => AppEnv::Prod,
            Some(other) => {
                return Err(ConfigError::Invalid {
                    name: "APP_ENV",
                    reason: format!("expected 'dev' or 'prod', got '{other}'"),
                });
            }
        };

        let bind_addr_str =
            get_opt(&map, "APP_BIND_ADDR").unwrap_or_else(|| "0.0.0.0:8080".to_string());
        let bind_addr: SocketAddr = bind_addr_str.parse().map_err(|err| ConfigError::Invalid {
            name: "APP_BIND_ADDR",
            reason: format!("invalid socket address: {err}"),
        })?;

        let database_url = get_req(&map, "DATABASE_URL")?;
        if !database_url.starts_with("postgres://") && !database_url.starts_with("postgresql://") {
            return Err(ConfigError::Invalid {
                name: "DATABASE_URL",
                reason: "must start with postgres:// or postgresql://".to_string(),
            });
        }
        if app_env == AppEnv::Prod {
            validate_prod_database_url(&database_url)?;
        }

        let supabase_url_raw = get_req(&map, "SUPABASE_URL")?;
        let supabase_url = Url::parse(&supabase_url_raw).map_err(|err| ConfigError::Invalid {
            name: "SUPABASE_URL",
            reason: format!("invalid URL: {err}"),
        })?;
        if app_env == AppEnv::Prod && supabase_url.scheme() != "https" {
            return Err(ConfigError::Invalid {
                name: "SUPABASE_URL",
                reason: "must use https in prod".to_string(),
            });
        }

        let supabase_secret_key = get_req(&map, "SUPABASE_SECRET_KEY")?;
        let supabase_bucket =
            get_opt(&map, "SUPABASE_BUCKET").unwrap_or_else(|| "documents".to_string());

        let jwt_secret_raw = get_req(&map, "JWT_SECRET")?;
        let jwt_secret =
            BASE64
                .decode(jwt_secret_raw.trim())
                .map_err(|err| ConfigError::Invalid {
                    name: "JWT_SECRET",
                    reason: format!("invalid base64: {err}"),
                })?;
        if jwt_secret.len() < 32 {
            return Err(ConfigError::Invalid {
                name: "JWT_SECRET",
                reason: "decoded secret must be at least 32 bytes".to_string(),
            });
        }

        let active_key_id = get_req(&map, "FILE_ENCRYPTION_ACTIVE_KEY_ID")?.to_lowercase();
        let mut file_encryption_keys = HashMap::new();
        for (k, v) in &map {
            if let Some(raw_id) = k.strip_prefix(FILE_KEY_PREFIX) {
                if raw_id.is_empty() {
                    return Err(ConfigError::InvalidFileKey {
                        env_name: k.clone(),
                        reason: "key id cannot be empty".to_string(),
                    });
                }
                let decoded =
                    BASE64
                        .decode(v.trim())
                        .map_err(|err| ConfigError::InvalidFileKey {
                            env_name: k.clone(),
                            reason: format!("invalid base64: {err}"),
                        })?;
                let key_bytes: [u8; 32] =
                    decoded
                        .try_into()
                        .map_err(|_| ConfigError::InvalidFileKey {
                            env_name: k.clone(),
                            reason: "decoded key must be exactly 32 bytes".to_string(),
                        })?;
                file_encryption_keys.insert(raw_id.to_lowercase(), key_bytes);
            }
        }
        if !file_encryption_keys.contains_key(&active_key_id) {
            return Err(ConfigError::Invalid {
                name: "FILE_ENCRYPTION_ACTIVE_KEY_ID",
                reason: format!(
                    "no matching FILE_ENCRYPTION_KEY_{} found",
                    active_key_id.to_uppercase()
                ),
            });
        }

        let admin_email = get_opt(&map, "ADMIN_EMAIL");
        let admin_password = get_opt(&map, "ADMIN_PASSWORD");

        let mail_mode = match get_opt(&map, "APP_MAIL_MODE").as_deref() {
            None | Some("log") => MailMode::Log,
            Some("smtp") => MailMode::Smtp,
            Some(other) => {
                return Err(ConfigError::Invalid {
                    name: "APP_MAIL_MODE",
                    reason: format!("expected 'log' or 'smtp', got '{other}'"),
                });
            }
        };

        let smtp_host = get_opt(&map, "SMTP_HOST");
        let smtp_port = match get_opt(&map, "SMTP_PORT") {
            None => 587,
            Some(raw) => raw.parse::<u16>().map_err(|err| ConfigError::Invalid {
                name: "SMTP_PORT",
                reason: format!("invalid port: {err}"),
            })?,
        };
        let smtp_username = get_opt(&map, "SMTP_USERNAME");
        let smtp_password = get_opt(&map, "SMTP_PASSWORD");
        let mail_from = get_opt(&map, "MAIL_FROM");
        let mail_reply_to = get_opt(&map, "MAIL_REPLY_TO");

        if mail_mode == MailMode::Smtp {
            if smtp_host.is_none() {
                return Err(ConfigError::Missing("SMTP_HOST"));
            }
            if mail_from.is_none() {
                return Err(ConfigError::Missing("MAIL_FROM"));
            }
        }

        let reset_token_minutes = parse_positive_u64(&map, "APP_RESET_TOKEN_MINUTES", 30)?;
        let invite_token_hours = parse_positive_u64(&map, "APP_INVITE_TOKEN_HOURS", 72)?;

        let frontend_url_raw = match app_env {
            AppEnv::Prod => get_req(&map, "APP_FRONTEND_URL")?,
            AppEnv::Dev => get_opt(&map, "APP_FRONTEND_URL")
                .unwrap_or_else(|| "http://localhost:3000".to_string()),
        };
        let frontend_url = Url::parse(&frontend_url_raw).map_err(|err| ConfigError::Invalid {
            name: "APP_FRONTEND_URL",
            reason: format!("invalid URL: {err}"),
        })?;

        let cors_raw = match app_env {
            AppEnv::Prod => get_req(&map, "APP_CORS_ALLOWED_ORIGINS")?,
            AppEnv::Dev => get_opt(&map, "APP_CORS_ALLOWED_ORIGINS")
                .unwrap_or_else(|| "http://localhost:3000".to_string()),
        };
        let cors_allowed_origins: Vec<String> = cors_raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        if cors_allowed_origins.is_empty() {
            return Err(ConfigError::Invalid {
                name: "APP_CORS_ALLOWED_ORIGINS",
                reason: "at least one origin is required".to_string(),
            });
        }

        let legal_terms_version =
            get_opt(&map, "APP_LEGAL_TERMS_VERSION").unwrap_or_else(|| "1.0".to_string());
        let legal_privacy_version =
            get_opt(&map, "APP_LEGAL_PRIVACY_VERSION").unwrap_or_else(|| "1.0".to_string());

        Ok(Self {
            app_env,
            bind_addr,
            database_url,
            supabase_url,
            supabase_secret_key,
            supabase_bucket,
            jwt_secret,
            active_key_id,
            file_encryption_keys,
            admin_email,
            admin_password,
            smtp_host,
            smtp_port,
            smtp_username,
            smtp_password,
            mail_from,
            mail_reply_to,
            mail_mode,
            reset_token_minutes,
            invite_token_hours,
            frontend_url,
            cors_allowed_origins,
            legal_terms_version,
            legal_privacy_version,
        })
    }
}

fn get_opt(map: &HashMap<String, String>, key: &'static str) -> Option<String> {
    map.get(key)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn get_req(map: &HashMap<String, String>, key: &'static str) -> Result<String, ConfigError> {
    get_opt(map, key).ok_or(ConfigError::Missing(key))
}

fn validate_prod_database_url(database_url: &str) -> Result<(), ConfigError> {
    let parsed = Url::parse(database_url).map_err(|_| ConfigError::Invalid {
        name: "DATABASE_URL",
        reason: "invalid URL".to_string(),
    })?;
    let sslmodes: Vec<_> = parsed
        .query_pairs()
        .filter(|(k, _)| k == "sslmode")
        .map(|(_, v)| v.into_owned())
        .collect();
    if sslmodes.is_empty()
        || !sslmodes
            .iter()
            .all(|v| matches!(v.as_str(), "require" | "verify-ca" | "verify-full"))
    {
        return Err(ConfigError::Invalid {
            name: "DATABASE_URL",
            reason:
                "must specify sslmode=require, sslmode=verify-ca, or sslmode=verify-full in prod"
                    .to_string(),
        });
    }
    Ok(())
}

fn parse_positive_u64(
    map: &HashMap<String, String>,
    key: &'static str,
    default: u64,
) -> Result<u64, ConfigError> {
    match get_opt(map, key) {
        None => Ok(default),
        Some(raw) => {
            let val = raw.parse::<u64>().map_err(|err| ConfigError::Invalid {
                name: key,
                reason: format!("invalid integer: {err}"),
            })?;
            if val == 0 {
                return Err(ConfigError::Invalid {
                    name: key,
                    reason: "must be greater than 0".to_string(),
                });
            }
            Ok(val)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_base_env() -> Vec<(String, String)> {
        let jwt = BASE64.encode([7u8; 32]);
        let key1 = BASE64.encode([9u8; 32]);
        vec![
            ("APP_ENV".into(), "dev".into()),
            (
                "DATABASE_URL".into(),
                "postgresql://postgres:secret@localhost:5432/postgres?sslmode=require".into(),
            ),
            ("SUPABASE_URL".into(), "https://example.supabase.co".into()),
            ("SUPABASE_SECRET_KEY".into(), "sb_secret_test".into()),
            ("JWT_SECRET".into(), jwt),
            ("FILE_ENCRYPTION_ACTIVE_KEY_ID".into(), "k1".into()),
            ("FILE_ENCRYPTION_KEY_K1".into(), key1),
        ]
    }

    fn valid_prod_env(database_url: &str) -> Vec<(String, String)> {
        let mut vars = valid_base_env();
        vars.retain(|(k, _)| k != "APP_ENV" && k != "DATABASE_URL");
        vars.push(("APP_ENV".into(), "prod".into()));
        vars.push(("DATABASE_URL".into(), database_url.into()));
        vars.push(("APP_FRONTEND_URL".into(), "https://app.example.com".into()));
        vars.push((
            "APP_CORS_ALLOWED_ORIGINS".into(),
            "https://app.example.com".into(),
        ));
        vars
    }

    #[test]
    fn loads_valid_dev_config_and_redacts_secrets() {
        let cfg = Config::from_pairs(valid_base_env()).expect("valid config");
        assert_eq!(cfg.app_env, AppEnv::Dev);
        assert_eq!(cfg.bind_addr, "0.0.0.0:8080".parse().unwrap());
        assert_eq!(cfg.active_key_id, "k1");
        assert_eq!(cfg.supabase_bucket, "documents");
        assert_eq!(cfg.cors_allowed_origins, vec!["http://localhost:3000"]);

        let debug_out = format!("{cfg:?}");
        assert!(!debug_out.contains("postgres:secret"));
        assert!(!debug_out.contains("sb_secret_test"));
        assert!(debug_out.contains("[REDACTED]"));
    }

    #[test]
    fn rejects_short_jwt_secret() {
        let mut vars = valid_base_env();
        vars.retain(|(k, _)| k != "JWT_SECRET");
        vars.push(("JWT_SECRET".into(), BASE64.encode([1u8; 16])));
        let err = Config::from_pairs(vars).unwrap_err();
        assert!(matches!(
            err,
            ConfigError::Invalid {
                name: "JWT_SECRET",
                ..
            }
        ));
    }

    #[test]
    fn rejects_missing_active_file_key() {
        let mut vars = valid_base_env();
        vars.retain(|(k, _)| k != "FILE_ENCRYPTION_ACTIVE_KEY_ID");
        vars.push(("FILE_ENCRYPTION_ACTIVE_KEY_ID".into(), "k2".into()));
        let err = Config::from_pairs(vars).unwrap_err();
        assert!(matches!(
            err,
            ConfigError::Invalid {
                name: "FILE_ENCRYPTION_ACTIVE_KEY_ID",
                ..
            }
        ));
    }

    #[test]
    fn prod_requires_frontend_url_and_cors() {
        let mut vars = valid_base_env();
        vars.retain(|(k, _)| k != "APP_ENV");
        vars.push(("APP_ENV".into(), "prod".into()));
        let err = Config::from_pairs(vars).unwrap_err();
        assert!(matches!(err, ConfigError::Missing("APP_FRONTEND_URL")));
    }

    #[test]
    fn prod_accepts_allowed_database_sslmodes() {
        for mode in ["require", "verify-ca", "verify-full"] {
            let url =
                format!("postgresql://postgres:secret@db.example.com:5432/postgres?sslmode={mode}");
            let cfg = Config::from_pairs(valid_prod_env(&url)).expect("valid prod config");
            assert_eq!(cfg.app_env, AppEnv::Prod);
        }
    }

    #[test]
    fn prod_rejects_disallowed_or_invalid_database_url_without_leaking_it() {
        let bad_urls = [
            "postgresql://postgres:supersecret@db.example.com:5432/postgres",
            "postgresql://postgres:supersecret@db.example.com:5432/postgres?sslmode=disable",
            "postgresql://postgres:supersecret@db.example.com:5432/postgres?sslmode=prefer",
            "postgresql://postgres:supersecret@db.example.com:5432/postgres?sslmode=allow",
            "postgresql://postgres:supersecret@db.example.com:5432/postgres?sslmode=disable&sslmode=require",
            "postgresql://postgres:supersecret@db.example.com:notaport/postgres?sslmode=require",
        ];
        for bad_url in bad_urls {
            let err = Config::from_pairs(valid_prod_env(bad_url)).unwrap_err();
            assert!(matches!(
                err,
                ConfigError::Invalid {
                    name: "DATABASE_URL",
                    ..
                }
            ));
            let msg = err.to_string();
            assert!(!msg.contains("supersecret"), "error leaked secret: {msg}");
            assert!(!msg.contains("db.example.com"), "error leaked host: {msg}");
        }
    }

    #[test]
    fn dev_allows_database_url_without_sslmode() {
        let mut vars = valid_base_env();
        vars.retain(|(k, _)| k != "DATABASE_URL");
        vars.push((
            "DATABASE_URL".into(),
            "postgresql://postgres:secret@localhost:5432/postgres".into(),
        ));
        let cfg = Config::from_pairs(vars).expect("valid dev config");
        assert_eq!(cfg.app_env, AppEnv::Dev);
    }
}
