//! Хранение настроек: своя таблица, свои запросы.
//!
//! Порт `SettingsRepo` объявлен в ядре (настройки нужны любому проекту), а вот
//! ГДЕ они лежат — знание этого плагина. Раньше обе реализации жили в общем
//! репозитории продукта вместе с двенадцатью чужими портами.
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use diesel::prelude::*;
use diesel_async::RunQueryDsl;

use svod_kernel::domain::repository::SettingsRepo;
use svod_kernel::error::ApiResult;
use svod_kernel::storage::{PgPool, Storage, internal};

diesel::table! {
    app_settings (key) {
        key -> Text,
        value -> Text,
    }
}

/// Строка настройки.
#[derive(Queryable, Selectable, Insertable)]
#[diesel(table_name = app_settings, check_for_backend(diesel::pg::Pg))]
struct SettingRow {
    key: String,
    value: String,
}

/// Настройки в Postgres.
pub struct PgSettings {
    pool: PgPool,
}

#[async_trait]
impl SettingsRepo for PgSettings {
    async fn get_settings(&self) -> ApiResult<HashMap<String, String>> {
        let mut conn = self.pool.get().await.map_err(internal)?;
        let rows: Vec<SettingRow> = app_settings::table
            .select(SettingRow::as_select())
            .load(&mut *conn)
            .await
            .map_err(internal)?;
        Ok(rows.into_iter().map(|r| (r.key, r.value)).collect())
    }

    async fn put_settings(&self, kv: Vec<(String, String)>) -> ApiResult<()> {
        if kv.is_empty() {
            return Ok(());
        }
        let rows: Vec<SettingRow> = kv
            .into_iter()
            .map(|(key, value)| SettingRow { key, value })
            .collect();
        let mut conn = self.pool.get().await.map_err(internal)?;
        diesel::insert_into(app_settings::table)
            .values(&rows)
            .on_conflict(app_settings::key)
            .do_update()
            .set(app_settings::value.eq(diesel::upsert::excluded(app_settings::value)))
            .execute(&mut *conn)
            .await
            .map_err(internal)?;
        Ok(())
    }
}

/// Настройки в памяти (демо и тесты).
#[derive(Default)]
pub struct MemSettings {
    settings: RwLock<HashMap<String, String>>,
}

#[async_trait]
impl SettingsRepo for MemSettings {
    async fn get_settings(&self) -> ApiResult<HashMap<String, String>> {
        Ok(self.settings.read().map_err(internal)?.clone())
    }

    async fn put_settings(&self, kv: Vec<(String, String)>) -> ApiResult<()> {
        let mut g = self.settings.write().map_err(internal)?;
        for (k, v) in kv {
            g.insert(k, v);
        }
        Ok(())
    }
}

/// Реализация порта под выбранное хранилище.
pub fn store(storage: &Storage) -> Arc<dyn SettingsRepo> {
    match storage {
        Storage::Postgres(pool) => Arc::new(PgSettings { pool: pool.clone() }),
        Storage::Memory { .. } => Arc::new(MemSettings::default()),
    }
}
