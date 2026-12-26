# svod-plugin-settings

Реализация за портом платформы. Совместимость с ядром объявлена в паспорте
(`PluginManifest`) и проверяется на старте, а не в проде.

Крейт использует соседний `../svod-kernel` версии `0.4`.

`SettingsPlugin::core()` подключает `SettingsRepo`, миграции и снимок из БД
без HTTP-админки и чтения переменных окружения. `SettingsRuntime::schema()`
возвращает схемы записи и ответа. `SettingsRuntime::update(&state, update)`
проверяет и сохраняет настройки, обновляет снимок и передаёт новые значения
включённым плагинам.

Чтобы подключить переменные окружения, зарегистрируйте `SettingsEnvPlugin`
после `SettingsPlugin::core()`. Заданные поля перекрывают БД, но не
записываются вместо сохранённых значений. `SettingsRuntime::reload(&state)`
повторно читает БД и подключённый источник. При ошибке действующий снимок
сохраняется.

Зарегистрируйте `SettingsAdminPlugin` после ядра, если нужны `GET` и `PUT`
`/api/v1/settings`, `POST /api/v1/settings/test-email` и их описание в OpenAPI.
HTTP-админка не требует `SettingsEnvPlugin`.
