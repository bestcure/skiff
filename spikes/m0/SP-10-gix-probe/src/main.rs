use gix::bstr::ByteSlice;
use gix::progress::Discard;
use gix::revision::walk::Sorting;
use gix::traverse::commit::simple::CommitTimeOrder;
use gix::worktree::{add::Head as WtHead, remove::Force as WtForce};
use serde::Serialize;
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

#[derive(Serialize)]
struct TimingStats {
    first_iter_ms: f64,
    warm_p50_ms: f64,
    warm_min_ms: f64,
    warm_max_ms: f64,
}

#[derive(Serialize)]
struct GixComparisonReport {
    os: &'static str,
    arch: &'static str,
    gix_version: &'static str,
    gix_license: &'static str,
    git_cli_version: String,
    fixture_100k_gen_ms: f64,
    workspace_50_repos_status: WorkspaceStatusBench,
    linear_100k_history: Linear100kBench,
    skewed_merge_dag: SkewedMergeBench,
    korean_utf8_status: KoreanPathResult,
    worktree_probe: WorktreeProbeResult,
    wave2_git2_reference_notes: Wave2Git2Reference,
}

#[derive(Serialize)]
struct WorkspaceStatusBench {
    repo_count: usize,
    dirty_repo_count: usize,
    gix_dirty_detected: usize,
    cli_dirty_detected: usize,
    gix: TimingStats,
    git_cli: TimingStats,
}

#[derive(Serialize)]
struct Linear100kBench {
    first_500_parity_exact_order_no_cg: bool,
    first_500_parity_exact_order_with_cg: bool,
    full_count: usize,
    gix_first_500_no_cg: TimingStats,
    git_cli_first_500_no_cg: TimingStats,
    gix_full_count_no_cg: TimingStats,
    git_cli_full_count_no_cg: TimingStats,
    commit_graph_write_ms: f64,
    gix_first_500_with_cg: TimingStats,
    git_cli_first_500_with_cg: TimingStats,
    gix_full_count_with_cg: TimingStats,
    git_cli_full_count_with_cg: TimingStats,
}

#[derive(Serialize)]
struct SkewedMergeBench {
    total_commits: usize,
    gix_date_order_first_500_exact_eq_cli_date_order: bool,
    gix_date_order_first_500_set_eq_cli_date_order: bool,
    gix_topo_order_first_500_exact_eq_cli_date_order: bool,
    gix_by_commit_time_first_500_exact_eq_cli_date_order: bool,
    gix_date_order_first_500: TimingStats,
    git_cli_date_order_first_500: TimingStats,
}

#[derive(Serialize)]
struct KoreanPathResult {
    expected_utf8_path: String,
    gix_detected_paths: Vec<String>,
    exact_utf8_match: bool,
}

#[derive(Serialize)]
struct WorktreeProbeResult {
    gix_listed_linked_worktrees: usize,
    gix_listed_including_main: usize,
    gix_has_add_remove_worktree_api: bool,
    gix_has_prune_move_repair_api: bool,
    gix_worktree_add_ok: bool,
    gix_worktree_dirty_remove_rejected: bool,
    gix_worktree_clean_remove_ok: bool,
    git_cli_worktree_add_ok: bool,
    git_cli_dirty_remove_rejected: bool,
    git_cli_clean_remove_ok: bool,
}

#[derive(Serialize)]
struct Wave2Git2Reference {
    source_commit_note: &'static str,
    workspace_50_repos_warm_p50_ms: f64,
    linear_100k_full_count_warm_p50_ms: f64,
    linear_100k_topo_time_500_warm_p50_ms: f64,
    skewed_merge_topo_time_500_warm_p50_ms: f64,
    libgit2_license_note: &'static str,
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn measure<F>(runs: usize, mut f: F) -> TimingStats
where
    F: FnMut(usize),
{
    let mut first = 0.0;
    let mut warm = Vec::with_capacity(runs.saturating_sub(1));
    for i in 0..runs {
        let t = Instant::now();
        f(i);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        if i == 0 {
            first = ms;
        } else {
            warm.push(ms);
        }
    }
    warm.sort_by(|a, b| a.partial_cmp(b).unwrap());
    TimingStats {
        first_iter_ms: round3(first),
        warm_p50_ms: round3(percentile(&warm, 0.5)),
        warm_min_ms: round3(*warm.first().unwrap_or(&first)),
        warm_max_ms: round3(*warm.last().unwrap_or(&first)),
    }
}

fn run_git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .expect("spawn git");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("utf8 git stdout")
}

