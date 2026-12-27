# svod-plugin-settings

Persistent and runtime configuration for [SVOD](https://github.com/svod-platform). Store installation settings, layer optional environment overrides over saved values, expose a shared in-process snapshot, and deliver configuration updates to enabled plugins.

## Components

| Module | Plugin ID | Purpose |
| --- | --- | --- |
| `SettingsPlugin::core()` | `settings` | `SettingsRepo`, migrations, configuration validation, snapshot and runtime |
| `SettingsEnvPlugin` | `settings-env` | Optional read-only environment overrides |
| `SettingsAdminPlugin` | `settings-admin` | Administrator HTTP API, OpenAPI schemas and email delivery test |

The core does not read environment variables or expose an HTTP admin API by itself. Either extension can be registered independently after the core.

## Integration

Version 0.4.0, compatible with kernel 0.4. The plugin needs the host's `Storage` port. It supports PostgreSQL persistence through its own `app_settings` table, or in-memory settings for a development/test installation. The admin interface also relies on the host's current-user extraction and application role model; use a session provider such as [svod-plugin-auth](https://github.com/svod-platform/svod-plugin-auth).

The repositories use sibling source checkouts:

```sh
git clone https://github.com/svod-platform/svod-kernel.git
git clone https://github.com/svod-platform/svod-tracing.git
git clone https://github.com/svod-platform/svod-plugin-settings.git
```

Add the local dependency to your application's manifest:

```toml
svod-plugin-settings = { version = "0.4", path = "../svod-plugin-settings" }
```

In your `Product::plugins()` method, choose which modules to include:

```rust
use svod_kernel::plugin::Plugin;
use svod_plugin_settings::{SettingsAdminPlugin, SettingsEnvPlugin, SettingsPlugin};

fn plugins(&self) -> Vec<Box<dyn Plugin>> {
    vec![
        Box::new(SettingsPlugin::core()),
        Box::new(SettingsEnvPlugin),
        Box::new(SettingsAdminPlugin),
        // Other product and authentication plugins.
    ]
}
```

The host applies migrations and initializes the shared snapshot before configuring consumers. A plugin that reads settings need not depend on this crate directly:

```rust
let settings = svod_kernel::settings_snapshot::current(&state);
let organization = settings.org_name;
```

The kernel's `current` function returns defaults if the snapshot is absent. Use `SettingsRuntime::update(&state, update)` from trusted application code to save settings and notify consumers, or `SettingsRuntime::reload(&state)` to explicitly reread storage and the source. The programmatic update caller is responsible for checking access.

## Admin API

With `SettingsAdminPlugin` registered, these paths are mounted under `/api/v1` in the SVOD host.

| Method and path | Description |
| --- | --- |
| `GET /settings` | Effective configuration, read-only environment fields and secret presence flags |
| `PUT /settings` | Save application settings, update the snapshot and configure plugins |
| `POST /settings/test-email` | Send a test letter to the administrator's email if the required mail and directory ports are available |

The [configuration and integration guide](docs/guide.md) covers precedence, accepted settings, validation, API update semantics and multi-instance operation.

## Development

Use current stable Rust (edition 2024) with libpq development headers (`libpq-dev` on Debian/Ubuntu). From the crate directory, with kernel and tracing in sibling directories:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
```

See the [SVOD workspace setup and dependency map](https://github.com/svod-platform/.github/blob/main/docs/workspace.md) for the full source checkout.

## License

Licensed under the [Apache License 2.0](LICENSE). See [NOTICE](NOTICE) for attribution.

Applications built on SVOD may optionally include the attribution **Powered by SVOD**.
