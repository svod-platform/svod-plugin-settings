//! Description of the settings plugin surface.
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    // A spec section describes whose routes they are; the host should not need to know the names of
    // other sections.
    tags(
        (name = "settings", description = "System settings (admin)"),
    ),
    paths(
        crate::handlers::get_settings,
        crate::handlers::put_settings,
        crate::handlers::test_email,
    ),
    components(schemas(
        crate::dto::SettingsResponse,
        crate::dto::SettingsUpdate,
        crate::dto::SmtpSecurityMode,
        crate::handlers::TestEmailResponse,
    ))
)]
pub struct PluginApi;
