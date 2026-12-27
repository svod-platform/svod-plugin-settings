//! Plugin tables: the plugin brings them along.
//!
//! Previously, the DDL lived in the product's shared migrations directory, making the plugin
//! non-self-contained. A new platform project had to copy all the unrelated migrations, including
//! tables it did not need.
//!
//! **Existing installations are untouched.** The first migration uses a marker: if the table
//! already exists (created by shared migrations), it is marked as applied and NOT run. In a new
//! project with no tables, the plugin creates them itself—that is the reason for this move.
use svod_kernel::migrations::Migration;

/// Platform configuration.
pub const MIGRATIONS: &[Migration] = &[Migration::baseline(
    "2026-07-26-000000_settings_tables",
    "app_settings",
    "CREATE TABLE app_settings (
    key text NOT NULL,
    value text NOT NULL
);
ALTER TABLE ONLY app_settings
    ADD CONSTRAINT app_settings_pkey PRIMARY KEY (key);",
)];
