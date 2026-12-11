//! Certificate-based Azure identities. Only identifiers and a file path are
//! stored; the Azure CLI reads the certificate in the operator's login terminal.
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{expand, GitIdentity};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AzureBot {
    pub tenant_id: String,
    pub client_id: String,
    pub certificate: String,
}

impl AzureBot {
    pub fn checked(&self) -> Result<Self, String> {
        let id = |value: &str, name: &str| {
            uuid::Uuid::parse_str(value.trim())
                .map(|id| id.to_string())
                .map_err(|_| format!("Enter a valid {name} ID (UUID)."))
        };
        let tenant_id = id(&self.tenant_id, "Azure tenant")?;
        let client_id = id(&self.client_id, "application/client")?;
        let certificate = self.certificate.trim();
        if certificate.is_empty() || certificate.chars().any(char::is_control) {
            return Err("Choose the PEM certificate file for this bot.".into());
        }
        let path = expand(certificate);
        if !path.is_absolute() || !path.is_file() {
            return Err("The bot certificate file was not found. Choose an existing absolute path or ~/path.".into());
        }
        Ok(Self {
            tenant_id,
            client_id,
            certificate: certificate.into(),
        })
    }

    /// Direct argv, never a shell command and never certificate contents.
    pub fn login_argv(&self) -> Result<Vec<String>, String> {
        let bot = self.checked()?;
        Ok(vec![
            "az".into(),
            "login".into(),
            "--service-principal".into(),
            "--username".into(),
            bot.client_id,
            "--tenant".into(),
            bot.tenant_id,
            "--certificate".into(),
            expand(&bot.certificate).to_string_lossy().into_owned(),
            "--allow-no-subscriptions".into(),
            "--output".into(),
            "none".into(),
        ])
    }

    /// The persisted CLI identity, not a live token check. A missing, human or
    /// different bot login must not be mistaken for the requested identity.
    pub fn logged_in(&self, identity: &GitIdentity) -> bool {
        let Ok(text) =
            std::fs::read_to_string(Path::new(&identity.dir).join("azure/azureProfile.json"))
        else {
            return false;
        };
        let Ok(value) =
            serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}'))
        else {
            return false;
        };
        let Some(subscriptions) = value["subscriptions"].as_array() else {
            return false;
        };
        let current = subscriptions
            .iter()
            .find(|s| s["isDefault"] == true)
            .or_else(|| subscriptions.first());
        current.is_some_and(|s| {
            s["tenantId"]
                .as_str()
                .is_some_and(|v| v.eq_ignore_ascii_case(&self.tenant_id))
                && s["user"]["name"]
                    .as_str()
                    .is_some_and(|v| v.eq_ignore_ascii_case(&self.client_id))
                && s["user"]["type"]
                    .as_str()
                    .is_some_and(|v| v.eq_ignore_ascii_case("servicePrincipal"))
        })
    }

    /// Obtain an Azure DevOps token, but print only non-secret metadata.
    /// This tests authentication, not any organization's authorization.
    pub fn test_argv(&self) -> Vec<String> {
        vec![
            "az".into(),
            "account".into(),
            "get-access-token".into(),
            "--tenant".into(),
            self.tenant_id.clone(),
            "--resource".into(),
            super::AZURE_DEVOPS.into(),
            "--query".into(),
            "{tenant:tenant,expiresOn:expiresOn,tokenType:tokenType}".into(),
            "--output".into(),
            "json".into(),
        ]
    }
}

