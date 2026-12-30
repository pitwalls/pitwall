//! Agentworks machine administration. Only fixed arguments are accepted,
//! every change gets its own approval, and raw provider output stays local.

use std::time::Duration;

use pitwall_core::exec::{Cmd, Exec, LocalExec, Out};
use pitwall_core::provider::ProviderId;
use pitwall_proto::{
    code, method, ErrorBody, MachineChoices, MachineOperation as Op, MachineReport, Risk,
};

use crate::approvals::{Approvals, Ask, Decision};
use crate::{Caller, Server};

type Result<T> = std::result::Result<T, ErrorBody>;

fn bad(message: &str) -> ErrorBody {
    ErrorBody::new(code::BAD_PARAMS, message)
}

fn valid_name(name: &str) -> bool {
    let alnum = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    let bytes = name.as_bytes();
    (1..=64).contains(&bytes.len())
        && alnum(bytes[0])
        && alnum(bytes[bytes.len() - 1])
        && bytes.iter().all(|&c| alnum(c) || matches!(c, b'-' | b'_'))
}

/// Use the 0.22 VM DNS label constraint for creation. Existing VM names
/// can predate the restriction on underscores and repeated hyphens.
fn validate(name: &str, create: bool) -> Result<()> {
    if !valid_name(name)
        || (create && (name.len() > 38 || name.contains('_') || name.contains("--")))
    {
        return Err(bad("Use lowercase letters, digits and single hyphens for VM names. Begin and end with a letter or digit. New names are at most 38 characters."));
    }
    Ok(())
}

struct Plan<'a> {
    args: Vec<&'a str>,
    message: String,
    /// None only for a local inventory or connection verification.
    approval: Option<(String, Vec<String>)>,
}

fn plan(op: &Op) -> Result<Plan<'_>> {
    let (verb, name, effect) = match op {
        Op::Preflight => return Ok(Plan {
            args: vec!["resource", "list", "--kind", "vm-site,vm-template,admin-template", "--output", "json"],
            message: String::new(),
            approval: None,
        }),
        Op::Verify { name } => {
            validate(name, false)?;
            return Ok(Plan {
                args: vec!["vm", "verify-connection", name],
                message: format!("Agentworks verified the admin connection to {name}."),
                approval: None,
            });
        }
        Op::Create { name, .. } => ("create", name, "Provisions and initializes a VM. Its site may charge for resources."),
        Op::Start { name } => ("start", name, "Starts the VM and may incur charges."),
        Op::Stop { name } => ("stop", name, "Interrupts programs and sessions running on this VM."),
        Op::Backup { name } => ("backup", name, "Backs up the VM, including its files, workspaces and agents. Backups may contain sensitive data."),
        Op::ImportHostKeys { name } => ("import-host-keys", name, "Imports existing trusted host keys from known_hosts and rewrites managed SSH entries."),
        Op::Recover { name } => ("recover", name, "May start the VM and repair SSH, Python and Tailscale access."),
        Op::Reinit { name, .. } => ("reinit", name, "Reapplies VM configuration and access rules. This may interrupt existing sessions."),
        Op::Delete { name, confirm } => {
            if name != confirm {
                return Err(bad("To request deletion, repeat the exact VM name with --confirm NAME."));
            }
            ("delete", name, "Permanently deletes the VM and its data. This cannot be undone. Dependent resources will not be force-deleted.")
        }
    };
    validate(name, matches!(op, Op::Create { .. }))?;
    let mut args = vec!["vm", verb, name.as_str()];
    let mut details = vec![effect.to_owned()];
    if let Op::Create {
        site,
        template,
        admin_template,
        ..
    } = op
    {
        for (flag, choice) in [
            ("--site", site),
            ("--template", template),
            ("--admin-template", admin_template),
        ] {
            if let Some(value) = choice {
                if !valid_name(value) {
                    return Err(bad(
                        "Choose a site or template name from pitwall machine preflight.",
                    ));
                }
                args.extend([flag, value]);
            }
        }
        details.push("Agentworks selects defaults for omitted sites and templates.".into());
    }
    if let Op::Create { accept_routes, .. } | Op::Reinit { accept_routes, .. } = op {
        if *accept_routes {
            args.push("--accept-routes");
            details
                .push("Accept Tailscale subnet routes, including future approved routes.".into());
        } else {
            args.push("--no-accept-routes");
            details.push("Do not accept Tailscale subnet routes.".into());
        }
    }
    if matches!(op, Op::Delete { .. }) {
        // This only runs after an explicit, single-use approval in Pitwall.
        args.push("--yes");
    }
    details.push(format!("agw --non-interactive {}", args.join(" ")));
    let summary = format!("{verb} Agentworks VM \"{name}\"");
    Ok(Plan {
        args,
        message: format!("Agentworks completed {verb} for {name}."),
        approval: Some((summary, details)),
    })
}

