# svod-plugin-settings

Implementation behind the platform port. Compatibility with the core is declared in the manifest
(`PluginManifest`) and checked at startup, not in production.

The crate uses the sibling `../svod-kernel` version `0.4`.

`SettingsPlugin::core()` wires up `SettingsRepo`, migrations, and a snapshot from the database
without an HTTP admin interface or reading environment variables. `SettingsRuntime::schema()`
returns the write and response schemas. `SettingsRuntime::update(&state, update)`
validates and saves settings, updates the snapshot, and passes the new values
to enabled plugins.

To connect environment variables, register `SettingsEnvPlugin`
after `SettingsPlugin::core()`. Specified fields override the database but are not
written in place of saved values. `SettingsRuntime::reload(&state)`
rereads the database and the connected source. If an error occurs, the active snapshot
is preserved.

Register `SettingsAdminPlugin` after the core if you need `GET` and `PUT`
`/api/v1/settings`, `POST /api/v1/settings/test-email`, and their OpenAPI description.
The HTTP admin interface does not require `SettingsEnvPlugin`.

## License

Licensed under the [Apache License 2.0](LICENSE). See [NOTICE](NOTICE) for attribution.

Applications built on SVOD may optionally include the attribution **Powered by SVOD**.
