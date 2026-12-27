//! Platform settings DTOs (utoipa schemas).
use serde::{Deserialize, Serialize};
use svod_kernel::domain::settings::{Settings, SmtpSecurity};
use svod_kernel::error::ApiResult;
use utoipa::ToSchema;

use crate::runtime::{parse_security, validate_port};

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum SmtpSecurityMode {
    None,
    StartTls,
    Tls,
}

impl From<SmtpSecurity> for SmtpSecurityMode {
    fn from(value: SmtpSecurity) -> Self {
        match value {
            SmtpSecurity::None => Self::None,
            SmtpSecurity::StartTls => Self::StartTls,
            SmtpSecurity::Tls => Self::Tls,
        }
    }
}

/// Platform settings for display to admins. The SMTP password is not returned; only whether one is
/// set.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SettingsResponse {
    pub org_name: String,
    pub email_enabled: bool,
    pub smtp_host: String,
    pub smtp_port: u16,
    /// SMTP encryption mode: none | starttls | tls.
    pub smtp_security: SmtpSecurityMode,
    pub smtp_username: String,
    pub smtp_from: String,
    /// SMTP password is already saved (the value is not returned).
    pub smtp_password_set: bool,

    // ── OIDC ──────────────────────────────────────────────
    pub oidc_issuer: String,
    pub oidc_client_id: String,
    pub oidc_redirect_uri: String,
    pub oidc_post_login_url: String,
    /// OIDC client secret is saved (the value is not returned).
    pub oidc_client_secret_set: bool,

    // ── MDM receiver ────────────────────────────────────────────
    pub mdm_basic_user: String,
    /// Webhook token is saved (the value is not returned).
    pub mdm_webhook_token_set: bool,
    /// Basic password is saved (the value is not returned).
    pub mdm_basic_password_set: bool,

    // ── Outbound calls to ESB ──────────────────────────────────
    pub esb_base_url: String,
    pub esb_username: String,
    pub esb_source_system_name: String,
    /// ESB password is saved (the value is not returned).
    pub esb_password_set: bool,

    // ── Public display settings (footer / help page) ──
    pub instructions_url: String,
    pub support_email: String,
    pub support_phone: String,
    pub support_ext: String,
    /// Which role-based recipients (moderators, admins) should not receive emails.
    pub notify_email_exclude: Vec<String>,

    // ── LLM microservice ─────────────────────────────────────────
    pub webui_url: String,
    pub webui_model: String,
    pub webui_system_prompt: String,
    /// LLM gateway token is saved (the value is not returned).
    pub webui_token_set: bool,

    /// Fields set through env (read-only in the admin UI): orgName, smtpHost, …
    pub env_managed: Vec<String>,
    /// Optional warning after saving (e.g. OIDC discovery).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub warning: Option<String>,
}

/// Update settings. `smtpPassword` is optional: if empty or absent, keep the existing value (so
/// saving the form does not overwrite the secret).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SettingsUpdate {
    pub org_name: String,
    pub email_enabled: bool,
    pub smtp_host: String,
    #[schema(minimum = 1, maximum = 65535)]
    pub smtp_port: u16,
    /// SMTP encryption mode: none | starttls | tls.
    #[schema(value_type = SmtpSecurityMode)]
    pub smtp_security: String,
    pub smtp_username: String,
    pub smtp_from: String,
    #[serde(default)]
    pub smtp_password: Option<String>,

    // ── OIDC ──────────────────────────────────────────────
    #[serde(default)]
    pub oidc_issuer: String,
    #[serde(default)]
    pub oidc_client_id: String,
    /// If empty or absent, keep the existing value.
    #[serde(default)]
    pub oidc_client_secret: Option<String>,
    #[serde(default)]
    pub oidc_redirect_uri: String,
    #[serde(default)]
    pub oidc_post_login_url: String,

    // ── MDM receiver ────────────────────────────────────────────
    /// If empty or absent, keep the existing value.
    #[serde(default)]
    pub mdm_webhook_token: Option<String>,
    #[serde(default)]
    pub mdm_basic_user: String,
    /// If empty or absent, keep the existing value.
    #[serde(default)]
    pub mdm_basic_password: Option<String>,

    // ── Outbound calls to ESB ──────────────────────────────────
    #[serde(default)]
    pub esb_base_url: String,
    #[serde(default)]
    pub esb_username: String,
    /// If empty or absent, keep the existing value.
    #[serde(default)]
    pub esb_password: Option<String>,
    #[serde(default)]
    pub esb_source_system_name: String,
    // Public display settings.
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

    // ── LLM microservice ─────────────────────────────────────────
    #[serde(default)]
    pub webui_url: String,
    #[serde(default)]
    pub webui_model: String,
    #[serde(default)]
    pub webui_system_prompt: String,
    /// If empty or absent, keep the existing value.
    #[serde(default)]
    pub webui_token: Option<String>,
}

impl SettingsUpdate {
    pub(crate) fn into_settings(self, saved: Settings) -> ApiResult<Settings> {
        validate_port(self.smtp_port)?;
        // An empty or absent secret leaves the existing DB value unchanged.
        let keep = |input: Option<String>, stored: String| {
            input.filter(|value| !value.is_empty()).unwrap_or(stored)
        };
        let mut notify_email_exclude: Vec<String> = self
            .notify_email_exclude
            .into_iter()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty() && !value.contains(','))
            .collect();
        notify_email_exclude.dedup();

        Ok(Settings {
            org_name: self.org_name,
            email_enabled: self.email_enabled,
            smtp_host: self.smtp_host,
            smtp_port: self.smtp_port,
            smtp_security: parse_security(&self.smtp_security)?,
            smtp_username: self.smtp_username,
            smtp_from: self.smtp_from,
            smtp_password: keep(self.smtp_password, saved.smtp_password),
            oidc_issuer: self.oidc_issuer,
            oidc_client_id: self.oidc_client_id,
            oidc_client_secret: keep(self.oidc_client_secret, saved.oidc_client_secret),
            oidc_redirect_uri: self.oidc_redirect_uri,
            oidc_post_login_url: self.oidc_post_login_url,
            mdm_webhook_token: keep(self.mdm_webhook_token, saved.mdm_webhook_token),
            mdm_basic_user: self.mdm_basic_user,
            mdm_basic_password: keep(self.mdm_basic_password, saved.mdm_basic_password),
            esb_base_url: self.esb_base_url,
            esb_username: self.esb_username,
            esb_password: keep(self.esb_password, saved.esb_password),
            esb_source_system_name: self.esb_source_system_name,
            instructions_url: self.instructions_url.trim().into(),
            support_email: self.support_email.trim().into(),
            support_phone: self.support_phone.trim().into(),
            support_ext: self.support_ext.trim().into(),
            webui_url: self.webui_url.trim().into(),
            webui_model: self.webui_model.trim().into(),
            webui_token: keep(self.webui_token, saved.webui_token),
            webui_system_prompt: self.webui_system_prompt,
            notify_email_exclude,
        })
    }
}