fn choices(raw: &[u8]) -> Result<MachineChoices> {
    let invalid = || {
        ErrorBody::new(
            code::OTHER,
            "Agentworks returned an unexpected resource list. Check agw --version and agw doctor.",
        )
    };
    let value: serde_json::Value = serde_json::from_slice(raw).map_err(|_| invalid())?;
    let rows = value
        .pointer("/data/resources")
        .and_then(|v| v.as_array())
        .ok_or_else(invalid)?;
    let mut choices = MachineChoices::default();
    for row in rows {
        if row["disabled"].as_bool().unwrap_or(false) || !row["not_ready_reason"].is_null() {
            continue;
        }
        let Some(name) = row["name"].as_str().filter(|s| valid_name(s)) else {
            continue;
        };
        match row["kind"].as_str() {
            Some("vm-site") => choices.sites.push(name.into()),
            Some("vm-template") => choices.templates.push(name.into()),
            Some("admin-template") => choices.admin_templates.push(name.into()),
            _ => {}
        }
    }
    Ok(choices)
}

fn compatible(version: &str) -> bool {
    let mut parts = version.split('.');
    let major = parts.next().and_then(|n| n.parse::<u32>().ok());
    let minor = parts.next().and_then(|n| n.parse::<u32>().ok());
    matches!((major, minor), (Some(0), Some(22..)) | (Some(1..), Some(_)))
}

fn execute(
    plan: Plan<'_>,
    caller: &Caller,
    approvals: &Approvals,
    version: &str,
    run: impl FnOnce(&[&str], Duration) -> Result<Out>,
) -> Result<MachineReport> {
    if !compatible(version) {
        return Err(ErrorBody::new(code::UNSUPPORTED, format!(
            "Agentworks {version} detected. VM setup needs 0.22.0 or newer. Back up your state and follow the Agentworks upgrade guides before migrating existing VMs."
        )));
    }
    let timeout = if let Some((summary, details)) = plan.approval {
        let decision = approvals.ask(Ask {
            action: method::MACHINE_OPERATE.into(),
            summary,
            details,
            requester: caller.requester(),
            caller_key: caller.key(),
            risk: Risk::High,
        });
        match decision {
            Decision::Allowed => {}
            Decision::TimedOut => {
                return Err(ErrorBody::new(
                    code::APPROVAL_TIMEOUT,
                    "VM approval expired. Nothing was run.",
                ))
            }
            Decision::Denied | Decision::Remembered => {
                return Err(ErrorBody::new(
                    code::DENIED,
                    "VM action not approved. Nothing was run.",
                ))
            }
        }
        Duration::from_secs(3600)
    } else {
        Duration::from_secs(60)
    };
    let out = run(&plan.args, timeout)?;
    if !out.ok() {
        // Provisioning and plugin output may include keys, private paths or
        // pasted credential material. Classify locally, never echo it to IPC.
        let error = out.stderr_text().to_ascii_lowercase();
        let hint = if error.contains("configuration file not found") {
            "Run agw config init, configure a VM site, then run agw doctor."
        } else if error.contains("host key") || error.contains("host-key") {
            "Check the VM host key. Import an existing trusted key with pitwall machine import-host-keys NAME or verify its fingerprint interactively in Agentworks."
        } else if error.contains("tailscale") {
            "Check Tailscale connectivity and run agw doctor."
        } else if error.contains("not found") {
            "Check the VM and template names with pitwall machine list and pitwall machine preflight."
        } else {
            "Run agw doctor and check the VM state before retrying. Interactive setup or authentication may be required."
        };
        return Err(ErrorBody::new(
            code::OTHER,
            format!(
                "Agentworks {} {} failed (exit {}). {hint}",
                plan.args[0], plan.args[1], out.status
            ),
        ));
    }
    let mut report = MachineReport {
        version: Some(version.into()),
        message: plan.message,
        choices: None,
    };
    if plan.args[0] == "resource" {
        let ready = choices(&out.stdout)?;
        report.message = if ready.sites.is_empty() {
            format!(
                "Agentworks {version} has no ready VM site. Configure a site and run agw doctor."
            )
        } else {
            format!("Agentworks {version} listed the following ready resources.")
        };
        report.choices = Some(ready);
    }
    Ok(report)
}

