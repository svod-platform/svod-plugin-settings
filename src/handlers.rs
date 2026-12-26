//! Platform system settings (admin panel). Admin role only.
//!
//! Source of truth: DB (`app_settings`) plus env overrides (env takes precedence). Env fields are
//! read-only; edit the others in the UI.
use axum::{Json, extract::State};

use crate::dto::{SettingsResponse, SettingsUpdate};
use crate::runtime::SettingsRuntime;
use svod_kernel::AppState;
use svod_kernel::domain::access::AuthUser;
use svod_kernel::domain::settings::{EnvOverrides, Settings, SmtpSecurity};
use svod_kernel::error::{ApiResult, AppError};
use svod_kernel::session::CurrentUser;

pub(crate) fn read_environment(
    email_enabled: Option<bool>,
    smtp_port: Option<u16>,
    smtp_security: Option<SmtpSecurity>,
) -> EnvOverrides {
    use svod_kernel::config::{secret_var, str_var};

    EnvOverrides {
        org_name: str_var("ORG_NAME"),
        email_enabled,
        smtp_host: str_var("SMTP_HOST"),
        smtp_port,
        smtp_security,
        smtp_username: str_var("SMTP_USERNAME"),
        smtp_password: secret_var("SMTP_PASSWORD"),
        smtp_from: str_var("SMTP_FROM"),
        oidc_issuer: str_var("OIDC_ISSUER"),
        oidc_client_id: str_var("OIDC_CLIENT_ID"),
        oidc_client_secret: secret_var("OIDC_CLIENT_SECRET"),
        oidc_redirect_uri: str_var("OIDC_REDIRECT_URI"),
        oidc_post_login_url: str_var("OIDC_POST_LOGIN_URL"),
        mdm_webhook_token: str_var("MDM_WEBHOOK_TOKEN"),
        mdm_basic_user: str_var("MDM_BASIC_USER"),
        mdm_basic_password: secret_var("MDM_BASIC_PASSWORD"),
        esb_base_url: str_var("ESB_BASE_URL").map(|s| s.trim_end_matches('/').to_string()),
        esb_username: str_var("ESB_USERNAME"),
        esb_password: secret_var("ESB_PASSWORD"),
        esb_source_system_name: str_var("ESB_SOURCE_SYSTEM_NAME"),
        webui_url: str_var("WEBUI_URL"),
        webui_token: secret_var("WEBUI_TOKEN"),
        webui_model: str_var("WEBUI_MODEL"),
        webui_system_prompt: str_var("WEBUI_SYSTEM_PROMPT"),
    }
}

/// Effective settings from the DB and the connected source.
pub async fn effective_settings(state: &AppState) -> ApiResult<Settings> {
    SettingsRuntime::resolve(state)?.current().await
}

