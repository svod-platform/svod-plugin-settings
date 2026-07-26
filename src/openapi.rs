//! Описание поверхности плагина настроек.
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    // Раздел спеки описывает тот, чьи это маршруты: хост не должен знать
    // названия чужих разделов.
    tags(
        (name = "settings", description = "Системные настройки (админ)"),
    ),
    paths(
        crate::handlers::get_settings,
        crate::handlers::put_settings,
        crate::handlers::test_email,
    ),
    components(schemas(crate::dto::SettingsResponse, crate::dto::SettingsUpdate))
)]
pub struct PluginApi;
