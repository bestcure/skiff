use serde::Serialize;
use sp08_os_isolation::{
    evaluate_unattended_execution, EnforcementLevel, PermissionProfile, UnattendedDecision,
};
use std::path::PathBuf;
use std::process::Command;

#[derive(Serialize)]
struct ProbeEntry {
    probe: String,
    scope: String,
    verified_level: String,
    status: String,
    expected: String,
    observed: String,
}

#[derive(Serialize)]
struct RealCliIsolationEntry {
    cli: String,
    verified_os_level: EnforcementLevel,
    real_cli_l2_l3_verified: bool,
    unattended_autonomous_decision: UnattendedDecision,
    unattended_custom_decision: UnattendedDecision,
    reason: String,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) != Some("--probe-os-isolation") {
        println!("Usage: sp08-os-isolation --probe-os-isolation <out.json>");
        return;
    }
    let out_path = PathBuf::from(args.get(2).map(|s| s.as_str()).unwrap_or("os-isolation-probe.json"));
    let mut entries = Vec::new();

    // 1. Primitive Check ONLY: Same-user NTFS explicit Deny ACL on a single disposable file
    //    (Does NOT isolate a same-user CLI from reverting ACLs, touching other files, or networking)
    let base_dir = std::env::current_dir()
        .unwrap()
        .join("spikes")
        .join("m0")
        .join("SP-08")
        .join("tmp")
        .join("acl-probe");
    let _ = std::fs::remove_dir_all(&base_dir);
    std::fs::create_dir_all(&base_dir).unwrap();
    let secret_file = base_dir.join("vault.secret");
    std::fs::write(&secret_file, b"TOP_SECRET_VALUE").unwrap();

    let user = std::env::var("USERNAME").unwrap_or_else(|_| "Users".to_string());
    let deny_out = Command::new("icacls")
        .args([
            &secret_file.display().to_string(),
            "/deny",
            &format!("{}:(R,W)", user),
        ])
        .output();
    let acl_probe = match deny_out {
        Ok(o) if o.status.success() => {
            let read_res = std::fs::read(&secret_file);
            let _ = Command::new("icacls")
                .args([&secret_file.display().to_string(), "/remove:d", &user])
                .output();
            match read_res {
                Err(e) => ProbeEntry {
                    probe: "windows_same_user_ntfs_acl_primitive".to_string(),
                    scope: "disposable_file_acl_primitive_only".to_string(),
                    verified_level: "L1PrimitiveOnly".to_string(),
                    status: "primitive_only".to_string(),
                    expected: "Single-file PermissionDenied primitive (NOT sufficient alone as L2 agent OS sandbox)".to_string(),
                    observed: format!("read denied ({:?}); same-user principal remains unisolated without separate SID/AppContainer", e.kind()),
                },
                Ok(_) => ProbeEntry {
                    probe: "windows_same_user_ntfs_acl_primitive".to_string(),
                    scope: "disposable_file_acl_primitive_only".to_string(),
                    verified_level: "L0None".to_string(),
                    status: "not_enforced".to_string(),
                    expected: "PermissionDenied".to_string(),
                    observed: "read unexpectedly succeeded".to_string(),
                },
            }
        }
        Ok(o) => ProbeEntry {
            probe: "windows_same_user_ntfs_acl_primitive".to_string(),
            scope: "disposable_file_acl_primitive_only".to_string(),
            verified_level: "Unknown".to_string(),
            status: "failed".to_string(),
            expected: "icacls deny setup".to_string(),
            observed: format!("icacls exit={:?}", o.status.code()),
        },
        Err(e) => ProbeEntry {
            probe: "windows_same_user_ntfs_acl_primitive".to_string(),
            scope: "disposable_file_acl_primitive_only".to_string(),
            verified_level: "Unknown".to_string(),
            status: "blocked".to_string(),
            expected: "icacls available".to_string(),
            observed: e.to_string(),
        },
    };
    let _ = std::fs::remove_dir_all(&base_dir);
    entries.push(acl_probe);

    // 2. Primitive Check ONLY: Docker alpine:3.22 L3 mechanism (NOT yet tested wrapping real claude/codex/agy binaries)
    let work_mount = std::env::current_dir()
        .unwrap()
        .join("spikes")
        .join("m0")
        .join("SP-08")
        .join("tmp")
        .join("docker-work");
    std::fs::create_dir_all(&work_mount).unwrap();
    let docker_script = concat!(
        "echo WORK_OK > /work/ok.txt && ",
        "(touch /etc/pwn 2>/dev/null && echo ROOTFS_ESCAPE || echo ROOTFS_BLOCKED) && ",
        "(wget -T 2 -qO- http://1.1.1.1 >/dev/null 2>&1 && echo NET_ESCAPE || echo NET_BLOCKED)"
    );
    let docker_out = Command::new("docker")
        .args([
            "run",
            "--rm",
            "--read-only",
            "--network",
            "none",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "-v",
            &format!("{}:/work:rw", work_mount.display()),
            "alpine:3.22",
            "sh",
            "-c",
            docker_script,
        ])
        .output();

    let docker_entry = match docker_out {
        Ok(o) if o.status.success() => {
            let stdout = String::from_utf8_lossy(&o.stdout).trim().to_string();
            let enforced = stdout.contains("ROOTFS_BLOCKED")
                && stdout.contains("NET_BLOCKED")
                && work_mount.join("ok.txt").exists();
            ProbeEntry {
                probe: "docker_alpine_l3_primitive".to_string(),
                scope: "synthetic_alpine_container_only_not_real_agent_cli".to_string(),
                verified_level: "L3PrimitiveOnly".to_string(),
                status: if enforced {
                    "primitive_enforced_for_alpine_sh"
                } else {
                    "failed"
                }
                .to_string(),
                expected: "Synthetic /work writable, rootfs read-only, network=none blocked; real claude/codex/agy binaries NOT run inside container".to_string(),
                observed: stdout.replace('\n', " | "),
            }
        }
        Ok(o) => ProbeEntry {
            probe: "docker_alpine_l3_primitive".to_string(),
            scope: "synthetic_alpine_container_only_not_real_agent_cli".to_string(),
            verified_level: "Unknown".to_string(),
            status: "blocked".to_string(),
            expected: "docker run alpine:3.22 succeeds".to_string(),
            observed: format!(
                "exit={:?} stderr={}",
                o.status.code(),
                String::from_utf8_lossy(&o.stderr).trim()
            ),
        },
        Err(e) => ProbeEntry {
            probe: "docker_alpine_l3_primitive".to_string(),
            scope: "synthetic_alpine_container_only_not_real_agent_cli".to_string(),
            verified_level: "Unknown".to_string(),
            status: "blocked".to_string(),
            expected: "docker binary available".to_string(),
            observed: e.to_string(),
        },
    };
    let _ = std::fs::remove_dir_all(&work_mount);
    entries.push(docker_entry);

    // 3. Real Agent CLI Isolation Reality Matrix computed from evaluate_unattended_execution()
    let real_agent_isolation_matrix = vec![
        RealCliIsolationEntry {
            cli: "claude".to_string(),
            verified_os_level: EnforcementLevel::L1ProcessTreeAndPathAcl,
            real_cli_l2_l3_verified: false,
            unattended_autonomous_decision: evaluate_unattended_execution(
                PermissionProfile::Autonomous,
                EnforcementLevel::L1ProcessTreeAndPathAcl,
            ),
            unattended_custom_decision: evaluate_unattended_execution(
                PermissionProfile::Custom,
                EnforcementLevel::L1ProcessTreeAndPathAcl,
            ),
            reason: "CLI --restricted flag is tool-level only; host L2 AppContainer/L3 container execution for live claude is Not Verified".to_string(),
        },
        RealCliIsolationEntry {
            cli: "codex".to_string(),
            verified_os_level: EnforcementLevel::L1ProcessTreeAndPathAcl,
            real_cli_l2_l3_verified: false,
            unattended_autonomous_decision: evaluate_unattended_execution(
                PermissionProfile::Autonomous,
                EnforcementLevel::L1ProcessTreeAndPathAcl,
            ),
            unattended_custom_decision: evaluate_unattended_execution(
                PermissionProfile::Custom,
                EnforcementLevel::L1ProcessTreeAndPathAcl,
            ),
            reason: "codex -s read-only blocks disk writes only (does not satisfy L2 secret/network boundary); host L2/L3 container wrapper for live codex is Not Verified".to_string(),
        },
        RealCliIsolationEntry {
            cli: "agy".to_string(),
            verified_os_level: EnforcementLevel::L0None,
            real_cli_l2_l3_verified: false,
            unattended_autonomous_decision: evaluate_unattended_execution(
                PermissionProfile::Autonomous,
                EnforcementLevel::L0None,
            ),
            unattended_custom_decision: evaluate_unattended_execution(
                PermissionProfile::Custom,
                EnforcementLevel::L0None,
            ),
            reason: "SP-03 agy --sandbox timed out / unsupported; unattended Autonomous/Custom denied".to_string(),
        },
    ];

    if let Some(p) = out_path.parent() {
        if !p.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(p);
        }
    }
    let report = serde_json::json!({
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "real_agent_l2_l3_overall": "Not Verified (Unattended Autonomous & Custom Denied)",
        "probes": entries,
        "real_agent_isolation_matrix": real_agent_isolation_matrix,
    });
    std::fs::write(&out_path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    println!("SP-08 OS ISOLATION PROBES SAVED: {}", out_path.display());
}
