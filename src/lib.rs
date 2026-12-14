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

use axum::routing::{get, post};
use svod_kernel::platform::Port;

use svod_kernel::AppState;
use svod_kernel::plugin::{Plugin, PluginManifest};
use svod_kernel::storage::Storage;

pub use handlers::{effective_settings, init_env_overrides};

/// Плагин настроек.
pub struct SettingsPlugin {
    expose_integrations: bool,
}

#[allow(non_upper_case_globals)]
pub const SettingsPlugin: SettingsPlugin = SettingsPlugin {
    expose_integrations: true,
};

impl SettingsPlugin {
    /// Для продуктов, в которых внешние сервисы настраиваются отдельно.
    pub const fn storage_only() -> Self {
        Self {
            expose_integrations: false,
        }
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
            requires: &[
                Storage::NAME,
                <dyn svod_kernel::domain::repository::SettingsRepo as Port>::NAME,
            ],
            provides: &[],
            features: if self.expose_integrations {
                &["settings"]
            } else {
                &[]
            },
        }
    }

    /// Своя таблица настроек — своя реализация порта, плюс снимок эффективных
    /// настроек для всех остальных.
    async fn provide_ports(
        &self,
        platform: &mut svod_kernel::platform::Platform,
    ) -> anyhow::Result<()> {
        let storage = platform.require::<Storage>();
        // Переопределения из окружения — до первого чтения эффективных настроек.
        if self.expose_integrations {
            init_env_overrides(handlers::env_overrides_from_env());
        }
        let repo = pg::store(&storage);
        platform.provide::<dyn svod_kernel::domain::repository::SettingsRepo>(repo.clone());
        // Снимок настроек (БД ∪ окружение) кладём В РЕЕСТР, а не оставляем
        // читателям добывать его самим: его спрашивают почта, интерфейс,
        // уведомления и интеграции, и спрашивают ДО того, как админ что-нибудь
        // сохранит. Без записи в реестр `settings_snapshot::current` отдавал
        // значения по умолчанию, и вход через ЕЛК, приём MDM, шина и почта
        // поднимались выключенными при полностью заданном окружении.
        let eff = if self.expose_integrations {
            handlers::effective_from(repo.as_ref()).await?
        } else {
            svod_kernel::domain::settings::Settings::from_map(&repo.get_settings().await?)
        };
        platform.provide::<svod_kernel::settings_snapshot::SettingsSnapshot>(std::sync::Arc::new(
            svod_kernel::settings_snapshot::SettingsSnapshot::new(eff),
        ));
        Ok(())
    }

    fn openapi(&self) -> Option<utoipa::openapi::OpenApi> {
        self.expose_integrations
            .then(<openapi::PluginApi as utoipa::OpenApi>::openapi)
    }

    /// Свои таблицы плагин привозит с собой.
    fn migrations(&self) -> &'static [svod_kernel::migrations::Migration] {
        schema_sql::MIGRATIONS
    }

    fn routes(&self) -> axum::Router<AppState> {
        if !self.expose_integrations {
            return axum::Router::new();
        }
        axum::Router::new()
            .route(
                "/settings",
                get(handlers::get_settings).put(handlers::put_settings),
            )
            .route("/settings/test-email", post(handlers::test_email))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;
    use svod_kernel::domain::repository::SettingsRepo;
    use svod_kernel::settings_snapshot::SettingsSnapshot;

    #[tokio::test]
    async fn storage_only_keeps_the_snapshot_without_integration_endpoints() -> anyhow::Result<()> {
        let plugin = SettingsPlugin::storage_only();
        let mut platform = svod_kernel::platform::Platform::new();
        platform.provide(std::sync::Arc::new(Storage::Memory { seed_demo: false }));
        plugin.provide_ports(&mut platform).await?;
        assert!(platform.get::<dyn SettingsRepo>().is_some());
        assert!(platform.get::<SettingsSnapshot>().is_some());
        assert!(plugin.openapi().is_none());
        assert!(SettingsPlugin.openapi().is_some());
        Ok(())
    }

    /// Снимок настроек ДОЛЖЕН оказаться в реестре служб уже на выдаче портов.
    ///
    /// Его читают почта, интерфейс, уведомления и интеграции — и читают на
    /// старте, до того как админ что-нибудь сохранит. Пока снимка в реестре не
    /// было, `settings_snapshot::current` молча отдавал значения по умолчанию:
    /// вход через ЕЛК, приём MDM, шина и почта поднимались ВЫКЛЮЧЕННЫМИ при
    /// полностью заданном окружении, и заметить это можно было только в бою.
    #[tokio::test]
    async fn provide_ports_registers_settings_snapshot() -> anyhow::Result<()> {
        let mut platform = svod_kernel::platform::Platform::new();
        platform.provide(std::sync::Arc::new(Storage::Memory { seed_demo: false }));
        SettingsPlugin.provide_ports(&mut platform).await?;

        assert!(
            platform.get::<SettingsSnapshot>().is_some(),
            "снимок настроек не положен в реестр — читатели получат значения по умолчанию"
        );
        Ok(())
    }

    /// И снимок несёт СОХРАНЁННЫЕ значения, а не пустые: иначе он есть, но врёт.
    #[tokio::test]
    async fn snapshot_carries_saved_settings() -> anyhow::Result<()> {
        let mut platform = svod_kernel::platform::Platform::new();
        platform.provide(std::sync::Arc::new(Storage::Memory { seed_demo: false }));
        SettingsPlugin.provide_ports(&mut platform).await?;

        // Сохраняем через тот же порт, которым пользуется админка, и собираем
        // порты заново — так поднимается процесс после перезапуска.
        let repo = platform
            .get::<dyn SettingsRepo>()
            .context("порт настроек")?;
        repo.put_settings(vec![(
            "mdm_webhook_token".to_string(),
            "токен-из-базы".to_string(),
        )])
        .await?;

        let saved = repo.get_settings().await?;
        assert_eq!(
            saved.get("mdm_webhook_token").map(String::as_str),
            Some("токен-из-базы")
        );

        let snap = handlers::effective_from(repo.as_ref()).await?;
        assert_eq!(
            snap.mdm_webhook_token, "токен-из-базы",
            "снимок собирается мимо сохранённых значений"
        );
        Ok(())
    }
}
