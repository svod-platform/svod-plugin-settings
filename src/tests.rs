use std::sync::{Mutex, PoisonError};

use svod_kernel::domain::settings::{EnvOverrides, Settings};
use svod_kernel::error::ApiResult;
use svod_kernel::platform::Platform;
use svod_kernel::plugin::PluginRegistry;

use super::*;

fn platform() -> Platform {
    let mut platform = Platform::new();
    platform.provide(Arc::new(Storage::Memory { seed_demo: false }));
    platform
}

fn read_update(name: &str, port: u16, security: &str) -> serde_json::Result<dto::SettingsUpdate> {
    serde_json::from_value(serde_json::json!({
        "orgName": name,
        "emailEnabled": false,
        "smtpHost": "smtp.example",
        "smtpPort": port,
        "smtpSecurity": security,
        "smtpUsername": "",
        "smtpFrom": ""
    }))
}

#[tokio::test]
async fn admin_openapi_requires_explicit_registration() -> anyhow::Result<()> {
    let mut platform = platform();
    let core = SettingsPlugin::core();
    core.provide_ports(&mut platform).await?;
    assert!(platform.get::<dyn SettingsRepo>().is_some());
    assert!(platform.get::<SettingsSnapshot>().is_some());
    assert!(platform.get::<dyn SettingsSource>().is_none());
    assert!(core.openapi().is_none());
    let schema = SettingsRuntime::schema();
    assert!(schema.schemas.contains_key("SettingsUpdate"));
    assert!(schema.schemas.contains_key("SettingsResponse"));
    let mut registry = PluginRegistry::new([]);
    registry.register(Box::new(core));
    assert!(
        !registry
            .enabled_openapi()
            .paths
            .paths
            .contains_key("/api/v1/settings")
    );
    registry.register(Box::new(SettingsAdminPlugin));
    let api = registry.enabled_openapi();
    assert!(api.paths.paths.contains_key("/api/v1/settings"));
    assert!(api.paths.paths.contains_key("/api/v1/settings/test-email"));
    Ok(())
}

#[derive(Default)]
struct MutableSource(Mutex<EnvOverrides>);

impl SettingsSource for MutableSource {
    fn overrides(&self) -> ApiResult<EnvOverrides> {
        Ok(self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone())
    }
}

impl MutableSource {
    fn set(&self, value: EnvOverrides) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = value;
    }
}

struct Consumer(Arc<Mutex<Vec<(String, String)>>>);

#[async_trait::async_trait]
impl Plugin for Consumer {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "consumer",
            name: "Settings consumer",
            version: "0.1.0",
            kernel: "0.4",
            deps: &[],
            default_enabled: true,
            requires: &[SettingsSnapshot::NAME],
            provides: &[],
            features: &[],
        }
    }

    fn routes(&self) -> axum::Router<AppState> {
        axum::Router::new()
    }

    fn configure(&self, state: &AppState, effective: &Settings) {
        let snapshot = svod_kernel::settings_snapshot::current(state);
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((effective.org_name.clone(), snapshot.org_name));
    }
}

#[tokio::test]
async fn overrides_are_scoped_and_reload_reconfigures_after_validation() -> anyhow::Result<()> {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut registry = PluginRegistry::new([]);
    registry.register(Box::new(SettingsPlugin::core()));
    registry.register(Box::new(Consumer(calls.clone())));
    let registry = Arc::new(registry);
    let mut platform_with_source = platform();
    registry
        .provide_ports_all(&mut platform_with_source)
        .await?;
    platform_with_source.provide(registry.clone());
    let repo = platform_with_source
        .get::<dyn SettingsRepo>()
        .context("Settings port")?;
    repo.put_settings(vec![
        ("org_name".into(), "In database".into()),
        ("smtp_password".into(), "Database password".into()),
    ])
    .await?;
    let source = Arc::new(MutableSource::default());
    source.set(EnvOverrides {
        org_name: Some("From source".into()),
        smtp_password: Some("Source password".into()),
        ..EnvOverrides::default()
    });
    platform_with_source
        .get::<SettingsRuntime>()
        .context("Settings service")?
        .install_source(source.as_ref())
        .await?;
    platform_with_source.provide::<dyn SettingsSource>(source.clone());
    let state = Arc::new(platform_with_source);
    let mut isolated = platform();
    SettingsPlugin::core().provide_ports(&mut isolated).await?;
    let isolated = Arc::new(isolated);
    assert_ne!(effective_settings(&isolated).await?.org_name, "From source");
    assert_eq!(
        svod_kernel::settings_snapshot::current(&state).org_name,
        "From source"
    );

    let response =
        SettingsRuntime::update(&state, read_update("From form", 2525, "starttls")?).await?;
    assert_eq!(response.org_name, "From source");
    assert_eq!(response.smtp_port, 2525);
    assert_eq!(response.env_managed, ["orgName", "smtpPassword"]);
    let saved = repo.get_settings().await?;
    assert_eq!(
        saved.get("org_name").map(String::as_str),
        Some("In database")
    );
    assert_eq!(
        saved.get("smtp_password").map(String::as_str),
        Some("Database password")
    );

    assert!(
        SettingsRuntime::update(&state, read_update("Won't be saved", 0, "none")?)
            .await
            .is_err()
    );
    assert!(
        SettingsRuntime::update(&state, read_update("Won't be saved", 25, "start-tls")?)
            .await
            .is_err()
    );
    assert_eq!(repo.get_settings().await?, saved);

    repo.put_settings(vec![("org_name".into(), "After loading".into())])
        .await?;
    source.set(EnvOverrides {
        smtp_port: Some(0),
        ..EnvOverrides::default()
    });
    assert!(SettingsRuntime::reload(&state).await.is_err());
    assert_eq!(
        svod_kernel::settings_snapshot::current(&state).org_name,
        "From source"
    );
    source.set(EnvOverrides::default());
    let effective = SettingsRuntime::reload(&state).await?;
    assert_eq!(effective.org_name, "After loading");
    assert_eq!(effective.smtp_password, "Database password");
    assert_eq!(effective.smtp_port, 2525);
    assert_eq!(
        calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_slice(),
        [
            ("From source".to_owned(), "From source".to_owned()),
            ("After loading".to_owned(), "After loading".to_owned()),
        ],
    );
    Ok(())
}

#[tokio::test]
async fn reload_rejects_malformed_persisted_settings_without_resetting_snapshot()
-> anyhow::Result<()> {
    let mut platform = platform();
    SettingsPlugin::core().provide_ports(&mut platform).await?;
    let repo = platform
        .get::<dyn SettingsRepo>()
        .context("Settings port")?;
    let state = Arc::new(platform);
    SettingsRuntime::update(&state, read_update("Saved", 2525, "none")?).await?;
    repo.put_settings(vec![("smtp_port".into(), "27b".into())])
        .await?;
    assert!(SettingsRuntime::reload(&state).await.is_err());
    assert_eq!(
        svod_kernel::settings_snapshot::current(&state).smtp_port,
        2525
    );
    Ok(())
}
