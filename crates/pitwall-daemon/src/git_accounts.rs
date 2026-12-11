//! Approved Git identity setup for agents, with operator-only certificate login.
use crate::{identity::Caller, server::Server};
use pitwall_core::{
    accounts::{Accounts, AzureBot, GitFields, GitIdentity, DEFAULT},
    exec::Cmd,
    model::CreateAgentRequest,
};
use pitwall_proto::{
    code, method, AzureBotConfig, ErrorBody, GitAzureBotSet, GitIdentityCreate, GitIdentityLogin,
    GitIdentityRef, GitIdentityStatus, GitIdentityTested, Risk, ViewerPlace,
};
use serde_json::Value;
use std::{path::Path, time::Duration};

type Res = Result<Value, ErrorBody>;
fn bad(e: impl Into<String>) -> ErrorBody {
    ErrorBody::new(code::BAD_PARAMS, e)
}
fn other(e: impl Into<String>) -> ErrorBody {
    ErrorBody::new(code::OTHER, e)
}
fn ok(v: impl serde::Serialize) -> Res {
    serde_json::to_value(v).map_err(|_| other("Could not format the setup response."))
}
fn load(s: &Server) -> Result<Accounts, ErrorBody> {
    match std::fs::read(s.engine.paths().root().join("accounts.json")) {
        Ok(raw) => serde_json::from_slice(&raw).map_err(|_| {
            other("Pitwall's account configuration is invalid. No configuration was changed.")
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Accounts::default()),
        Err(_) => Err(other(
            "Pitwall's account configuration could not be read. No configuration was changed.",
        )),
    }
}
fn save(s: &Server, a: &Accounts) -> Result<(), ErrorBody> {
    a.save(s.engine.paths()).map_err(other)
}
fn bot(v: AzureBotConfig) -> Result<AzureBot, ErrorBody> {
    AzureBot {
        tenant_id: v.tenant_id,
        client_id: v.client_id,
        certificate: v.certificate,
    }
    .checked()
    .map_err(bad)
}
fn config(b: &AzureBot) -> AzureBotConfig {
    AzureBotConfig {
        tenant_id: b.tenant_id.clone(),
        client_id: b.client_id.clone(),
        certificate: b.certificate.clone(),
    }
}
fn find(a: &Accounts, key: &str) -> Result<GitIdentity, ErrorBody> {
    if let Some(g) = a.git_identity(key) {
        return Ok(g.clone());
    }
    let found: Vec<_> = a
        .git
        .iter()
        .filter(|g| g.name.eq_ignore_ascii_case(key.trim()))
        .collect();
    match found.as_slice() {
        [g] => Ok((*g).clone()),
        [] => Err(ErrorBody::new(
            code::NOT_FOUND,
            "Git identity not found. Use pitwall account list.",
        )),
        _ => Err(ErrorBody::new(
            code::CONFLICT,
            "Several Git identities have this name. Use the exact ID.",
        )),
    }
}
fn view(g: &GitIdentity) -> GitIdentityStatus {
    let present = g
        .azure_bot
        .as_ref()
        .is_some_and(|b| pitwall_core::paths::expand_tilde(&b.certificate).is_file());
    let matches = g.azure_bot.as_ref().is_some_and(|b| b.logged_in(g));
    let (state, next) = if g.azure_bot.is_none() {
        (
            "git-ready",
            "Git commit identity is ready. Assign it to a profile; Azure bot configuration is optional.",
        )
    } else if !present {
        ("needs-certificate","Choose an existing PEM certificate file. Never paste its contents into chat or CLI arguments.")
    } else if !matches {
        ("needs-login","Run account git azure-login to open the operator's certificate login terminal, then check status again.")
    } else {
        ("ready-to-test","The cached bot identity matches. Run account git azure-test to verify authentication; organization permissions are a separate check.")
    };
    GitIdentityStatus {
        id: g.id.clone(),
        name: g.name.clone(),
        user_name: g.user_name.clone(),
        email: g.email.clone(),
        azure_config_dir: Path::new(&g.dir)
            .join("azure")
            .to_string_lossy()
            .into_owned(),
        azure_bot: g.azure_bot.as_ref().map(config),
        certificate_present: present,
        cached_login_matches: matches,
        state: state.into(),
        next: next.into(),
    }
}
pub fn status(s: &Server, r: GitIdentityRef) -> Res {
    ok(view(&find(&load(s)?, &r.identity)?))
}

pub fn create(s: &Server, caller: &Caller, r: GitIdentityCreate) -> Res {
    let fields = GitFields {
        name: r.name,
        user_name: r.user_name,
        email: r.email,
        azure_bot: r.azure_bot.map(bot).transpose()?,
        ..Default::default()
    };
    for value in [&fields.name, &fields.user_name, &fields.email] {
        if value.len() > 254 || value.chars().any(char::is_control) {
            return Err(bad(
                "Identity names and email must be single-line metadata, at most 254 bytes.",
            ));
        }
    }
    fields.validate().map_err(bad)?;
    if load(s)?
        .git
        .iter()
        .any(|g| g.name.eq_ignore_ascii_case(fields.name.trim()))
    {
        return Err(ErrorBody::new(code::CONFLICT,"That Git identity name already exists. Use account list and configure the existing identity."));
    }
    let mut details=vec![format!("Git author: {} <{}>",fields.user_name,fields.email),"Adds an isolated identity; existing profiles and agents are unchanged. Certificate contents are not read or stored.".into()];
    if let Some(b) = &fields.azure_bot {
        details.extend([
            format!(
                "Azure tenant: {}; application/client: {}",
                b.tenant_id, b.client_id
            ),
            format!("Certificate file path: {}", b.certificate),
        ]);
    }
    crate::manage::approve(
        s,
        caller,
        method::GIT_IDENTITY_CREATE,
        format!("create Git identity: {}", fields.name),
        details,
        Risk::Low,
        "Nothing was created.",
    )?;
    // Reload after approval so unrelated account changes made while waiting survive.
    let mut a = load(s)?;
    let g = a.add_git(s.engine.paths(), &fields).map_err(bad)?;
    save(s, &a)?;
    ok(view(&g))
}

fn unchanged(s: &Server, before: &GitIdentity) -> Result<(Accounts, GitIdentity), ErrorBody> {
    let a = load(s)?;
    let g = find(&a, &before.id)?;
    if &g != before {
        return Err(ErrorBody::new(code::CONFLICT,"This identity changed while approval was open. Nothing was applied or started. Review its status before deciding again."));
    }
    Ok((a, g))
}
pub fn configure(s: &Server, caller: &Caller, r: GitAzureBotSet) -> Res {
    let a = load(s)?;
    let g = find(&a, &r.identity)?;
    let b = bot(r.azure_bot)?;
    let fields = GitFields {
        name: g.name.clone(),
        user_name: g.user_name.clone(),
        email: g.email.clone(),
        ssh_key: g.ssh_key.clone().unwrap_or_default(),
        azure_bot: Some(b.clone()),
    };
    fields.validate().map_err(bad)?;
    crate::manage::approve(s,caller,method::GIT_AZURE_BOT_SET,format!("configure Azure certificate bot: {}",g.name),vec![format!("Tenant: {}; application/client: {}",b.tenant_id,b.client_id),format!("Certificate file path: {}",b.certificate),format!("Used by projects: {}",a.git_projects_of(&g.id).join(", ")),"Future launches require this bot's own login. Existing agents are not restarted; certificate contents are not read or copied.".into()],Risk::High,"Nothing changed.")?;
    let (mut a, _) = unchanged(s, &g)?;
    a.edit_git(&g.id, &fields).map_err(bad)?;
    save(s, &a)?;
    ok(view(a.git_identity(&g.id).unwrap()))
}

pub fn login(s: &Server, caller: &Caller, r: GitIdentityLogin) -> Res {
    let g = find(&load(s)?, &r.identity)?;
    let b = g
        .azure_bot
        .as_ref()
        .ok_or_else(|| bad("Configure an Azure certificate bot on this identity first."))?;
    let argv = b.login_argv().map_err(bad)?;
    let backend = s.viewer.as_deref().ok_or_else(|| {
        ErrorBody::new(
            code::UNSUPPORTED,
            "This Pitwall cannot open operator terminal tiles.",
        )
    })?;
    let anchor =
        r.of.or_else(|| caller.agent.as_ref().map(|a| a.0.clone()))
            .map(|key| crate::viewer::agent_named(s, &key, " for bot login placement"))
            .transpose()?;
    let place = r.place.unwrap_or(ViewerPlace::Replace);
    let target = backend.terminal_target(anchor.as_ref().map(|a| a.id.as_str()), place)?;
    crate::manage::approve(s,caller,method::GIT_AZURE_LOGIN,format!("open Azure bot login: {}",g.name),vec![format!("Tenant: {}; application/client: {}",b.tenant_id,b.client_id),format!("Program and literal arguments: {}",serde_json::to_string(&argv).unwrap()),format!("Isolated Azure folder: {}",Path::new(&g.dir).join("azure").display()),format!("Placement: {} in {}",place.word(),target.window),"The Azure CLI reads the certificate in the operator's terminal. Input and terminal output are not returned to the agent.".into()],Risk::High,"Nothing was started.")?;
    let (_, current) = unchanged(s, &g)?;
    if current
        .azure_bot
        .as_ref()
        .unwrap()
        .login_argv()
        .map_err(bad)?
        != argv
        || backend.terminal_target(anchor.as_ref().map(|a| a.id.as_str()), place)? != target
    {
        return Err(ErrorBody::new(
            code::CONFLICT,
            "The login configuration or target moved. Nothing was started.",
        ));
    }
    crate::terminal::launch(
        s,
        CreateAgentRequest {
            name: format!("Azure login: {}", g.name),
            kind: "custom".into(),
            provider: Some("local".into()),
            account: Some(DEFAULT.into()),
            project_path: pitwall_core::paths::home().to_string_lossy().into_owned(),
            git_identity: Some(g.id),
            custom_command: Some("az".into()),
            command_argv: Some(argv),
            ..Default::default()
        },
        target,
        place,
    )
}

/// Fixed, read-only probe. It never forwards arbitrary CLI stdout/stderr.
pub fn test(s: &Server, r: GitIdentityRef) -> Res {
    let g = find(&load(s)?, &r.identity)?;
    let b = g
        .azure_bot
        .as_ref()
        .ok_or_else(|| bad("Configure an Azure certificate bot first."))?;
    pitwall_core::accounts::azure::validate_launch(&g, None).map_err(bad)?;
    let (provider, machine) = s
        .engine
        .providers()
        .target(Some("local"), None)
        .map_err(|_| other("Local execution is unavailable."))?;
    if !provider.caps().local_process {
        return Err(other("Azure certificate tests require local execution."));
    }
    let exec = provider
        .exec(&machine.id)
        .map_err(|_| other("Local execution is unavailable."))?;
    let argv = b.test_argv();
    let args: Vec<_> = argv.iter().map(String::as_str).collect();
    let env = pitwall_core::accounts::git_env(&g, false);
    let vars: Vec<_> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let result=exec.run(&Cmd::new(&args).env(&vars).timeout(Duration::from_secs(20))).map_err(|_|other("Azure authentication test could not run or timed out. Check Azure CLI and the bot login; no output or token was returned."))?;
    if !result.ok() || result.stdout.len() > 16384 {
        return Err(other("Azure authentication test failed. Use the operator login terminal to sign in again. Raw command output is withheld to protect credentials."));
    }
    unchanged(s, &g)?;
    if !b.logged_in(&g) {
        return Err(ErrorBody::new(
            code::CONFLICT,
            "The cached principal changed during the test. No authentication success was recorded.",
        ));
    }
    let value: Value = serde_json::from_slice(&result.stdout).map_err(|_| {
        other("Azure CLI returned unexpected metadata. No output or token was returned.")
    })?;
    let tenant = value["tenant"]
        .as_str()
        .filter(|v| v.eq_ignore_ascii_case(&b.tenant_id))
        .ok_or_else(|| other("The token metadata does not match this bot's tenant."))?;
    let expiry = value["expiresOn"]
        .as_str()
        .filter(|v| {
            (10..=64).contains(&v.len())
                && v.chars()
                    .all(|c| c.is_ascii_digit() || "-: .TZ+".contains(c))
        })
        .ok_or_else(|| other("Azure CLI returned unexpected expiry metadata."))?;
    let token_type = value["tokenType"]
        .as_str()
        .filter(|v| v.eq_ignore_ascii_case("Bearer"))
        .ok_or_else(|| other("Azure CLI returned an unexpected token type."))?;
    ok(GitIdentityTested {id:g.id,authenticated:true,tenant:tenant.into(),expires_on:expiry.into(),token_type:token_type.into(),text:format!("Azure bot authentication verified; token expires {expiry}. Organization and project permissions were not tested.")})
}

#[cfg(test)]
mod tests;