/// Validate before starting or restarting an agent. An exact, explicit bot
/// login terminal may run without a cache so the operator can establish it.
pub fn validate_launch(g: &GitIdentity, argv: Option<&[String]>) -> Result<(), String> {
    let Some(bot) = &g.azure_bot else {
        return Ok(());
    };
    if argv.is_some_and(|args| bot.login_argv().is_ok_and(|login| login == args))
        || bot.logged_in(g)
    {
        return Ok(());
    }
    Err(format!("Azure bot login required for ‘{}’. Open Settings → Accounts, log in with its certificate, then retry. Your personal Azure login was not used.", g.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::{git_env, Accounts, GitFields, GitService};
    use crate::{paths::Paths, testing::TempDir};
    use serde_json::json;

    fn fixture(t: &TempDir) -> (Accounts, GitIdentity) {
        let path = t.path().join("certificate with spaces.pem");
        std::fs::write(&path, "fixture-only; no certificate contents are parsed").unwrap();
        let mut list = Accounts::default();
        let g = list
            .add_git(
                &Paths::new(t.path().join("pitwall")),
                &GitFields {
                    name: "Bot".into(),
                    user_name: "Release bot".into(),
                    email: "bot@example.com".into(),
                    azure_bot: Some(AzureBot {
                        tenant_id: "11111111-1111-1111-1111-111111111111".into(),
                        client_id: "22222222-2222-2222-2222-222222222222".into(),
                        certificate: path.to_string_lossy().into_owned(),
                    }),
                    ..Default::default()
                },
            )
            .unwrap();
        (list, g)
    }
    fn cache(g: &GitIdentity, kind: &str, client: &str, tenant: &str) {
        let folder = Path::new(&g.dir).join("azure");
        std::fs::create_dir_all(&folder).unwrap();
        let value = json!({"subscriptions":[{"isDefault":true,"tenantId":tenant,"user":{"name":client,"type":kind}}]});
        std::fs::write(folder.join("azureProfile.json"), format!("\u{feff}{value}")).unwrap();
    }
    #[test]
    fn azure_bot_configuration_is_validated_and_old_identities_still_load() {
        let t = TempDir::new("azure-bot-config");
        let (list, g) = fixture(&t);
        let raw = serde_json::to_string(&list).unwrap();
        assert!(!raw.contains("fixture-only"));
        assert_eq!(serde_json::from_str::<Accounts>(&raw).unwrap(), list);
        let mut old = serde_json::to_value(&g).unwrap();
        old.as_object_mut().unwrap().remove("azureBot");
        assert!(serde_json::from_value::<GitIdentity>(old)
            .unwrap()
            .azure_bot
            .is_none());
        let mut bad = g.azure_bot.unwrap();
        bad.client_id = "not-a-client-id".into();
        assert!(bad.checked().is_err());
        bad.client_id = "22222222-2222-2222-2222-222222222222".into();
        bad.certificate = "relative.pem".into();
        assert!(bad.checked().is_err());
    }
    #[test]
    fn azure_bot_only_accepts_its_exact_cached_principal_and_tenant() {
        let t = TempDir::new("azure-bot-cache");
        let (_, g) = fixture(&t);
        let b = g.azure_bot.as_ref().unwrap();
        assert!(!b.logged_in(&g));
        for (kind, client, tenant) in [
            ("user", b.client_id.as_str(), b.tenant_id.as_str()),
            (
                "servicePrincipal",
                "33333333-3333-3333-3333-333333333333",
                b.tenant_id.as_str(),
            ),
            (
                "servicePrincipal",
                b.client_id.as_str(),
                "44444444-4444-4444-4444-444444444444",
            ),
        ] {
            cache(&g, kind, client, tenant);
            assert!(!b.logged_in(&g));
            assert!(GitService::AzureDevOps.login(&g).is_none());
        }
        cache(&g, "servicePrincipal", &b.client_id, &b.tenant_id);
        assert!(b.logged_in(&g));
        assert!(GitService::AzureDevOps
            .login(&g)
            .unwrap()
            .contains(&b.client_id));
    }
    #[test]
    fn azure_bot_login_is_explicit_argv_and_only_login_can_bypass_missing_cache() {
        let t = TempDir::new("azure-bot-argv");
        let (_, g) = fixture(&t);
        let b = g.azure_bot.as_ref().unwrap();
        let argv = b.login_argv().unwrap();
        assert!(argv.contains(&b.certificate));
        assert_eq!(argv[0..3], ["az", "login", "--service-principal"]);
        assert!(validate_launch(&g, None)
            .unwrap_err()
            .contains("personal Azure login was not used"));
        assert!(validate_launch(&g, Some(&argv)).is_ok());
        let mut other = argv;
        other[4] = "another-bot".into();
        assert!(validate_launch(&g, Some(&other)).is_err());
        assert!(validate_launch(&g, Some(&b.test_argv())).is_err());
    }
    #[test]
    fn azure_bot_environment_is_isolated_even_before_login_and_clears_inherited_pat() {
        let t = TempDir::new("azure-bot-env");
        let (_, g) = fixture(&t);
        let env = git_env(&g, false);
        let get = |key: &str| env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        assert_eq!(
            get("AZURE_CONFIG_DIR"),
            Some(Path::new(&g.dir).join("azure").to_str().unwrap())
        );
        assert_eq!(get("AZURE_DEVOPS_EXT_PAT"), Some(""));
        assert_eq!(get("GH_CONFIG_DIR"), None);
        assert!(env.iter().any(|(k, v)| k.starts_with("GIT_CONFIG_KEY_")
            && v == "credential.https://dev.azure.com.helper"));
        assert_eq!(get("GIT_AUTHOR_EMAIL"), Some("bot@example.com"));
    }
    #[test]
    fn azure_bot_read_only_test_never_requests_token_output() {
        let t = TempDir::new("azure-bot-test");
        let (_, g) = fixture(&t);
        let argv = g.azure_bot.unwrap().test_argv();
        assert_eq!(&argv[..3], ["az", "account", "get-access-token"]);
        assert_eq!(
            argv[argv.iter().position(|s| s == "--query").unwrap() + 1],
            "{tenant:tenant,expiresOn:expiresOn,tokenType:tokenType}"
        );
        assert!(!argv.iter().any(|s| s == "accessToken"));
    }
}
