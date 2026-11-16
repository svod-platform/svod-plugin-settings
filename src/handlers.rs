//! Системные настройки платформы (админ-панель). Только для роли admin.
//!
//! Источник истины: БД (`app_settings`) + переопределения из env (env побеждает).
//! env-поля показываются read-only; правка остальных — в UI.
use std::sync::OnceLock;

use axum::{Json, extract::State};

use crate::dto::{SettingsResponse, SettingsUpdate};
use svod_kernel::AppState;
use svod_kernel::domain::access::AuthUser;
use svod_kernel::domain::settings::{EnvOverrides, Settings, SmtpSecurity};
use svod_kernel::error::{ApiResult, AppError};
use svod_kernel::session::CurrentUser;

static ENV_OVERRIDES: OnceLock<EnvOverrides> = OnceLock::new();

pub fn init_env_overrides(ov: EnvOverrides) {
    let _ = ENV_OVERRIDES.set(ov);
}

/// Переопределения настроек из окружения: заданные поля перекрывают БД и
/// показываются в админке read-only.
///
/// Разбор живёт здесь, а не в конфигурации хоста: это механизм раздела
/// настроек. Поля ЕЛК/MDM/шины проходят через него же — плагины получают их
/// уже эффективными (`Plugin::configure`).
pub fn env_overrides_from_env() -> EnvOverrides {
    use svod_kernel::config::{flag_opt, secret_var, str_var};

    EnvOverrides {
        org_name: str_var("ORG_NAME"),
        email_enabled: flag_opt("EMAIL_ENABLED"),
        smtp_host: str_var("SMTP_HOST"),
        smtp_port: str_var("SMTP_PORT").and_then(|v| v.trim().parse().ok()),
        smtp_security: str_var("SMTP_SECURITY").map(|v| SmtpSecurity::parse(v.trim())),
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

fn overrides() -> EnvOverrides {
    ENV_OVERRIDES.get().cloned().unwrap_or_default()
}

/// Эффективные настройки: БД + env-переопределения (env побеждает).
/// Используется и админ-эндпоинтами, и отправкой почты.
pub async fn effective_settings(state: &AppState) -> ApiResult<Settings> {
    effective_from(
        state
            .require::<dyn svod_kernel::domain::repository::SettingsRepo>()
            .as_ref(),
    )
    .await
}

/// То же, но от самого хранилища — нужно на старте, когда реестр служб ещё
/// собирается и состояния приложения нет.
pub async fn effective_from(
    repo: &dyn svod_kernel::domain::repository::SettingsRepo,
) -> ApiResult<Settings> {
    let mut s = Settings::from_map(&repo.get_settings().await?);
    overrides().apply(&mut s);
    Ok(s)
}

/// Раздать изменившиеся настройки плагинам (`Plugin::configure`): ЕЛК, MDM и
/// шина переинициализируются из них на лету.
///
/// Раньше здесь звался отдельный шов ядра `settings_hook` — его никто не
/// закрывал с тех пор, как появился `configure`, то есть настройки сохранялись,
/// а интеграции молча оставались прежними до перезапуска.
fn apply_integrations(state: &AppState, eff: &Settings) -> Option<String> {
    match state.get::<svod_kernel::plugin::PluginRegistry>() {
        Some(reg) => {
            reg.configure_all(state, eff);
            None
        }
        None => None,
    }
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

fn to_response(s: &Settings) -> SettingsResponse {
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
        // Поля, заданные через env — фронт делает их read-only.
        env_managed: overrides().locked_keys(),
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
    Ok(Json(to_response(&effective_settings(&state).await?)))
}

#[utoipa::path(
    put, path = "/api/v1/settings", tag = "settings",
    description = "Сохранить системные настройки; env-поля перекрываются окружением (admin).",
    request_body = SettingsUpdate,
    responses((status = 200, body = SettingsResponse), (status = 401), (status = 403))
)]
pub async fn put_settings(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(req): Json<SettingsUpdate>,
) -> ApiResult<Json<SettingsResponse>> {
    require_admin(&user)?;
    let current = effective_settings(&state).await?;
    // Пустой/отсутствующий секрет — сохраняем прежний (не затираем).
    let keep = |input: Option<String>, cur: String| match input {
        Some(p) if !p.is_empty() => p,
        _ => cur,
    };
    let mut next = Settings {
        org_name: req.org_name,
        email_enabled: req.email_enabled,
        smtp_host: req.smtp_host,
        smtp_port: req.smtp_port,
        smtp_security: SmtpSecurity::parse(&req.smtp_security),
        smtp_username: req.smtp_username,
        smtp_from: req.smtp_from,
        smtp_password: keep(req.smtp_password, current.smtp_password),
        oidc_issuer: req.oidc_issuer,
        oidc_client_id: req.oidc_client_id,
        oidc_client_secret: keep(req.oidc_client_secret, current.oidc_client_secret),
        oidc_redirect_uri: req.oidc_redirect_uri,
        oidc_post_login_url: req.oidc_post_login_url,
        mdm_webhook_token: keep(req.mdm_webhook_token, current.mdm_webhook_token),
        mdm_basic_user: req.mdm_basic_user,
        mdm_basic_password: keep(req.mdm_basic_password, current.mdm_basic_password),
        esb_base_url: req.esb_base_url,
        esb_username: req.esb_username,
        esb_password: keep(req.esb_password, current.esb_password),
        esb_source_system_name: req.esb_source_system_name,
        instructions_url: req.instructions_url.trim().to_string(),
        support_email: req.support_email.trim().to_string(),
        support_phone: req.support_phone.trim().to_string(),
        support_ext: req.support_ext.trim().to_string(),
        webui_url: req.webui_url.trim().to_string(),
        webui_token: keep(req.webui_token, current.webui_token),
        webui_model: req.webui_model.trim().to_string(),
        webui_system_prompt: req.webui_system_prompt,
        notify_email_exclude: {
            // Хранится строкой через запятую: запятая в логине сломала бы список.
            let mut v: Vec<String> = req
                .notify_email_exclude
                .iter()
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty() && !x.contains(','))
                .collect();
            v.dedup();
            v
        },
    };
    state
        .require::<dyn svod_kernel::domain::repository::SettingsRepo>()
        .put_settings(next.to_pairs())
        .await?;
    // env-поля всё равно перекрывают — отражаем это в ответе и при reinit.
    overrides().apply(&mut next);
    // Обновляем снимок: его читают почта, интерфейс и интеграции — им не нужно
    // знать про раздел настроек, только про снимок в реестре.
    if let Some(snap) = state.get::<svod_kernel::settings_snapshot::SettingsSnapshot>() {
        snap.set(next.clone());
    }
    // Переинициализируем интеграции (MDM/ESB/ЕЛК) из новых эффективных настроек.
    let warning = apply_integrations(&state, &next);
    let mut resp = to_response(&next);
    resp.warning = warning;
    Ok(Json(resp))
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

    /// Пустое значение в окружении = «не задано»: иначе пустая переменная в
    /// docker-compose молча стирает настройку из базы.
    #[test]
    fn empty_environment_value_is_absent_not_empty() {
        unsafe {
            std::env::set_var("ORG_NAME", "   ");
            std::env::set_var("SMTP_HOST", "");
        }
        let ov = env_overrides_from_env();
        assert!(ov.org_name.is_none(), "пробелы — не значение");
        assert!(ov.smtp_host.is_none(), "пустая строка — не значение");
        unsafe {
            std::env::remove_var("ORG_NAME");
            std::env::remove_var("SMTP_HOST");
        }
    }
}