fn create_100k_repo(repo_dir: &Path) {
    let _ = std::fs::remove_dir_all(repo_dir);
    std::fs::create_dir_all(repo_dir).unwrap();
    let st = Command::new("git")
        .args(["init", "-b", "main", &repo_dir.display().to_string()])
        .output()
        .unwrap();
    assert!(st.status.success());
    let _ = Command::new("git")
        .args(["-C", &repo_dir.display().to_string(), "config", "core.quotepath", "false"])
        .output();

    let mut child = Command::new("git")
        .args(["-C", &repo_dir.display().to_string(), "fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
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
            let msg = "synthetic benchmark commit";
            writeln!(stdin, "data {}\n{}", msg.len(), msg).unwrap();
            if i == 1 || i == 100_000 {
                let body = format!("rev={}\n", i);
                writeln!(stdin, "M 100644 inline src/counter.txt\ndata {}", body.len()).unwrap();
                stdin.write_all(body.as_bytes()).unwrap();
            }
        }
        writeln!(stdin, "done").unwrap();
    }
    let res = child.wait_with_output().unwrap();
    assert!(res.status.success());
    run_git(repo_dir, &["reset", "--hard", "HEAD"]);
}

fn create_skewed_merge_repo(repo_dir: &Path) -> usize {
    let _ = std::fs::remove_dir_all(repo_dir);
    std::fs::create_dir_all(repo_dir).unwrap();
    assert!(Command::new("git")
        .args(["init", "-b", "main", &repo_dir.display().to_string()])
        .output()
        .unwrap()
        .status
        .success());

    let mut child = Command::new("git")
        .args(["-C", &repo_dir.display().to_string(), "fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();

    let mut mark = 1usize;
    let mut main_tip;
    {
        let mut stdin = std::io::BufWriter::new(child.stdin.take().unwrap());
        let base_ts = 1_710_000_000i64;
        writeln!(stdin, "commit refs/heads/main").unwrap();
        writeln!(stdin, "mark :{}", mark).unwrap();
        writeln!(stdin, "committer Skiff Bench <bench@skiff.local> {} +0900", base_ts).unwrap();
        writeln!(stdin, "data 4\nroot").unwrap();
        writeln!(stdin, "M 100644 inline README.md\ndata 5\ninit\n").unwrap();
        main_tip = mark;
        mark += 1;

        for cycle in 0..300i64 {
            let cycle_base = base_ts + (cycle + 1) * 100;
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
    assert!(out.status.success());
    let _ = main_tip;
    run_git(repo_dir, &["reset", "--hard", "HEAD"]);
    mark - 1
}

fn create_50_repos(ws_dir: &Path) -> Vec<PathBuf> {
    let _ = std::fs::remove_dir_all(ws_dir);
    std::fs::create_dir_all(ws_dir).unwrap();
    let mut repos = Vec::with_capacity(50);
    for i in 0..50usize {
        let dir = ws_dir.join(format!("repo-{:02}", i));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(Command::new("git")
            .args(["init", "-b", "main", &dir.display().to_string()])
            .output()
            .unwrap()
            .status
            .success());
        run_git(&dir, &["config", "user.name", "Skiff Bench"]);
        run_git(&dir, &["config", "user.email", "bench@skiff.local"]);
        std::fs::write(dir.join("README.md"), format!("repo {}\n", i)).unwrap();
        run_git(&dir, &["add", "README.md"]);
        run_git(&dir, &["commit", "-q", "-m", "init"]);
        if i % 5 == 0 {
            std::fs::write(dir.join("README.md"), format!("repo {} dirty\n", i)).unwrap();
        }
        repos.push(dir);
    }
    repos
}

fn gix_revwalk_oids(repo: &gix::Repository, sorting: Sorting, limit: Option<usize>) -> Vec<String> {
    let head = repo.head_id().unwrap();
    let iter = repo
        .rev_walk([head.detach()])
        .sorting(sorting)
        .all()
        .unwrap();
    let mut out = Vec::new();
    for item in iter {
        let info = item.unwrap();
        out.push(info.id.to_string());
        if let Some(max) = limit {
            if out.len() >= max {
                break;
            }
        }
    }
    out
}

fn cli_revlist_oids(repo: &Path, args: &[&str]) -> Vec<String> {
    let raw = run_git(repo, args);
    raw.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn main() {
    let base_tmp = std::env::var("SKIFF_GIX_PROBE_TMP")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("skiff-gix-probe"));
    let _ = std::fs::remove_dir_all(&base_tmp);
    std::fs::create_dir_all(&base_tmp).unwrap();

    let git_cli_version = {
        let out = Command::new("git").arg("--version").output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };

    // 1. 50-repo workspace status scan
    let ws_dir = base_tmp.join("ws50");
    let repos50 = create_50_repos(&ws_dir);
    let mut gix_dirty_count = 0usize;
    let gix_ws_stats = measure(6, |_| {
        let mut dirty = 0usize;
        for dir in &repos50 {
            let repo = gix::open(dir).unwrap();
            let iter = repo
                .status(Discard)
                .unwrap()
                .into_iter(Vec::<gix::bstr::BString>::new())
                .unwrap();
            let mut changed = false;
            for item in iter {
                item.expect("gix status item error");
                changed = true;
                break;
            }
            if changed {
                dirty += 1;
            }
        }
        gix_dirty_count = dirty;
    });
    let mut cli_dirty_count = 0usize;
    let cli_ws_stats = measure(6, |_| {
        let mut dirty = 0usize;
        for dir in &repos50 {
            let s = run_git(dir, &["status", "--porcelain"]);
            if !s.trim().is_empty() {
                dirty += 1;
            }
        }
        cli_dirty_count = dirty;
    });
    assert_eq!(gix_dirty_count, 10);
    assert_eq!(cli_dirty_count, 10);

    // 2. 100k linear commit history (with & without commit-graph)
    let repo100k = base_tmp.join("repo100k");
    let t_gen = Instant::now();
    create_100k_repo(&repo100k);
    let fixture_100k_gen_ms = round3(t_gen.elapsed().as_secs_f64() * 1000.0);

    let cli_500_lin = cli_revlist_oids(&repo100k, &["rev-list", "--date-order", "-n", "500", "HEAD"]);
    let gix_500_lin = {
        let r = gix::open(&repo100k).unwrap();
        gix_revwalk_oids(&r, Sorting::DateOrder, Some(500))
    };
    let linear_500_parity_nocg = cli_500_lin == gix_500_lin;
    assert!(linear_500_parity_nocg, "100k no-cg first 500 OID order mismatch");

    let gix_500_nocg = measure(6, |_| {
        let r = gix::open(&repo100k).unwrap();
        let ids = gix_revwalk_oids(&r, Sorting::DateOrder, Some(500));
        assert_eq!(ids.len(), 500);
    });
    let cli_500_nocg = measure(6, |_| {
        let ids = cli_revlist_oids(&repo100k, &["rev-list", "--date-order", "-n", "500", "HEAD"]);
        assert_eq!(ids.len(), 500);
    });
    let gix_full_nocg = measure(4, |_| {
        let r = gix::open(&repo100k).unwrap();
        let ids = gix_revwalk_oids(&r, Sorting::BreadthFirst, None);
        assert_eq!(ids.len(), 100_000);
    });
    let cli_full_nocg = measure(4, |_| {
        let out = run_git(&repo100k, &["rev-list", "--count", "HEAD"]);
        assert_eq!(out.trim(), "100000");
    });

    let t_cg = Instant::now();
    run_git(&repo100k, &["commit-graph", "write", "--reachable"]);
    let commit_graph_write_ms = round3(t_cg.elapsed().as_secs_f64() * 1000.0);

    let cli_500_lin_cg = cli_revlist_oids(&repo100k, &["rev-list", "--date-order", "-n", "500", "HEAD"]);
    let gix_500_lin_cg = {
        let r = gix::open(&repo100k).unwrap();
        gix_revwalk_oids(&r, Sorting::DateOrder, Some(500))
    };
    let linear_500_parity_cg = cli_500_lin_cg == gix_500_lin_cg;
    assert!(linear_500_parity_cg, "100k with-cg first 500 OID order mismatch");

    let gix_500_cg = measure(6, |_| {
        let r = gix::open(&repo100k).unwrap();
        let ids = gix_revwalk_oids(&r, Sorting::DateOrder, Some(500));
        assert_eq!(ids.len(), 500);
    });
    let cli_500_cg = measure(6, |_| {
        let ids = cli_revlist_oids(&repo100k, &["rev-list", "--date-order", "-n", "500", "HEAD"]);
        assert_eq!(ids.len(), 500);
    });
    let gix_full_cg = measure(4, |_| {
        let r = gix::open(&repo100k).unwrap();
        let ids = gix_revwalk_oids(&r, Sorting::BreadthFirst, None);
        assert_eq!(ids.len(), 100_000);
    });
    let cli_full_cg = measure(4, |_| {
        let out = run_git(&repo100k, &["rev-list", "--count", "HEAD"]);
        assert_eq!(out.trim(), "100000");
    });

    // 3. Skewed-merge DAG ordering parity & timing
    let skewed_dir = base_tmp.join("skewed");
    let skewed_total = create_skewed_merge_repo(&skewed_dir);
    let cli_skewed_500 =
        cli_revlist_oids(&skewed_dir, &["rev-list", "--date-order", "-n", "500", "HEAD"]);
    let gix_skewed_repo = gix::open(&skewed_dir).unwrap();
    let gix_skewed_date = gix_revwalk_oids(&gix_skewed_repo, Sorting::DateOrder, Some(500));
    let gix_skewed_topo = gix_revwalk_oids(&gix_skewed_repo, Sorting::TopoOrder, Some(500));
    let gix_skewed_time = gix_revwalk_oids(
        &gix_skewed_repo,
        Sorting::ByCommitTime(CommitTimeOrder::NewestFirst),
        Some(500),
    );
    let cli_skewed_set: HashSet<&String> = cli_skewed_500.iter().collect();
    let gix_date_set: HashSet<&String> = gix_skewed_date.iter().collect();
    let skewed_date_exact = cli_skewed_500 == gix_skewed_date;
    let skewed_date_set_eq = cli_skewed_set == gix_date_set;
    let skewed_topo_exact = cli_skewed_500 == gix_skewed_topo;
    let skewed_time_exact = cli_skewed_500 == gix_skewed_time;
    assert!(skewed_date_exact && skewed_date_set_eq, "gix Sorting::DateOrder must match git --date-order");
    assert!(!skewed_topo_exact && !skewed_time_exact, "expected TopoOrder and ByCommitTime to diverge from --date-order");

    let gix_skewed_stats = measure(6, |_| {
        let r = gix::open(&skewed_dir).unwrap();
        let ids = gix_revwalk_oids(&r, Sorting::DateOrder, Some(500));
        assert_eq!(ids.len(), 500);
    });
    let cli_skewed_stats = measure(6, |_| {
        let ids = cli_revlist_oids(&skewed_dir, &["rev-list", "--date-order", "-n", "500", "HEAD"]);
        assert_eq!(ids.len(), 500);
    });

    // 4. Korean UTF-8 path preservation
    let ko_repo_dir = base_tmp.join("korean-utf8");
    std::fs::create_dir_all(ko_repo_dir.join("한글_폴더")).unwrap();
    assert!(Command::new("git")
        .args(["init", "-b", "main", &ko_repo_dir.display().to_string()])
        .output()
        .unwrap()
        .status
        .success());
    run_git(&ko_repo_dir, &["config", "user.name", "Skiff Bench"]);
    run_git(&ko_repo_dir, &["config", "user.email", "bench@skiff.local"]);
    let expected_ko = "한글_폴더/테스트_문서.txt".to_string();
    std::fs::write(ko_repo_dir.join("한글_폴더").join("테스트_문서.txt"), "초기 내용\n").unwrap();
    run_git(&ko_repo_dir, &["add", "."]);
    run_git(&ko_repo_dir, &["commit", "-q", "-m", "ko init"]);
    std::fs::write(ko_repo_dir.join("한글_폴더").join("테스트_문서.txt"), "수정된 내용\n").unwrap();

    let ko_repo = gix::open(&ko_repo_dir).unwrap();
    let mut gix_detected_paths = Vec::new();
    for item in ko_repo
        .status(Discard)
        .unwrap()
        .into_iter(Vec::<gix::bstr::BString>::new())
        .unwrap()
    {
        if let gix::status::Item::IndexWorktree(iw) = item.expect("korean status item error") {
            let p = iw.rela_path().to_str_lossy().into_owned();
            gix_detected_paths.push(p);
        }
    }
    let exact_utf8_match = gix_detected_paths.iter().any(|p| p == &expected_ko);
    assert!(
        exact_utf8_match,
        "Expected Korean path {}, got {:?}",
        expected_ko, gix_detected_paths
    );

    // 5. Worktree inspection vs git CLI mutation/dirty guard
    let wt_main = base_tmp.join("wt-main");
    let wt_linked = base_tmp.join("wt-linked");
    std::fs::create_dir_all(&wt_main).unwrap();
    assert!(Command::new("git")
        .args(["init", "-b", "main", &wt_main.display().to_string()])
        .output()
        .unwrap()
        .status
        .success());
    run_git(&wt_main, &["config", "user.name", "Skiff Bench"]);
    run_git(&wt_main, &["config", "user.email", "bench@skiff.local"]);
    std::fs::write(wt_main.join("base.txt"), "base\n").unwrap();
    run_git(&wt_main, &["add", "base.txt"]);
    run_git(&wt_main, &["commit", "-q", "-m", "base"]);

    let add_out = Command::new("git")
        .args([
            "-C",
            &wt_main.display().to_string(),
            "worktree",
            "add",
            "-b",
            "feat-wt",
            &wt_linked.display().to_string(),
        ])
        .output()
        .unwrap();
    let git_cli_worktree_add_ok = add_out.status.success();

    let gix_wt_repo = gix::open(&wt_main).unwrap();
    let gix_listed_linked_worktrees = gix_wt_repo.worktrees().unwrap().len();
    let gix_listed_including_main = gix_wt_repo.worktrees_including_main().unwrap().count();

    std::fs::write(wt_linked.join("dirty.txt"), "uncommitted\n").unwrap();
    let dirty_rm = Command::new("git")
        .args([
            "-C",
            &wt_main.display().to_string(),
            "worktree",
            "remove",
            &wt_linked.display().to_string(),
        ])
        .output()
        .unwrap();
    let git_cli_dirty_remove_rejected = !dirty_rm.status.success();

    std::fs::remove_file(wt_linked.join("dirty.txt")).unwrap();
    let clean_rm = Command::new("git")
        .args([
            "-C",
            &wt_main.display().to_string(),
            "worktree",
            "remove",
            &wt_linked.display().to_string(),
        ])
        .output()
        .unwrap();
    let git_cli_clean_remove_ok = clean_rm.status.success();
    assert!(git_cli_worktree_add_ok && git_cli_dirty_remove_rejected && git_cli_clean_remove_ok);

    // 5b. Probe gix 0.91.0 native add_worktree & remove_worktree(Force::Never)
    run_git(&wt_main, &["branch", "feat-gix"]);
    let wt_gix = base_tmp.join("wt-gix");
    let br_ref: gix::refs::FullName = "refs/heads/feat-gix".try_into().unwrap();
    let cancel = AtomicBool::new(false);
    let gix_wt_add_res = gix_wt_repo.add_worktree(&wt_gix, WtHead::Attached(br_ref), Discard, &cancel);
    let gix_worktree_add_ok = gix_wt_add_res.is_ok() && wt_gix.join("base.txt").exists();
    assert!(gix_worktree_add_ok, "gix add_worktree failed");

    std::fs::write(wt_gix.join("dirty.txt"), "uncommitted\n").unwrap();
    let gix_dirty_res = gix_wt_repo.remove_worktree(&wt_gix, WtForce::Never, Discard);
    let gix_worktree_dirty_remove_rejected = gix_dirty_res.is_err();
    assert!(gix_worktree_dirty_remove_rejected, "gix remove_worktree(Force::Never) must reject dirty worktree");

    std::fs::remove_file(wt_gix.join("dirty.txt")).unwrap();
    let gix_clean_res = gix_wt_repo.remove_worktree(&wt_gix, WtForce::Never, Discard);
    let gix_worktree_clean_remove_ok = gix_clean_res.is_ok();
    assert!(gix_worktree_clean_remove_ok, "gix clean remove_worktree failed");

    let report = GixComparisonReport {
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        gix_version: "0.91.0",
        gix_license: "MIT OR Apache-2.0",
        git_cli_version,
        fixture_100k_gen_ms,
        workspace_50_repos_status: WorkspaceStatusBench {
            repo_count: 50,
            dirty_repo_count: 10,
            gix_dirty_detected: gix_dirty_count,
            cli_dirty_detected: cli_dirty_count,
            gix: gix_ws_stats,
            git_cli: cli_ws_stats,
        },
        linear_100k_history: Linear100kBench {
            first_500_parity_exact_order_no_cg: linear_500_parity_nocg,
            first_500_parity_exact_order_with_cg: linear_500_parity_cg,
            full_count: 100_000,
            gix_first_500_no_cg: gix_500_nocg,
            git_cli_first_500_no_cg: cli_500_nocg,
            gix_full_count_no_cg: gix_full_nocg,
            git_cli_full_count_no_cg: cli_full_nocg,
            commit_graph_write_ms,
            gix_first_500_with_cg: gix_500_cg,
            git_cli_first_500_with_cg: cli_500_cg,
            gix_full_count_with_cg: gix_full_cg,
            git_cli_full_count_with_cg: cli_full_cg,
        },
        skewed_merge_dag: SkewedMergeBench {
            total_commits: skewed_total,
            gix_date_order_first_500_exact_eq_cli_date_order: skewed_date_exact,
            gix_date_order_first_500_set_eq_cli_date_order: skewed_date_set_eq,
            gix_topo_order_first_500_exact_eq_cli_date_order: skewed_topo_exact,
            gix_by_commit_time_first_500_exact_eq_cli_date_order: skewed_time_exact,
            gix_date_order_first_500: gix_skewed_stats,
            git_cli_date_order_first_500: cli_skewed_stats,
        },
        korean_utf8_status: KoreanPathResult {
            expected_utf8_path: expected_ko,
            gix_detected_paths,
            exact_utf8_match,
        },
        worktree_probe: WorktreeProbeResult {
            gix_listed_linked_worktrees,
            gix_listed_including_main,
            gix_has_add_remove_worktree_api: true,
            gix_has_prune_move_repair_api: false,
            gix_worktree_add_ok,
            gix_worktree_dirty_remove_rejected,
            gix_worktree_clean_remove_ok,
            git_cli_worktree_add_ok,
            git_cli_dirty_remove_rejected,
            git_cli_clean_remove_ok,
        },
        wave2_git2_reference_notes: Wave2Git2Reference {
            source_commit_note: "Wave 2 spike/m0-wave2:spikes/m0/SP-10/raw/sp10-benchmark.json (libgit2 via git2)",
            workspace_50_repos_warm_p50_ms: 153.636,
            linear_100k_full_count_warm_p50_ms: 673.895,
            linear_100k_topo_time_500_warm_p50_ms: 690.038,
            skewed_merge_topo_time_500_warm_p50_ms: 27.1,
            libgit2_license_note: "GPLv2 with linking exception (static linking vs Apache-2.0 distribution review noted)",
        },
    };

    let json = serde_json::to_string_pretty(&report).unwrap();
    println!("{}", json);
    let _ = std::fs::remove_dir_all(&base_tmp);
}
