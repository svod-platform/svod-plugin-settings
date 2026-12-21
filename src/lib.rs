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
mod runtime;
mod schema_sql;
mod sources;

use std::sync::Arc;

use anyhow::Context;
use svod_kernel::domain::repository::SettingsRepo;
use svod_kernel::domain::settings::EnvOverrides;
use svod_kernel::settings_snapshot::SettingsSnapshot;

use axum::routing::{get, post};
use svod_kernel::platform::Port;

use svod_kernel::AppState;
use svod_kernel::plugin::{Plugin, PluginDep, PluginManifest};
use svod_kernel::storage::Storage;

pub use handlers::effective_settings;
pub use runtime::SettingsRuntime;
pub use sources::{SettingsEnvPlugin, SettingsSource};

/// Плагин настроек.
pub struct SettingsPlugin {
    _private: (),
}

impl SettingsPlugin {
    /// Хранилище, проверка, схемы и обновление настроек без HTTP и env.
    pub const fn core() -> Self {
        Self { _private: () }
    }
}

#[async_trait::async_trait]
impl Plugin for SettingsPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "settings",
            version: env!("CARGO_PKG_VERSION"),
            kernel: "0.4",
            name: "Настройки платформы",
            deps: &[],
            default_enabled: true,
            requires: &[Storage::NAME],
            provides: &[
                <dyn SettingsRepo>::NAME,
                SettingsSnapshot::NAME,
                SettingsRuntime::NAME,
            ],
            features: &[],
        }
    }

    /// Своя таблица настроек — своя реализация порта, плюс снимок эффективных
    /// настроек для всех остальных.
    async fn provide_ports(
        &self,
        platform: &mut svod_kernel::platform::Platform,
    ) -> anyhow::Result<()> {
        let storage = platform
            .get::<Storage>()
            .context("Хранилище платформы не подключено")?;
        let repo = pg::store(&storage);
        let runtime =
            Arc::new(SettingsRuntime::install(repo.clone(), EnvOverrides::default()).await?);
        platform.provide(runtime.snapshot());
        platform.provide(runtime);
        platform.provide::<dyn SettingsRepo>(repo);
        Ok(())
    }

    /// Свои таблицы плагин привозит с собой.
    fn migrations(&self) -> &'static [svod_kernel::migrations::Migration] {
        schema_sql::MIGRATIONS
    }

    fn routes(&self) -> axum::Router<AppState> {
        axum::Router::new()
    }
}

const SETTINGS_DEP: &[PluginDep] = &[PluginDep {
    id: "settings",
    version: "0.4",
}];

/// HTTP-админка настроек и проверка отправки почты.
pub struct SettingsAdminPlugin;

#[async_trait::async_trait]
impl Plugin for SettingsAdminPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "settings-admin",
            version: env!("CARGO_PKG_VERSION"),
            kernel: "0.4",
            name: "Администрирование настроек",
            deps: SETTINGS_DEP,
            default_enabled: true,
            requires: &[SettingsRuntime::NAME],
            provides: &[],
            features: &["settings"],
        }
    }

    fn openapi(&self) -> Option<utoipa::openapi::OpenApi> {
        Some(<openapi::PluginApi as utoipa::OpenApi>::openapi())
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

#[cfg(test)]
mod tests;
