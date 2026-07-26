//! Плагин «Настройки платформы».
//!
//! Хранит настройки в БД (порт `SettingsRepo` — в ядре, он нужен любому
//! проекту), перекрывает их значениями из окружения, отдаёт админке и проверяет
//! отправку почты.
//!
//! **Чего здесь больше нет.** Раньше этот код собирал конфигурацию ЕЛК, MDM и
//! шины — то есть оболочка знала поля чужих плагинов, и добавление плагина с
//! настройками требовало правки общего кода. Теперь настройки просто
//! раздаются: каждый плагин достаёт своё сам (`Plugin::configure`).
pub mod dto;
pub mod handlers;
pub mod openapi;
pub mod pg;
mod schema_sql;

use airegistry_kernel::platform::Port;
use axum::routing::{get, post};

use airegistry_kernel::AppState;
use airegistry_kernel::plugin::{Plugin, PluginManifest};

pub use handlers::{effective_settings, init_env_overrides};

/// Плагин настроек.
pub struct SettingsPlugin;

#[async_trait::async_trait]
impl Plugin for SettingsPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "settings",
            version: env!("CARGO_PKG_VERSION"),
            kernel: ">=0.1, <0.2",
            name: "Настройки платформы",
            deps: &[],
            default_enabled: true,
            requires: &[<dyn airegistry_kernel::domain::repository::SettingsRepo as Port>::NAME],
            provides: &[],
            features: &["settings"],
        }
    }

    /// Своя таблица настроек — своя реализация порта.
    async fn provide_ports(
        &self,
        storage: &airegistry_kernel::storage::Storage,
        platform: &mut airegistry_kernel::platform::Platform,
    ) -> anyhow::Result<()> {
        // Переопределения из окружения — до первого чтения эффективных настроек.
        init_env_overrides(handlers::env_overrides_from_env());
        platform
            .provide::<dyn airegistry_kernel::domain::repository::SettingsRepo>(pg::store(storage));
        Ok(())
    }

    fn openapi(&self) -> Option<utoipa::openapi::OpenApi> {
        Some(<openapi::PluginApi as utoipa::OpenApi>::openapi())
    }

    /// Свои таблицы плагин привозит с собой.
    fn migrations(&self) -> &'static [airegistry_kernel::migrations::Migration] {
        schema_sql::MIGRATIONS
    }

    fn routes(&self) -> axum::Router<AppState> {
        axum::Router::new()
            .route(
                "/settings",
                get(handlers::get_settings).put(handlers::put_settings),
            )
            .route("/settings/test-email", post(handlers::test_email))
    }
}
