// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later

//! `legifrance-mcp`: an MCP server over stdio for the Légifrance API.

use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use legifrance_mcp::{Api, Credentials, Legifrance, Settings, Texts};
use rmcp::ServiceExt;

/// MCP server (stdio) for the public Légifrance API of the PISTE portal.
///
/// The credentials of the PISTE application come from the environment variables
/// LEGIFRANCE_CLIENT_ID and LEGIFRANCE_CLIENT_SECRET (names can be changed in the
/// settings).
#[derive(Parser)]
#[command(version)]
struct Args {
    /// TOML file with the settings to change; the other settings keep their default
    /// value (see `--print-settings`). A list or a list of tables (such as `[[get]]`)
    /// in the file replaces the whole default list.
    #[arg(long, value_name = "FILE")]
    settings: Option<PathBuf>,
    /// TOML file with the texts for the model to change (see `--print-texts`).
    #[arg(long, value_name = "FILE")]
    texts: Option<PathBuf>,
    /// Print the default settings, with their explanations, and stop.
    #[arg(long)]
    print_settings: bool,
    /// Print the default texts for the model and stop.
    #[arg(long)]
    print_texts: bool,
    /// Check the settings, the texts and the credentials: get a token, call the route
    /// `check_route` of the settings, and stop.
    #[arg(long)]
    check: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    if args.print_settings {
        print!("{}", legifrance_mcp::config::DEFAULT_SETTINGS);
        return Ok(());
    }
    if args.print_texts {
        print!("{}", legifrance_mcp::config::DEFAULT_TEXTS);
        return Ok(());
    }
    let settings = Settings::load(args.settings.as_deref())?;
    let texts = Texts::load(args.texts.as_deref())?;
    let credentials = Credentials::from_env(&settings);
    if credentials.is_none() {
        eprintln!(
            "legifrance-mcp: {} or {} is not set; every call will fail",
            settings.client_id_env, settings.client_secret_env
        );
    }
    let api = Api::new(settings, credentials)?;
    if args.check {
        return check(api).await;
    }
    let service = Legifrance::new(api, texts)
        .serve(rmcp::transport::stdio())
        .await?;
    service.waiting().await?;
    Ok(())
}

/// Gets a token and calls `check_route` with `check_body` (settings).
async fn check(api: Api) -> Result<()> {
    let route = api.settings().check_route.clone();
    let body = api.settings().check_body.clone();
    let answer = api
        .post(&route, &body)
        .await
        .map_err(|e| anyhow::anyhow!("check failed: {e}"))?;
    let keys = answer
        .as_object()
        .map(|o| o.keys().cloned().collect::<Vec<_>>().join(", "))
        .unwrap_or_default();
    println!("legifrance-mcp: check passed (answer with: {keys})");
    Ok(())
}
