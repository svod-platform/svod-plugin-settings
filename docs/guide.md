# Configuration and integration

[Back to overview](../README.md)

## Data flow

```mermaid
flowchart TD
    Store[SettingsRepo] --> Runtime[SettingsRuntime]
    Source[Optional SettingsSource] --> Runtime
    Admin[Optional admin API] --> Runtime
    Runtime --> Snapshot[SettingsSnapshot]
    Runtime --> Configure[Plugin.configure]
    Snapshot --> Consumers[Product and plugins]
```

The kernel defines the typed `Settings`, `EnvOverrides`, `SettingsRepo`, and `SettingsSnapshot` contracts. This crate provides the storage and lifecycle implementation.

1. The core loads saved key/value pairs and applies defaults for missing fields.
2. The optional source supplies overrides. Its values take precedence over the stored settings and are identified in `envManaged` in admin responses.
3. An update validates the input, retains stored secrets when no new value is provided, writes only non-overridden setting keys, and publishes the new effective snapshot.
4. Enabled plugins receive the effective settings through `Plugin::configure`. They can also read a cloned snapshot using `svod_kernel::settings_snapshot::current`.

The PostgreSQL implementation upserts `app_settings(key, value)`. Environment values are not copied into persistent settings. The memory backend is transient and local to the registry.

## Environment configuration

This table applies only if `SettingsEnvPlugin` is registered. Without the extension, settings come from the configured repository and defaults.

| Variable | Type / behavior |
| --- | --- |
| `ORG_NAME` | Installation display name |
| `EMAIL_ENABLED` | Boolean flag; accepts 1/true/yes/on and 0/false/no/off |
| `SMTP_HOST`, `SMTP_USERNAME`, `SMTP_FROM` | SMTP connection, authentication and sender settings |
| `SMTP_PORT` | Integer 1–65535 |
| `SMTP_SECURITY` | `none`, `starttls`, or `tls` |
| `SMTP_PASSWORD` | SMTP secret, never echoed by the settings HTTP API |
| `OIDC_ISSUER`, `OIDC_CLIENT_ID` | OIDC provider and client identity |
| `OIDC_CLIENT_SECRET` | OIDC client secret |
| `OIDC_REDIRECT_URI`, `OIDC_POST_LOGIN_URL` | OIDC callback and post-login destination |
| `WEBUI_URL`, `WEBUI_MODEL`, `WEBUI_SYSTEM_PROMPT` | Optional model gateway configuration fields |
| `WEBUI_TOKEN` | Model gateway token |

The shared settings contract also retains optional integration-specific fields for downstream consumers. The [environment source mapping](../src/handlers.rs) and [kernel settings definition](https://github.com/svod-platform/svod-kernel/blob/main/src/domain/settings.rs) are the reference for their names. This settings plugin does not implement any of those external services.

For normal strings, an unset or whitespace-only environment value means no override. Secret variables retain spaces and ignore an empty string. `EMAIL_ENABLED=false` is an explicit override, not an absent value. Invalid booleans, SMTP security modes or port numbers result in a configuration error. On reload, validation errors leave the last active snapshot and consumer configuration unchanged.

Default organization name is `SVOD`; email is disabled, SMTP port is 1025 with security mode `none`, and OIDC credentials are empty. These defaults come from the kernel and suit local development, not necessarily production. Configure secure mail transport when enabling real email delivery.

A local configuration example:

```sh
export ORG_NAME="Example service"
export EMAIL_ENABLED=false
export SMTP_HOST=localhost
export SMTP_PORT=1025
export SMTP_SECURITY=none
```

Registering only the settings core will not activate these variables.

## Admin API and update semantics

All admin endpoints require an authenticated account with the product's `admin` capability. Guests receive 401 and authenticated non-admins receive 403. When using managed sessions, send the configured CSRF header for mutation requests.

`GET /api/v1/settings` returns the effective settings in camelCase, the `envManaged` array of fields controlled by the environment, and flags such as `smtpPasswordSet` and `oidcClientSecretSet` instead of plaintext secret values.

`PUT /api/v1/settings` accepts a `SettingsUpdate` object. It is an update of the whole settings form, not a JSON merge-patch endpoint: optional non-secret fields have defaults and can be reset if omitted. Read the current settings first and preserve unrelated writable fields.

For a new installation with email disabled and no additional settings, the following minimal request is valid:

```json
{
  "orgName": "Example service",
  "emailEnabled": false,
  "smtpHost": "localhost",
  "smtpPort": 1025,
  "smtpSecurity": "none",
  "smtpUsername": "",
  "smtpFrom": ""
}
```

Omit an optional password or token field, or send an empty string, to retain the stored secret. Do not copy secret presence flags into secret fields. Locked values continue to come from the source; an update does not persist replacement values for those locked settings.

`POST /api/v1/settings/test-email` sends a test letter to the current administrator's address. Register a `Mailer` port and a user directory and configure a working mail channel first. This operation returns 400 for unavailable email configuration or a missing user address, and 502 if delivery fails. SMTP configuration alone does not provide a mail transport.

For the full JSON schema use `SettingsRuntime::schema()` (available even without the admin API), the running host's Swagger document, and [DTO source](../src/dto.rs).

## Programmatic consumers

The preferred cross-plugin read is the kernel snapshot, not a direct dependency on the settings plugin. A consumer that needs to reconfigure a client or service can implement the kernel's synchronous `Plugin::configure(&self, state, settings)` hook. Use the typed settings reference and keep the hook inexpensive.

Applications with trusted write access can call:

```rust
let response = svod_plugin_settings::SettingsRuntime::update(&state, update).await?;
```

where `update` is a validated `svod_plugin_settings::dto::SettingsUpdate` assembled from the application form. The runtime validates it before writing; write access is the caller's responsibility.

To reload storage and the installed source explicitly:

```rust
let effective = svod_plugin_settings::SettingsRuntime::reload(&state).await?;
```

This is useful after an external storage/source change. `SettingsRuntime` serializes operations within one process and invokes `configure_all` on the installed registry. For distributed deployments, the snapshots and environment source are per-process. Use the same environment policy and explicitly reload all replicas after externally changing shared settings; the runtime does not broadcast automatic invalidation to other instances. Avoid concurrent editors overwriting a whole settings form.

## Secret handling and migrations

The HTTP response is intentionally redacted, but the PostgreSQL settings table and kernel snapshot contain raw stored settings, including secrets. Restrict database access and backups, provision sensitive inputs through your deployment's secret management, and avoid logging the typed settings structure. The storage layer is not a secrets vault.

The [baseline migration](../src/schema_sql.rs) creates the settings table for a fresh database and marks an existing table as already applied. Back up the shared database before upgrading and keep the core and its extensions compatible.