pub(crate) fn operate(s: &Server, caller: &Caller, op: Op) -> Result<MachineReport> {
    let plan = plan(&op)?;
    let id = ProviderId::new("agw");
    let providers = s.engine.providers();
    let provider = providers.get(&id).map_err(|_| {
        ErrorBody::new(
            code::UNSUPPORTED,
            "This Pitwall has no Agentworks provider.",
        )
    })?;
    let executable = provider.platform_executable().map_err(|_| {
        ErrorBody::new(
            code::NOT_FOUND,
            "Install agentworks-cli 0.22.0 or newer, put agw on PATH and restart Pitwall.",
        )
    })?;
    let version = provider.version().ok_or_else(|| {
        ErrorBody::new(
            code::OTHER,
            "Cannot read the Agentworks version. Check agw --version and restart Pitwall.",
        )
    })?;
    let invalidate = plan.approval.is_some();
    execute(plan, caller, &s.approvals, &version, |args, timeout| {
        let mut argv = vec![executable.as_str(), "--non-interactive"];
        argv.extend_from_slice(args);
        let result = LocalExec.run(&Cmd::new(&argv).timeout(timeout));
        // A partial failure can also add a VM to the provider's database.
        if invalidate {
            providers.invalidate_machines(&id);
        }
        result.map_err(|_| {
            ErrorBody::new(
                code::OTHER,
                "Agentworks could not finish. Check agw doctor and the VM state before retrying.",
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pitwall_proto::ApprovalAnswer;
    use serde_json::json;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    fn create() -> Op {
        Op::Create {
            name: "dev-01".into(),
            site: Some("local".into()),
            template: Some("work".into()),
            admin_template: Some("team_admin".into()),
            accept_routes: false,
        }
    }

    #[test]
    fn agentworks_022_flags_are_structured_and_routes_are_opt_in() {
        assert_eq!(
            plan(&create()).unwrap().args,
            [
                "vm",
                "create",
                "dev-01",
                "--site",
                "local",
                "--template",
                "work",
                "--admin-template",
                "team_admin",
                "--no-accept-routes"
            ]
        );
        let reinit = Op::Reinit {
            name: "dev".into(),
            accept_routes: true,
        };
        assert_eq!(
            plan(&reinit).unwrap().args,
            ["vm", "reinit", "dev", "--accept-routes"]
        );
        let delete = Op::Delete {
            name: "dev".into(),
            confirm: "dev".into(),
        };
        assert_eq!(
            plan(&delete).unwrap().args,
            ["vm", "delete", "dev", "--yes"]
        );
        let verify = Op::Verify { name: "dev".into() };
        let p = plan(&verify).unwrap();
        assert_eq!(p.args, ["vm", "verify-connection", "dev"]);
        assert!(p.approval.is_none());
    }

    #[test]
    fn reject_invalid_and_unconfirmed_requests_before_they_reach_agw() {
        for name in ["", "--all", "a b", "a\nb", "one;two", "vm/../../file"] {
            assert!(plan(&Op::Start { name: name.into() }).is_err());
        }
        for name in ["test_01".to_owned(), "vm--02".into(), "a".repeat(39)] {
            let mut op = create();
            if let Op::Create { name: n, .. } = &mut op {
                *n = name;
            }
            assert!(plan(&op).is_err());
        }
        assert!(plan(&Op::Delete {
            name: "dev".into(),
            confirm: "other".into()
        })
        .is_err());
        assert!(serde_json::from_value::<Op>(
            json!({"action":"delete","name":"vm","confirm":"vm","force":true})
        )
        .is_err());
        assert!(serde_json::from_value::<Op>(
            json!({"action":"create","name":"vm","spec":"injected"})
        )
        .is_err());
    }

    #[test]
    fn every_machine_change_has_its_own_high_risk_gate_and_denial_runs_nothing() {
        let approvals = Approvals::new(Duration::from_secs(2));
        let pending = Arc::downgrade(&approvals);
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        approvals.on_change(move |items| {
            if let Some(a) = items.first() {
                assert_eq!(a.risk, Risk::High);
                assert!(!a.rememberable);
                assert!(a
                    .details
                    .last()
                    .unwrap()
                    .starts_with("agw --non-interactive vm "));
                let allow = seen.fetch_add(1, Ordering::SeqCst) == 0;
                pending
                    .upgrade()
                    .unwrap()
                    .answer(&ApprovalAnswer {
                        id: a.id.clone(),
                        allow,
                        remember: true,
                    })
                    .unwrap();
            }
        });
        let ops = [
            create(),
            create(),
            Op::Start { name: "dev".into() },
            Op::Stop { name: "dev".into() },
            Op::Backup { name: "dev".into() },
            Op::ImportHostKeys { name: "dev".into() },
            Op::Reinit {
                name: "dev".into(),
                accept_routes: false,
            },
            Op::Recover { name: "dev".into() },
            Op::Delete {
                name: "dev".into(),
                confirm: "dev".into(),
            },
        ];
        for (i, op) in ops.iter().enumerate() {
            let answer = execute(
                plan(op).unwrap(),
                &Caller::outside(),
                &approvals,
                "0.22.0",
                |args, _| {
                    assert_eq!(i, 0);
                    assert_eq!(args[1], "create");
                    Ok(Out {
                        stdout: b"private value".to_vec(),
                        ..Default::default()
                    })
                },
            );
            if i == 0 {
                assert!(!answer.unwrap().message.contains("private value"));
            } else {
                assert_eq!(answer.unwrap_err().code, code::DENIED);
            }
        }
        assert_eq!(count.load(Ordering::SeqCst), ops.len());
    }

    #[test]
    fn legacy_version_and_approval_timeout_never_execute_vm_commands() {
        let approvals = Approvals::new(Duration::ZERO);
        for (version, error) in [
            ("0.19.0", code::UNSUPPORTED),
            ("0.22.0", code::APPROVAL_TIMEOUT),
        ] {
            let result = execute(
                plan(&create()).unwrap(),
                &Caller::outside(),
                &approvals,
                version,
                |_, _| panic!("operation must not run"),
            );
            assert_eq!(result.unwrap_err().code, error);
        }
    }

    #[test]
    fn preflight_is_read_only_and_returns_only_ready_names() {
        let approvals = Approvals::new(Duration::ZERO);
        let result = execute(plan(&Op::Preflight).unwrap(), &Caller::outside(), &approvals, "0.22.0", |args, _| {
            assert_eq!(args, ["resource","list","--kind","vm-site,vm-template,admin-template","--output","json"]);
            let body=json!({"data":{"resources":[
                {"kind":"vm-site","name":"local","disabled":false,"not_ready_reason":null,"origin":"private"},
                {"kind":"vm-site","name":"wsl2","disabled":false,"not_ready_reason":"wrong host"},
                {"kind":"vm-site","name":"cloud","disabled":true},
                {"kind":"vm-template","name":"work"},
                {"kind":"admin-template","name":"team"},
                {"kind":"secret","name":"private"}
            ]}});
            Ok(Out {stdout:body.to_string().into_bytes(),..Default::default()})
        }).unwrap();
        let ready = result.choices.unwrap();
        assert_eq!(ready.sites, ["local"]);
        assert_eq!(ready.templates, ["work"]);
        assert_eq!(ready.admin_templates, ["team"]);
        let err = execute(
            plan(&Op::Preflight).unwrap(),
            &Caller::outside(),
            &approvals,
            "0.22.0",
            |_, _| {
                Ok(Out {
                    status: 1,
                    stderr: b"Configuration file not found: /private/secret".to_vec(),
                    ..Default::default()
                })
            },
        )
        .unwrap_err();
        assert!(err.message.contains("agw config init"));
        assert!(!err.message.contains("secret"));
    }
}
