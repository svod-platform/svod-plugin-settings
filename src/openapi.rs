//! Описание поверхности плагина настроек.
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    paths(
        crate::handlers::get_settings,
        crate::handlers::put_settings,
        crate::handlers::test_email,
    ),
    components(schemas(crate::dto::SettingsResponse, crate::dto::SettingsUpdate))
)]
pub struct PluginApi;
