//! DTO настроек платформы (utoipa-схемы).
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Настройки платформы для отображения админу. Пароль SMTP не отдаётся —
/// только признак, что он задан.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SettingsResponse {
    pub org_name: String,
    pub email_enabled: bool,
    pub smtp_host: String,
    pub smtp_port: u16,
    /// Режим шифрования SMTP: none | starttls | tls.
    pub smtp_security: String,
    pub smtp_username: String,
    pub smtp_from: String,
    /// Пароль SMTP уже сохранён (значение наружу не отдаётся).
    pub smtp_password_set: bool,

    // ── ЕЛК (OIDC) ──────────────────────────────────────────────
    pub oidc_issuer: String,
    pub oidc_client_id: String,
    pub oidc_redirect_uri: String,
    pub oidc_post_login_url: String,
    /// Client secret ЕЛК сохранён (значение наружу не отдаётся).
    pub oidc_client_secret_set: bool,

    // ── Приёмник MDM ────────────────────────────────────────────
    pub mdm_basic_user: String,
    /// Токен webhook'а сохранён (значение наружу не отдаётся).
    pub mdm_webhook_token_set: bool,
    /// Пароль Basic сохранён (значение наружу не отдаётся).
    pub mdm_basic_password_set: bool,

    // ── Исходящие вызовы в ESB ──────────────────────────────────
    pub esb_base_url: String,
    pub esb_username: String,
    pub esb_source_system_name: String,
    /// Пароль ESB сохранён (значение наружу не отдаётся).
    pub esb_password_set: bool,

    // ── Публичные настройки отображения (footer / страница помощи) ──
    pub instructions_url: String,
    pub support_email: String,
    pub support_phone: String,
    pub support_ext: String,
    /// Кому из адресатов-ролей (модераторов, администраторов) не слать письма.
    pub notify_email_exclude: Vec<String>,

    // ── LLM-микросервис ─────────────────────────────────────────
    pub webui_url: String,
    pub webui_model: String,
    pub webui_system_prompt: String,
    /// Токен LLM-шлюза сохранён (значение наружу не отдаётся).
    pub webui_token_set: bool,

    /// Поля, заданные через env (read-only в админке): orgName, smtpHost, …
    pub env_managed: Vec<String>,
    /// Необязательное предупреждение по итогам сохранения (напр. OIDC discovery).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

/// Обновление настроек. `smtpPassword` опционален: пустой/отсутствующий — оставить
/// прежний (чтобы не затирать секрет при сохранении формы).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SettingsUpdate {
    pub org_name: String,
    pub email_enabled: bool,
    pub smtp_host: String,
    pub smtp_port: u16,
    /// Режим шифрования SMTP: none | starttls | tls.
    pub smtp_security: String,
    pub smtp_username: String,
    pub smtp_from: String,
    #[serde(default)]
    pub smtp_password: Option<String>,

    // ── ЕЛК (OIDC) ──────────────────────────────────────────────
    #[serde(default)]
    pub oidc_issuer: String,
    #[serde(default)]
    pub oidc_client_id: String,
    /// Пустой/отсутствующий — оставить прежний.
    #[serde(default)]
    pub oidc_client_secret: Option<String>,
    #[serde(default)]
    pub oidc_redirect_uri: String,
    #[serde(default)]
    pub oidc_post_login_url: String,

    // ── Приёмник MDM ────────────────────────────────────────────
    /// Пустой/отсутствующий — оставить прежний.
    #[serde(default)]
    pub mdm_webhook_token: Option<String>,
    #[serde(default)]
    pub mdm_basic_user: String,
    /// Пустой/отсутствующий — оставить прежний.
    #[serde(default)]
    pub mdm_basic_password: Option<String>,

    // ── Исходящие вызовы в ESB ──────────────────────────────────
    #[serde(default)]
    pub esb_base_url: String,
    #[serde(default)]
    pub esb_username: String,
    /// Пустой/отсутствующий — оставить прежний.
    #[serde(default)]
    pub esb_password: Option<String>,
    #[serde(default)]
    pub esb_source_system_name: String,
    // Публичные настройки отображения.
    #[serde(default)]
    pub instructions_url: String,
    #[serde(default)]
    pub support_email: String,
    #[serde(default)]
    pub support_phone: String,
    #[serde(default)]
    pub support_ext: String,
    #[serde(default)]
    pub notify_email_exclude: Vec<String>,

    // ── LLM-микросервис ─────────────────────────────────────────
    #[serde(default)]
    pub webui_url: String,
    #[serde(default)]
    pub webui_model: String,
    #[serde(default)]
    pub webui_system_prompt: String,
    /// Пустой/отсутствующий — оставить прежний.
    #[serde(default)]
    pub webui_token: Option<String>,
}
