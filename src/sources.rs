use std::env::{self, VarError};
use std::sync::Arc;

use anyhow::{Context, ensure};
use axum::Router;
use svod_kernel::AppState;
use svod_kernel::domain::settings::EnvOverrides;
use svod_kernel::error::{ApiResult, AppError};
use svod_kernel::platform::{Platform, Port};
use svod_kernel::plugin::{Plugin, PluginManifest};

use crate::handlers::read_environment;
use crate::runtime::{SettingsRuntime, invalid_port, parse_security, validate_port};

/// An additional typed source layered over the database. Configuration from this source is
/// read-only and reloaded only by an explicit `reload` call.
pub trait SettingsSource: Send + Sync + 'static {
    fn overrides(&self) -> ApiResult<EnvOverrides>;
}

svod_kernel::port!(dyn SettingsSource, "SettingsSource");

/// Environment variables for platform configuration. Registered after the core.
pub struct SettingsEnvPlugin;

impl SettingsSource for SettingsEnvPlugin {
    fn overrides(&self) -> ApiResult<EnvOverrides> {
        read_checked_environment(read_var)
    }
}

fn read_var(name: &str) -> ApiResult<Option<String>> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(_)) => Err(AppError::BadRequest(format!(
            "{name}: expected a UTF-8 string"
        ))),
    }
}

fn read_checked_environment(
    var: impl Fn(&str) -> ApiResult<Option<String>>,
) -> ApiResult<EnvOverrides> {
    let email_enabled = match var("EMAIL_ENABLED")?.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(value) => match value.to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => {
                return Err(AppError::BadRequest(
                    "EMAIL_ENABLED: expected a boolean".into(),
                ));
            }
        },
    };
    let smtp_port = var("SMTP_PORT")?
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|value| -> ApiResult<u16> {
            let port = value.parse().map_err(|_| invalid_port())?;
            validate_port(port)?;
            Ok(port)
        })
        .transpose()?;
    let smtp_security = var("SMTP_SECURITY")?
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(parse_security)
        .transpose()?;
    Ok(read_environment(email_enabled, smtp_port, smtp_security))
}

#[async_trait::async_trait]
impl Plugin for SettingsEnvPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "settings-env",
            version: env!("CARGO_PKG_VERSION"),
            kernel: "0.4",
            name: "Settings from environment",
            deps: crate::SETTINGS_DEP,
            default_enabled: true,
            requires: &[SettingsRuntime::NAME],
            provides: &[<dyn SettingsSource>::NAME],
            features: &[],
        }
    }

    async fn provide_ports(&self, platform: &mut Platform) -> anyhow::Result<()> {
        let runtime = platform
            .get::<SettingsRuntime>()
            .context("SettingsEnvPlugin must be registered after SettingsPlugin::core()")?;
        ensure!(
            platform.get::<dyn SettingsSource>().is_none(),
            "Settings source is already connected"
        );
        let source = Arc::new(Self);
        runtime.install_source(source.as_ref()).await?;
        platform.provide::<dyn SettingsSource>(source);
        Ok(())
    }

    fn routes(&self) -> Router<AppState> {
        Router::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_rejects_malformed_values() {
        for (invalid, value) in [
            ("SMTP_PORT", "70000"),
            ("SMTP_PORT", "0"),
            ("SMTP_SECURITY", "nonee"),
            ("EMAIL_ENABLED", "FALSEE"),
        ] {
            assert!(
                read_checked_environment(|name| Ok((name == invalid).then(|| value.to_owned())))
                    .is_err()
            );
        }
    }

    #[test]
    fn environment_distinguishes_blank_fields_and_false() -> anyhow::Result<()> {
        let overrides = read_checked_environment(|name| {
            Ok(match name {
                "EMAIL_ENABLED" => Some(" OFF ".into()),
                "SMTP_PORT" | "SMTP_SECURITY" => Some(" ".into()),
                _ => None,
            })
        })?;
        assert_eq!(overrides.email_enabled, Some(false));
        assert_eq!(overrides.smtp_port, None);
        assert_eq!(overrides.smtp_security, None);
        Ok(())
    }
}
