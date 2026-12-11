use git2::Sort;
use sp10_native_git_engine::{
    count_dirty_entries, fetch_noninteractive, git2_head_diff_paths, git2_revwalk_count,
    git2_revwalk_oids, git_cli_revlist_oids, safe_remove_worktree, WorktreeDeleteOutcome,
};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Semaphore;

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn measure_cold_and_warm<F>(runs: usize, mut f: F) -> (f64, Vec<f64>)
where
    F: FnMut(usize),
{
    let mut cold = 0.0;
    let mut warm = Vec::with_capacity(runs.saturating_sub(1));
    for i in 0..runs {
        let t = Instant::now();
        f(i);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        if i == 0 {
            cold = ms;
        } else {
            warm.push(ms);
        }
    }
    warm.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (cold, warm)
}

fn create_100k_commit_repo(repo_dir: &Path) {
    let _ = std::fs::remove_dir_all(repo_dir);
    std::fs::create_dir_all(repo_dir).unwrap();
    let st = Command::new("git")
        .args(["init", "-b", "main", &repo_dir.display().to_string()])
        .output()
        .unwrap();
    assert!(st.status.success(), "git init failed");

    Command::new("git")
        .args(["-C", &repo_dir.display().to_string(), "config", "core.quotepath", "false"])
        .output()
        .unwrap();

    let mut child = Command::new("git")
        .args(["-C", &repo_dir.display().to_string(), "fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("spawn fast-import");

    {
        let mut stdin = std::io::BufWriter::new(child.stdin.take().unwrap());
        let base_ts = 1_700_000_000i64;
        for i in 1..=100_000usize {
            writeln!(stdin, "commit refs/heads/main").unwrap();
            writeln!(stdin, "mark :{}", i).unwrap();
            writeln!(
                stdin,
                "committer Skiff Bench <bench@skiff.local> {} +0900",
                base_ts + i as i64
            )
            .unwrap();
            let msg = if i == 100_000 {
                "final korean path commit"
            } else {
                "synthetic benchmark commit"
            };
            writeln!(stdin, "data {}", msg.len()).unwrap();
            writeln!(stdin, "{}", msg).unwrap();
            if i == 1 || i % 100 == 0 || i == 100_000 {
                let path_str = if i == 100_000 {
                    "한글_폴더/테스트_문서.txt"
                } else {
                    "src/counter.txt"
                };
                let body = format!("revision={}\n", i);
                writeln!(stdin, "M 100644 inline {}", path_str).unwrap();
                writeln!(stdin, "data {}", body.len()).unwrap();
                stdin.write_all(body.as_bytes()).unwrap();
            }
        }
        writeln!(stdin, "done").unwrap();
    }
    let fi_out = child.wait_with_output().unwrap();
    assert!(
        fi_out.status.success(),
        "fast-import failed: {}",
        String::from_utf8_lossy(&fi_out.stderr)
    );
    let co = Command::new("git")
        .args(["-C", &repo_dir.display().to_string(), "reset", "--hard", "HEAD"])
        .output()
        .unwrap();
    assert!(co.status.success(), "git reset --hard failed");
}

/// Builds a 4,200-commit multi-branch repo with 300 merges and intentionally skewed
/// timestamps between trunk and feature branches to test topological+time ordering parity.
fn create_skewed_merge_repo(repo_dir: &Path) -> usize {
    let _ = std::fs::remove_dir_all(repo_dir);
    std::fs::create_dir_all(repo_dir).unwrap();
    let st = Command::new("git")
        .args(["init", "-b", "main", &repo_dir.display().to_string()])
        .output()
        .unwrap();
    assert!(st.status.success(), "git init failed");

    let mut child = Command::new("git")
        .args(["-C", &repo_dir.display().to_string(), "fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("spawn fast-import for merge graph");

    let mut mark = 1usize;
    let mut main_tip;
    {
        let mut stdin = std::io::BufWriter::new(child.stdin.take().unwrap());
        let base_ts = 1_710_000_000i64;

        // Initial root commit on main
        writeln!(stdin, "commit refs/heads/main").unwrap();
        writeln!(stdin, "mark :{}", mark).unwrap();
        writeln!(stdin, "committer Skiff Bench <bench@skiff.local> {} +0900", base_ts).unwrap();
        writeln!(stdin, "data 4\nroot").unwrap();
        writeln!(stdin, "M 100644 inline README.md\ndata 5\ninit\n").unwrap();
        main_tip = mark;
        mark += 1;

        for cycle in 0..300i64 {
            let cycle_base = base_ts + (cycle + 1) * 100;
            // Create 4 feature commits on refs/heads/feat with intentionally skewed future/past clocks
            let mut feat_tip = main_tip;
            let feat_offset = if cycle % 2 == 0 { 600 } else { -600 };
            for f in 0..4i64 {
                writeln!(stdin, "commit refs/heads/feat").unwrap();
                writeln!(stdin, "mark :{}", mark).unwrap();
                writeln!(
                    stdin,
                    "committer Skiff Bench <bench@skiff.local> {} +0900",
                    cycle_base + feat_offset + f * 3 + 1
                )
                .unwrap();
                let msg = format!("feat-{}-{}", cycle, f);
                writeln!(stdin, "data {}\n{}", msg.len(), msg).unwrap();
                writeln!(stdin, "from :{}", feat_tip).unwrap();
                let body = format!("f={} c={}\n", f, cycle);
                writeln!(stdin, "M 100644 inline feat.txt\ndata {}", body.len()).unwrap();
                stdin.write_all(body.as_bytes()).unwrap();
                feat_tip = mark;
                mark += 1;
            }
            // Advance main concurrently with 9 trunk commits (distinct timestamps interleaved with feat)
            for t in 0..9i64 {
                writeln!(stdin, "commit refs/heads/main").unwrap();
                writeln!(stdin, "mark :{}", mark).unwrap();
                writeln!(
                    stdin,
                    "committer Skiff Bench <bench@skiff.local> {} +0900",
                    cycle_base + t * 2
                )
                .unwrap();
                let msg = format!("main-{}-{}", cycle, t);
                writeln!(stdin, "data {}\n{}", msg.len(), msg).unwrap();
                writeln!(stdin, "from :{}", main_tip).unwrap();
                let body = format!("m={} c={}\n", t, cycle);
                writeln!(stdin, "M 100644 inline main.txt\ndata {}", body.len()).unwrap();
                stdin.write_all(body.as_bytes()).unwrap();
                main_tip = mark;
                mark += 1;
            }
            // Merge feat into main with newer monotonic timestamp
            writeln!(stdin, "commit refs/heads/main").unwrap();
            writeln!(stdin, "mark :{}", mark).unwrap();
            writeln!(
                stdin,
                "committer Skiff Bench <bench@skiff.local> {} +0900",
                cycle_base + 50
            )
            .unwrap();
            let msg = format!("merge-{}", cycle);
            writeln!(stdin, "data {}\n{}", msg.len(), msg).unwrap();
            writeln!(stdin, "from :{}", main_tip).unwrap();
            writeln!(stdin, "merge :{}", feat_tip).unwrap();
            main_tip = mark;
            mark += 1;
        }
        writeln!(stdin, "done").unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "skewed merge fast-import failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = main_tip;
    mark - 1
}

fn create_50_repo_workspace(ws_dir: &Path) -> Vec<(PathBuf, PathBuf)> {
    let _ = std::fs::remove_dir_all(ws_dir);
    std::fs::create_dir_all(ws_dir).unwrap();
    let mut pairs = Vec::with_capacity(50);

    for i in 0..50usize {
        let bare = ws_dir.join(format!("bare-{:02}.git", i));
        let work = ws_dir.join(format!("repo-{:02}", i));
        assert!(Command::new("git")
            .args(["init", "--bare", "-b", "main", &bare.display().to_string()])
            .output()
            .unwrap()
            .status
            .success());
        assert!(Command::new("git")
            .args(["clone", &bare.display().to_string(), &work.display().to_string()])
            .output()
            .unwrap()
            .status
            .success());
        Command::new("git")
            .args(["-C", &work.display().to_string(), "config", "user.name", "Skiff Bench"])
            .output()
            .unwrap();
        Command::new("git")
            .args(["-C", &work.display().to_string(), "config", "user.email", "bench@skiff.local"])
            .output()
            .unwrap();
        std::fs::write(work.join("README.md"), format!("repo {}\n", i)).unwrap();
        Command::new("git")
            .args(["-C", &work.display().to_string(), "add", "README.md"])
            .output()
            .unwrap();
        assert!(Command::new("git")
            .args(["-C", &work.display().to_string(), "commit", "-m", "init"])
            .output()
            .unwrap()
            .status
            .success());
        assert!(Command::new("git")
            .args(["-C", &work.display().to_string(), "push", "origin", "HEAD:main"])
            .output()
            .unwrap()
            .status
            .success());

        if i % 5 == 0 {
            std::fs::write(work.join("untracked.tmp"), "dirty\n").unwrap();
        }
        pairs.push((bare, work));
    }
    pairs
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) != Some("--run-sp10") {
        println!("Usage: sp10-native-git-engine --run-sp10 <raw_dir> <tmp_dir>");
        return;
    }
    let raw_dir = PathBuf::from(&args[2]);
    let tmp_dir = PathBuf::from(&args[3]);
    std::fs::create_dir_all(&raw_dir).unwrap();
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    // 1. Generate 100k linear commit repo + 4.2k skewed-timestamp 300-merge repo
    let big_repo = tmp_dir.join("repo-100k");
    let t_gen = Instant::now();
    create_100k_commit_repo(&big_repo);
    let gen_ms = t_gen.elapsed().as_secs_f64() * 1000.0;

    let merge_repo = tmp_dir.join("repo-skewed-merge");
    let merge_commit_count = create_skewed_merge_repo(&merge_repo);

    // 2A. Matched Pair (No Commit Graph): Sort::NONE vs `git rev-list -n 500 HEAD` (500-OID exact parity!)
    let mut g2_none_oids = Vec::new();
    let mut cli_none_oids = Vec::new();
    let (g2_none_cold, g2_none_warm) = measure_cold_and_warm(5, |i| {
        let v = git2_revwalk_oids(&big_repo, Sort::NONE, Some(500)).unwrap();
        assert_eq!(v.len(), 500);
        if i == 0 {
            g2_none_oids = v;
        }
    });
    let (cli_none_cold, cli_none_warm) = measure_cold_and_warm(5, |i| {
        let v = git_cli_revlist_oids(&big_repo, &[], 500).unwrap();
        assert_eq!(v.len(), 500);
        if i == 0 {
            cli_none_oids = v;
        }
    });
    assert_eq!(
        g2_none_oids, cli_none_oids,
        "Exact 500-OID parity failed for Sort::NONE vs rev-list -n 500"
    );

    // 2B. Matched Pair (No Commit Graph): Sort::TOPOLOGICAL|TIME vs `git rev-list --date-order -n 500 HEAD`
    let mut g2_topo_oids = Vec::new();
    let mut cli_date_oids = Vec::new();
    let (g2_topo_cold, g2_topo_warm) = measure_cold_and_warm(5, |i| {
        let v = git2_revwalk_oids(&big_repo, Sort::TOPOLOGICAL | Sort::TIME, Some(500)).unwrap();
        assert_eq!(v.len(), 500);
        if i == 0 {
            g2_topo_oids = v;
        }
    });
    let (cli_date_cold, cli_date_warm) = measure_cold_and_warm(5, |i| {
        let v = git_cli_revlist_oids(&big_repo, &["--date-order"], 500).unwrap();
        assert_eq!(v.len(), 500);
        if i == 0 {
            cli_date_oids = v;
        }
    });
    assert_eq!(
        g2_topo_oids, cli_date_oids,
        "Exact 500-OID parity failed on linear 100k Sort::TOPOLOGICAL|TIME vs --date-order"
    );

    // 2C. Full 100k count (git2 vs CLI without commit-graph)
    let (g2_full_cold, g2_full_warm) = measure_cold_and_warm(5, |_| {
        assert_eq!(git2_revwalk_count(&big_repo, None).unwrap(), 100_000);
    });
    let (cli_full_cold, cli_full_warm) = measure_cold_and_warm(5, |_| {
        let out = Command::new("git")
            .args(["-C", &big_repo.display().to_string(), "rev-list", "--count", "HEAD"])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "100000");
    });

    // 2D. Skewed 300-merge 4.2k graph: ordered & set parity check between git2 TOPOLOGICAL|TIME vs CLI --date-order
    let mut m_g2_oids = Vec::new();
    let mut m_cli_oids = Vec::new();
    let (m_g2_cold, m_g2_warm) = measure_cold_and_warm(5, |i| {
        let v = git2_revwalk_oids(&merge_repo, Sort::TOPOLOGICAL | Sort::TIME, Some(500)).unwrap();
        assert_eq!(v.len(), 500);
        if i == 0 {
            m_g2_oids = v;
        }
    });
    let (m_cli_cold, m_cli_warm) = measure_cold_and_warm(5, |i| {
        let v = git_cli_revlist_oids(&merge_repo, &["--date-order"], 500).unwrap();
        assert_eq!(v.len(), 500);
        if i == 0 {
            m_cli_oids = v;
        }
    });
    let m_cli_default_oids = git_cli_revlist_oids(&merge_repo, &[], 500).unwrap();
    let skewed_default_diverges = m_cli_default_oids != m_cli_oids;
    assert!(
        skewed_default_diverges,
        "Skewed merge fixture must distinguish default CLI rev-list from --date-order"
    );

    let skewed_exact_order_eq = m_g2_oids == m_cli_oids;
    assert!(
        skewed_exact_order_eq,
        "Skewed merge top-500 commit ORDER must strictly match between git2 TOPOLOGICAL|TIME and CLI --date-order"
    );
    let skewed_set_g2: HashSet<&String> = m_g2_oids.iter().collect();
    let skewed_set_cli: HashSet<&String> = m_cli_oids.iter().collect();
    let skewed_set_eq = skewed_set_g2 == skewed_set_cli;
    assert!(skewed_set_eq, "Skewed merge top-500 commit set must match between git2 and CLI");

    // 2E. Commit-graph impact on CLI --date-order & --count for 100k repo
    let cg_t = Instant::now();
    let cg_out = Command::new("git")
        .args([
            "-C",
            &big_repo.display().to_string(),
            "commit-graph",
            "write",
            "--reachable",
        ])
        .output()
        .unwrap();
    assert!(cg_out.status.success(), "commit-graph write failed");
    let commit_graph_write_ms = cg_t.elapsed().as_secs_f64() * 1000.0;

    let (cli_cg_date_cold, cli_cg_date_warm) = measure_cold_and_warm(5, |_| {
        let v = git_cli_revlist_oids(&big_repo, &["--date-order"], 500).unwrap();
        assert_eq!(v, g2_topo_oids);
    });
    let (cli_cg_full_cold, cli_cg_full_warm) = measure_cold_and_warm(5, |_| {
        let out = Command::new("git")
            .args(["-C", &big_repo.display().to_string(), "rev-list", "--count", "HEAD"])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "100000");
    });

    // Korean path diff verification via git2
    let diff_paths = git2_head_diff_paths(&big_repo).unwrap();
    assert!(
        diff_paths.iter().any(|p| p.contains("한글_폴더")),
        "Korean path diff must preserve UTF-8 path cleanly: {:?}",
        diff_paths
    );

    // Clean worktree removal (`force=false`) + dirty refusal (`force=false`) + force removal (`force=true`)
    let wt_clean = tmp_dir.join("wt-clean-test");
    assert!(Command::new("git")
        .args(["-C", &big_repo.display().to_string(), "worktree", "add", "-b", "wt-clean", &wt_clean.display().to_string()])
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(
        safe_remove_worktree(&big_repo, "wt-clean", &wt_clean, false).unwrap(),
        WorktreeDeleteOutcome::Deleted
    );
    assert!(!wt_clean.exists());

    let wt_path = tmp_dir.join("wt-guard-test");
    assert!(Command::new("git")
        .args([
            "-C",
            &big_repo.display().to_string(),
            "worktree",
            "add",
            "-b",
            "wt-branch",
            &wt_path.display().to_string(),
        ])
        .output()
        .unwrap()
        .status
        .success());
    std::fs::write(wt_path.join("unsaved.txt"), "important\n").unwrap();
    assert_eq!(
        safe_remove_worktree(&big_repo, "wt-branch", &wt_path, false).unwrap(),
        WorktreeDeleteOutcome::RefusedDirty {
            modified_or_untracked: 1
        }
    );
    assert!(wt_path.exists());
    assert_eq!(
        safe_remove_worktree(&big_repo, "wt-branch", &wt_path, true).unwrap(),
        WorktreeDeleteOutcome::Deleted
    );
    assert!(!wt_path.exists());

    // 3. 50-repo workspace: status scan + bounded concurrency (max 2) fetch + failure handling
    let ws_dir = tmp_dir.join("ws-50");
    let repos = create_50_repo_workspace(&ws_dir);

    let (g2_scan_cold, g2_scan_warm) = measure_cold_and_warm(4, |_| {
        let mut dirty_total = 0usize;
        for (_, work) in &repos {
            if count_dirty_entries(work).unwrap() > 0 {
                dirty_total += 1;
            }
        }
        assert_eq!(dirty_total, 10);
    });
    let (cli_scan_cold, cli_scan_warm) = measure_cold_and_warm(4, |_| {
        let mut cli_dirty = 0usize;
        for (_, work) in &repos {
            let out = Command::new("git")
                .args(["-C", &work.display().to_string(), "status", "--porcelain"])
                .output()
                .unwrap();
            if !String::from_utf8_lossy(&out.stdout).trim().is_empty() {
                cli_dirty += 1;
            }
        }
        assert_eq!(cli_dirty, 10);
    });

    // Offline / non-existent remote failure check (must error cleanly with GIT_TERMINAL_PROMPT=0, zero panic)
    let missing_remote_url = format!(
        "file:///{}",
        tmp_dir
            .join("nonexistent-sp10-remote.git")
            .display()
            .to_string()
            .replace('\\', "/")
    );
    let auth_fail_res = fetch_noninteractive(&repos[0].1, &missing_remote_url);
    assert!(auth_fail_res.is_err(), "missing remote fetch MUST return Err");

    // Bounded max-2 concurrent fetch across all 50 repos (no unwrap on exit code)
    let sem = Arc::new(Semaphore::new(2));
    let active = Arc::new(AtomicUsize::new(0));
    let max_seen = Arc::new(AtomicUsize::new(0));
    let t_fetch = Instant::now();
    let mut handles = Vec::new();
    for (_, work) in &repos {
        let sem_c = sem.clone();
        let act_c = active.clone();
        let max_c = max_seen.clone();
        let w = work.clone();
        handles.push(tokio::spawn(async move {
            let _permit = sem_c.acquire().await.map_err(|e| e.to_string())?;
            let cur = act_c.fetch_add(1, Ordering::SeqCst) + 1;
            max_c.fetch_max(cur, Ordering::SeqCst);
            let out = tokio::process::Command::new("git")
                .env("GIT_TERMINAL_PROMPT", "0")
                .args(["-C", &w.display().to_string(), "fetch", "--quiet", "origin"])
                .output()
                .await
                .map_err(|e| e.to_string())?;
            act_c.fetch_sub(1, Ordering::SeqCst);
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            Ok::<(), String>(())
        }));
    }
    let mut fetch_ok = 0usize;
    let mut fetch_err = 0usize;
    for h in handles {
        match h.await.unwrap() {
            Ok(()) => fetch_ok += 1,
            Err(_) => fetch_err += 1,
        }
    }
    let fetch_total_ms = t_fetch.elapsed().as_secs_f64() * 1000.0;
    let peak_concurrency = max_seen.load(Ordering::SeqCst);
    assert!(peak_concurrency <= 2 && peak_concurrency >= 1);
    assert_eq!(fetch_ok, 50);
    assert_eq!(fetch_err, 0);

    let report = serde_json::json!({
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "fixture_100k_gen_ms": round3(gen_ms),
        "skewed_merge_repo_commits": merge_commit_count,
        "korean_diff_paths": diff_paths,
        "worktree_clean_remove_without_force_ok": true,
        "worktree_dirty_guard_verified": true,
        "fetch_failure_handled_gracefully": auth_fail_res.unwrap_err(),
        "measurement_note": "first_iter denotes iteration 0 after fixture creation in the same process (warm OS cache), not cold OS reboot cache.",
        "parity_assertions": {
            "linear_100k_sort_none_500_oid_exact_eq": true,
            "linear_100k_topo_time_vs_date_order_500_oid_exact_eq": true,
            "skewed_merge_default_vs_date_order_diverges": skewed_default_diverges,
            "skewed_merge_topo_time_vs_date_order_500_oid_exact_order_eq": skewed_exact_order_eq,
            "skewed_merge_topo_time_vs_date_order_500_oid_set_eq": skewed_set_eq
        },
        "linear_100k_sort_none_first_500_ms": {
            "git2_first_iter": round3(g2_none_cold),
            "git2_warm_p50": round3(percentile(&g2_none_warm, 0.50)),
            "cli_first_iter": round3(cli_none_cold),
            "cli_warm_p50": round3(percentile(&cli_none_warm, 0.50)),
        },
        "linear_100k_ordered_dag_first_500_ms": {
            "git2_topo_time_first_iter": round3(g2_topo_cold),
            "git2_topo_time_warm_p50": round3(percentile(&g2_topo_warm, 0.50)),
            "cli_date_order_no_cg_first_iter": round3(cli_date_cold),
            "cli_date_order_no_cg_warm_p50": round3(percentile(&cli_date_warm, 0.50)),
            "commit_graph_write_ms": round3(commit_graph_write_ms),
            "cli_date_order_with_cg_first_iter": round3(cli_cg_date_cold),
            "cli_date_order_with_cg_warm_p50": round3(percentile(&cli_cg_date_warm, 0.50)),
        },
        "linear_100k_full_count_ms": {
            "git2_first_iter": round3(g2_full_cold),
            "git2_warm_p50": round3(percentile(&g2_full_warm, 0.50)),
            "cli_no_cg_first_iter": round3(cli_full_cold),
            "cli_no_cg_warm_p50": round3(percentile(&cli_full_warm, 0.50)),
            "cli_with_cg_first_iter": round3(cli_cg_full_cold),
            "cli_with_cg_warm_p50": round3(percentile(&cli_cg_full_warm, 0.50)),
        },
        "skewed_merge_first_500_ms": {
            "git2_topo_time_first_iter": round3(m_g2_cold),
            "git2_topo_time_warm_p50": round3(percentile(&m_g2_warm, 0.50)),
            "cli_date_order_first_iter": round3(m_cli_cold),
            "cli_date_order_warm_p50": round3(percentile(&m_cli_warm, 0.50)),
        },
        "workspace_50_repos_status_scan_ms": {
            "dirty_repo_count": 10,
            "git2_first_iter": round3(g2_scan_cold),
            "git2_warm_p50": round3(percentile(&g2_scan_warm, 0.50)),
            "cli_first_iter": round3(cli_scan_cold),
            "cli_warm_p50": round3(percentile(&cli_scan_warm, 0.50)),
        },
        "bounded_50_repo_fetch": {
            "max_configured_concurrency": 2,
            "observed_peak_concurrency": peak_concurrency,
            "succeeded": fetch_ok,
            "failed": fetch_err,
            "total_ms": round3(fetch_total_ms),
        }
    });
    std::fs::write(
        raw_dir.join("sp10-benchmark.json"),
        serde_json::to_string_pretty(&report).unwrap(),
    )
    .unwrap();
    let _ = std::fs::remove_dir_all(&tmp_dir);
    println!("SP-10 NATIVE GIT BENCHMARKS VERIFIED");
}
