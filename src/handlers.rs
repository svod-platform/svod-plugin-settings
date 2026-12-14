//! Системные настройки платформы (админ-панель). Только для роли admin.
//!
//! Источник истины: БД (`app_settings`) + переопределения из env (env побеждает).
//! env-поля показываются read-only; правка остальных — в UI.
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

/// Эффективные настройки из БД и подключённого источника.
pub async fn effective_settings(state: &AppState) -> ApiResult<Settings> {
    SettingsRuntime::resolve(state)?.current().await
}

/// Гейт админ-раздела: гость → 401, иная роль → 403.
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
        smtp_security: s.smtp_security.as_str().to_string(),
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
    description = "Системные настройки (org/SMTP); env-поля помечены как read-only (admin).",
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
    description = "Сохранить системные настройки; env-поля перекрываются окружением (admin).",
    request_body = SettingsUpdate,
    responses(
        (status = 200, body = SettingsResponse),
        (status = 400, description = "Некорректные настройки", body = svod_kernel::error::ErrorBody),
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

#[utoipa::path(
    post, path = "/api/v1/settings/test-email", tag = "settings",
    description = "Отправить тестовое письмо текущему админу (проверка SMTP).",
    responses(
        (status = 200, description = "Письмо отправлено"),
        (status = 400, description = "Email не настроен / адрес не найден", body = svod_kernel::error::ErrorBody),
        (status = 401), (status = 403),
        (status = 502, description = "Ошибка отправки SMTP", body = svod_kernel::error::ErrorBody)
    )
)]
pub async fn test_email(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> ApiResult<Json<serde_json::Value>> {
    require_admin(&user)?;
    let s = effective_settings(&state).await?;
    if !s.email_configured() {
        return Err(AppError::BadRequest(
            "Email-канал не настроен: включите его и заполните хост и адрес отправителя".into(),
        ));
    }
    // Адрес берём из справочника людей платформы: раздел настроек не должен
    // знать, откуда берутся учётки.
    let to = svod_kernel::directory::email_of(&state, &user.sub)
        .await
        .ok_or_else(|| AppError::BadRequest("Для вашей учётки не задан email".into()))?;
    let letter = svod_kernel::mailer::Letter {
        product: s.org_name.clone(),
        title: "Тестовое письмо".into(),
        lead: "Если вы видите это письмо, почта настроена правильно: уведомления будут \
               приходить на адреса пользователей."
            .into(),
        action: None,
        footnote: "Письмо отправлено кнопкой «Отправить тестовое письмо» в настройках.".into(),
    };
    // В карточке установка уже названа строкой над заголовком, а в списке
    // писем без неё непонятно, откуда тестовое.
    let subject = format!("{} — тестовое письмо", s.org_name);
    svod_kernel::mailer::send_letter_as(&state, &s, &to, &subject, &letter)
        .await
        .map_err(|e| AppError::BadGateway(format!("SMTP: {e}")))?;
    Ok(Json(serde_json::json!({ "sent": true, "to": to })))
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

    /// Главное правило раздела: окружение ПЕРЕКРЫВАЕТ базу, а не наоборот.
    /// В проде им закрепляют то, что нельзя менять из админки.
    #[test]
    fn environment_overrides_database() {
        let mut s = from_db(&[("org_name", "Из базы"), ("smtp_host", "db.example")]);
        assert_eq!(s.org_name, "Из базы");

        EnvOverrides {
            org_name: Some("Из окружения".into()),
            ..Default::default()
        }
        .apply(&mut s);

        assert_eq!(s.org_name, "Из окружения", "env побеждает");
        assert_eq!(
            s.smtp_host, "db.example",
            "не заданное в env остаётся из базы"
        );
    }

    /// Перекрытые поля показываются в админке только для чтения — иначе
    /// администратор правит значение, сохраняет и не понимает, почему не
    /// изменилось.
    #[test]
    fn locked_keys_list_what_environment_holds() {
        let ov = EnvOverrides {
            org_name: Some("X".into()),
            oidc_issuer: Some("https://elk".into()),
            ..Default::default()
        };
        let locked = ov.locked_keys();
        assert!(locked.contains(&"orgName".to_string()), "{locked:?}");
        assert!(locked.contains(&"oidcIssuer".to_string()), "{locked:?}");
        assert!(
            !locked.contains(&"smtpHost".to_string()),
            "не заданное в env остаётся редактируемым"
        );
    }
}
