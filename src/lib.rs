// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later

//! MCP server for the public Légifrance API of the PISTE portal.

pub mod api;
pub mod config;
pub mod server;

pub use api::{Api, Credentials};
pub use config::{Settings, Texts};
pub use server::Legifrance;
