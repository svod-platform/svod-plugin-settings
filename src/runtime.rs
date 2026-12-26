use std::collections::HashMap;
use std::sync::Arc;

use svod_kernel::AppState;
use svod_kernel::domain::repository::SettingsRepo;
use svod_kernel::domain::settings::{EnvOverrides, Settings, SmtpSecurity};
use svod_kernel::error::{ApiResult, AppError};
use svod_kernel::plugin::PluginRegistry;
use svod_kernel::settings_snapshot::SettingsSnapshot;
use tokio::sync::Mutex;

use crate::dto::{SettingsResponse, SettingsUpdate};
use crate::handlers::to_response;
use crate::sources::SettingsSource;

/// Read, write, and publish configuration within a single service registry.
pub struct SettingsRuntime {
    repo: Arc<dyn SettingsRepo>,
    snapshot: Arc<SettingsSnapshot>,
    active: Mutex<EnvOverrides>,
}

svod_kernel::port!(SettingsRuntime, "SettingsRuntime");

impl SettingsRuntime {
    /// Record and response schemas are available without the HTTP admin interface.
    pub fn schema() -> utoipa::openapi::Components {
        utoipa::openapi::ComponentsBuilder::new()
            .schema_from::<SettingsUpdate>()
            .schema_from::<SettingsResponse>()
            .build()
    }

    pub(crate) async fn install(
        repo: Arc<dyn SettingsRepo>,
        overrides: EnvOverrides,
    ) -> ApiResult<Self> {
        let effective = effective_from_map(&repo.get_settings().await?, &overrides)?;
        Ok(Self {
            repo,
            snapshot: Arc::new(SettingsSnapshot::new(effective)),
            active: Mutex::new(overrides),
        })
    }

    pub(crate) fn snapshot(&self) -> Arc<SettingsSnapshot> {
        self.snapshot.clone()
    }

    pub(crate) fn resolve(state: &AppState) -> ApiResult<Arc<Self>> {
        state
            .get::<Self>()
            .ok_or_else(|| AppError::NotConfigured("Settings service is not connected".into()))
    }

    pub(crate) async fn current(&self) -> ApiResult<Settings> {
        let active = self.active.lock().await;
        effective_from_map(&self.repo.get_settings().await?, &active)
    }

    pub(crate) async fn response(state: &AppState) -> ApiResult<SettingsResponse> {
        let runtime = Self::resolve(state)?;
        let active = runtime.active.lock().await;
        let effective = effective_from_map(&runtime.repo.get_settings().await?, &active)?;
        Ok(to_response(&effective, active.locked_keys()))
    }

    /// Save the configuration, update the snapshot, and deliver it to enabled plugins. The caller
    /// checks write access.
    pub async fn update(state: &AppState, req: SettingsUpdate) -> ApiResult<SettingsResponse> {
        let runtime = Self::resolve(state)?;
        let active = runtime.active.lock().await;
        let raw = runtime.repo.get_settings().await?;
        let mut next = req.into_settings(Settings::from_map(&raw))?;
        let locked = active.locked_keys();
        let mut pairs = next.to_pairs();
        pairs.retain(|(key, _)| {
            !locked.iter().any(|field| {
                field
                    .bytes()
                    .map(|b| b.to_ascii_lowercase())
                    .eq(key.bytes().filter(|&b| b != b'_'))
            })
        });
        active.apply(&mut next);
        validate_port(next.smtp_port)?;
        runtime.repo.put_settings(pairs).await?;
        runtime.publish(state, &next);
        Ok(to_response(&next, locked))
    }

    pub(crate) async fn install_source(&self, source: &dyn SettingsSource) -> ApiResult<()> {
        let mut active = self.active.lock().await;
        let overrides = source.overrides()?;
        let effective = effective_from_map(&self.repo.get_settings().await?, &overrides)?;
        *active = overrides;
        self.snapshot.set(effective);
        Ok(())
    }

    /// Reload the store and selected source. On error, leave the active snapshot and consumer
    /// configuration unchanged.
    pub async fn reload(state: &AppState) -> ApiResult<Settings> {
        let runtime = Self::resolve(state)?;
        let mut active = runtime.active.lock().await;
        let overrides = state
            .get::<dyn SettingsSource>()
            .map(|source| source.overrides())
            .transpose()?;
        let effective = effective_from_map(
            &runtime.repo.get_settings().await?,
            overrides.as_ref().unwrap_or(&active),
        )?;
        if let Some(overrides) = overrides {
            *active = overrides;
        }
        runtime.publish(state, &effective);
        Ok(effective)
    }

    fn publish(&self, state: &AppState, effective: &Settings) {
        self.snapshot.set(effective.clone());
        if let Some(registry) = state.get::<PluginRegistry>() {
            registry.configure_all(state, effective);
        }
    }
}

fn effective_from_map(
    raw: &HashMap<String, String>,
    overrides: &EnvOverrides,
) -> ApiResult<Settings> {
    if overrides.email_enabled.is_none()
        && raw
            .get("email_enabled")
            .is_some_and(|v| v != "true" && v != "false")
    {
        return Err(AppError::BadRequest(
            "emailEnabled: expected true or false".into(),
        ));
    }
    if overrides.smtp_port.is_none()
        && raw
            .get("smtp_port")
            .is_some_and(|v| v.parse::<u16>().is_err())
    {
        return Err(invalid_port());
    }
    if overrides.smtp_security.is_none()
        && let Some(value) = raw.get("smtp_security")
    {
        parse_security(value)?;
    }
    let mut effective = Settings::from_map(raw);
    overrides.apply(&mut effective);
    validate_port(effective.smtp_port)?;
    Ok(effective)
}

pub(crate) fn invalid_port() -> AppError {
    AppError::BadRequest("smtpPort: expected an integer from 1 to 65535".into())
}

pub(crate) fn validate_port(port: u16) -> ApiResult<()> {
    if port == 0 {
        return Err(invalid_port());
    }
    Ok(())
}

pub(crate) fn parse_security(value: &str) -> ApiResult<SmtpSecurity> {
    match value {
        "none" => Ok(SmtpSecurity::None),
        "starttls" => Ok(SmtpSecurity::StartTls),
        "tls" => Ok(SmtpSecurity::Tls),
        _ => Err(AppError::BadRequest(
            "smtpSecurity: expected none, starttls, or tls".into(),
        )),
    }
}