/// Admin section gate: guest → 401, other role → 403.
fn require_admin(user: &AuthUser) -> ApiResult<()> {
    if user.is_guest() {
        return Err(AppError::Unauthorized);
    }
    if !user.can(svod_kernel::authz::caps::ADMIN) {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

pub(crate) fn to_response(s: &Settings, env_managed: Vec<String>) -> SettingsResponse {
    SettingsResponse {
        org_name: s.org_name.clone(),
        email_enabled: s.email_enabled,
        smtp_host: s.smtp_host.clone(),
        smtp_port: s.smtp_port,
        smtp_security: s.smtp_security.into(),
        smtp_username: s.smtp_username.clone(),
        smtp_from: s.smtp_from.clone(),
        smtp_password_set: !s.smtp_password.is_empty(),
        oidc_issuer: s.oidc_issuer.clone(),
        oidc_client_id: s.oidc_client_id.clone(),
        oidc_redirect_uri: s.oidc_redirect_uri.clone(),
        oidc_post_login_url: s.oidc_post_login_url.clone(),
        oidc_client_secret_set: !s.oidc_client_secret.is_empty(),
        mdm_basic_user: s.mdm_basic_user.clone(),
        mdm_webhook_token_set: !s.mdm_webhook_token.is_empty(),
        mdm_basic_password_set: !s.mdm_basic_password.is_empty(),
        esb_base_url: s.esb_base_url.clone(),
        esb_username: s.esb_username.clone(),
        esb_source_system_name: s.esb_source_system_name.clone(),
        esb_password_set: !s.esb_password.is_empty(),
        instructions_url: s.instructions_url.clone(),
        support_email: s.support_email.clone(),
        support_phone: s.support_phone.clone(),
        support_ext: s.support_ext.clone(),
        notify_email_exclude: s.notify_email_exclude.clone(),
        webui_url: s.webui_url.clone(),
        webui_model: s.webui_model.clone(),
        webui_system_prompt: s.webui_system_prompt.clone(),
        webui_token_set: !s.webui_token.is_empty(),
        env_managed,
        warning: None,
    }
}

#[utoipa::path(
    get, path = "/api/v1/settings", tag = "settings",
    description = "System settings (org/SMTP); env fields are marked read-only (admin).",
    responses((status = 200, body = SettingsResponse), (status = 401), (status = 403))
)]
pub async fn get_settings(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> ApiResult<Json<SettingsResponse>> {
    require_admin(&user)?;
    Ok(Json(SettingsRuntime::response(&state).await?))
}

#[utoipa::path(
    put, path = "/api/v1/settings", tag = "settings",
    description = "Save system settings; environment overrides env fields (admin).",
    request_body = SettingsUpdate,
    responses(
        (status = 200, body = SettingsResponse),
        (status = 400, description = "Invalid settings", body = svod_kernel::error::ErrorBody),
        (status = 401),
        (status = 403)
    )
)]
pub async fn put_settings(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(req): Json<SettingsUpdate>,
) -> ApiResult<Json<SettingsResponse>> {
    require_admin(&user)?;
    Ok(Json(SettingsRuntime::update(&state, req).await?))
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct TestEmailResponse {
    sent: bool,
    to: String,
}

#[utoipa::path(
    post, path = "/api/v1/settings/test-email", tag = "settings",
    description = "Send a test email to the current admin (SMTP check).",
    responses(
        (status = 200, description = "Email sent", body = TestEmailResponse),
        (status = 400, description = "Email not configured / address not found", body = svod_kernel::error::ErrorBody),
        (status = 401), (status = 403),
        (status = 502, description = "SMTP send error", body = svod_kernel::error::ErrorBody)
    )
)]
pub async fn test_email(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> ApiResult<Json<TestEmailResponse>> {
    require_admin(&user)?;
    let s = effective_settings(&state).await?;
    if !state
        .get::<dyn svod_kernel::mailer::Mailer>()
        .is_some_and(|port| port.configured(&s))
    {
        return Err(AppError::BadRequest(
            "Email channel is not connected or configured".into(),
        ));
    }
    // Look up the address in the platform's people directory: the settings section should not need
    // to know where accounts come from.
    let to = svod_kernel::directory::email_of(&state, &user.sub)
        .await
        .ok_or_else(|| AppError::BadRequest("No email is set for your account".into()))?;
    let letter = svod_kernel::mailer::Letter {
        product: s.org_name.clone(),
        title: "Test email".into(),
        lead: "Email is configured. Notifications will be sent to users’ email addresses.".into(),
        action: None,
        footnote: "Email sent using the \"Send test email\" button in settings.".into(),
    };
    // On the detail page, the installation is already named in the line above the heading; in the
    // email list, without it, it's unclear where the test email came from.
    let subject = format!("{} — test email", s.org_name);
    svod_kernel::mailer::send_letter_as(&state, &s, &to, &subject, &letter)
        .await
        .map_err(|e| AppError::BadGateway(format!("SMTP: {e}")))?;
    Ok(Json(TestEmailResponse { sent: true, to }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from_db(pairs: &[(&str, &str)]) -> Settings {
        Settings::from_map(
            &pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        )
    }

    /// The section's main rule: the environment OVERRIDES the database, not the other way around.
    /// In production, use it to lock down values that cannot be changed in the admin UI.
    #[test]
    fn environment_overrides_database() {
        let mut s = from_db(&[("org_name", "From database"), ("smtp_host", "db.example")]);
        assert_eq!(s.org_name, "From database");

        EnvOverrides {
            org_name: Some("From environment".into()),
            ..Default::default()
        }
        .apply(&mut s);

        assert_eq!(s.org_name, "From environment", "env takes precedence");
        assert_eq!(
            s.smtp_host, "db.example",
            "not set in env stays from database"
        );
    }

    /// Overridden fields are read-only in the admin UI; otherwise, an admin edits and saves a value
    /// without understanding why it did not change.
    #[test]
    fn locked_keys_list_what_environment_holds() {
        let ov = EnvOverrides {
            org_name: Some("X".into()),
            oidc_issuer: Some("https://id.example".into()),
            ..Default::default()
        };
        let locked = ov.locked_keys();
        assert!(locked.contains(&"orgName".to_string()), "{locked:?}");
        assert!(locked.contains(&"oidcIssuer".to_string()), "{locked:?}");
        assert!(
            !locked.contains(&"smtpHost".to_string()),
            "not set in env stays editable"
        );
    }
}
