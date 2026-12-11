use sp10_native_git_engine::{
    count_dirty_entries, git2_head_diff_paths, git2_revwalk_count, safe_remove_worktree,
    WorktreeDeleteOutcome,
};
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

    // 1. Generate 100k commit repo
    let big_repo = tmp_dir.join("repo-100k");
    let t_gen = Instant::now();
    create_100k_commit_repo(&big_repo);
    let gen_ms = t_gen.elapsed().as_secs_f64() * 1000.0;

    // 2. Compare 100k revwalk: git2 vs git CLI (5 runs each)
    let mut git2_500 = Vec::new();
    let mut cli_500 = Vec::new();
    let mut git2_full = Vec::new();
    let mut cli_full = Vec::new();

    for _ in 0..5 {
        let t0 = Instant::now();
        let c500 = git2_revwalk_count(&big_repo, Some(500)).unwrap();
        assert_eq!(c500, 500);
        git2_500.push(t0.elapsed().as_secs_f64() * 1000.0);

        let t1 = Instant::now();
        let o500 = Command::new("git")
            .args(["-C", &big_repo.display().to_string(), "rev-list", "-n", "500", "HEAD"])
            .output()
            .unwrap();
        assert!(o500.status.success());
        cli_500.push(t1.elapsed().as_secs_f64() * 1000.0);

        let t2 = Instant::now();
        let cfull = git2_revwalk_count(&big_repo, None).unwrap();
        assert_eq!(cfull, 100_000);
        git2_full.push(t2.elapsed().as_secs_f64() * 1000.0);

        let t3 = Instant::now();
        let ofull = Command::new("git")
            .args(["-C", &big_repo.display().to_string(), "rev-list", "--count", "HEAD"])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&ofull.stdout).trim(), "100000");
        cli_full.push(t3.elapsed().as_secs_f64() * 1000.0);
    }

    // Korean path diff verification via git2
    let diff_paths = git2_head_diff_paths(&big_repo).unwrap();
    assert!(
        diff_paths.iter().any(|p| p.contains("한글_폴더")),
        "Korean path diff must preserve UTF-8 path cleanly: {:?}",
        diff_paths
    );

    // Worktree dirty/untracked protection verification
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

    // 3. 50-repo workspace: status scan + bounded concurrency (max 2) fetch
    let ws_dir = tmp_dir.join("ws-50");
    let repos = create_50_repo_workspace(&ws_dir);

    let mut git2_scan_ms = Vec::new();
    let mut cli_scan_ms = Vec::new();
    for _ in 0..3 {
        let t0 = Instant::now();
        let mut dirty_total = 0usize;
        for (_, work) in &repos {
            if count_dirty_entries(work).unwrap() > 0 {
                dirty_total += 1;
            }
        }
        assert_eq!(dirty_total, 10);
        git2_scan_ms.push(t0.elapsed().as_secs_f64() * 1000.0);

        let t1 = Instant::now();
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
        cli_scan_ms.push(t1.elapsed().as_secs_f64() * 1000.0);
    }

    // Bounded max-2 concurrent fetch across all 50 repos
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
            let _permit = sem_c.acquire().await.unwrap();
            let cur = act_c.fetch_add(1, Ordering::SeqCst) + 1;
            max_c.fetch_max(cur, Ordering::SeqCst);
            let out = tokio::process::Command::new("git")
                .args(["-C", &w.display().to_string(), "fetch", "--quiet", "origin"])
                .output()
                .await
                .unwrap();
            act_c.fetch_sub(1, Ordering::SeqCst);
            assert!(out.status.success());
        }));
    }
    for h in handles {
        h.await.unwrap();
    }
    let fetch_total_ms = t_fetch.elapsed().as_secs_f64() * 1000.0;
    let peak_concurrency = max_seen.load(Ordering::SeqCst);
    assert!(peak_concurrency <= 2 && peak_concurrency >= 1);

    for v in [&mut git2_500, &mut cli_500, &mut git2_full, &mut cli_full, &mut git2_scan_ms, &mut cli_scan_ms] {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    }

    let report = serde_json::json!({
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "fixture_100k_gen_ms": round3(gen_ms),
        "korean_diff_paths": diff_paths,
        "worktree_dirty_guard_verified": true,
        "revwalk_first_500_ms": {
            "git2_p50": round3(percentile(&git2_500, 0.50)),
            "git2_p95": round3(percentile(&git2_500, 0.95)),
            "cli_p50": round3(percentile(&cli_500, 0.50)),
            "cli_p95": round3(percentile(&cli_500, 0.95)),
        },
        "revwalk_full_100k_ms": {
            "git2_p50": round3(percentile(&git2_full, 0.50)),
            "git2_p95": round3(percentile(&git2_full, 0.95)),
            "cli_p50": round3(percentile(&cli_full, 0.50)),
            "cli_p95": round3(percentile(&cli_full, 0.95)),
        },
        "workspace_50_repos_status_scan_ms": {
            "dirty_repo_count": 10,
            "git2_p50": round3(percentile(&git2_scan_ms, 0.50)),
            "cli_p50": round3(percentile(&cli_scan_ms, 0.50)),
        },
        "bounded_50_repo_fetch": {
            "max_configured_concurrency": 2,
            "observed_peak_concurrency": peak_concurrency,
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
