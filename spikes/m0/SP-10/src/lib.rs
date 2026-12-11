#[cfg(windows)]
#[link(name = "advapi32")]
extern "C" {}

use git2::{DiffOptions, Repository, Sort, StatusOptions};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeDeleteOutcome {
    Deleted,
    RefusedDirty { modified_or_untracked: usize },
}

pub fn count_dirty_entries(worktree_path: &Path) -> Result<usize, git2::Error> {
    let repo = Repository::open(worktree_path)?;
    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(true)
        .exclude_submodules(true);
    let statuses = repo.statuses(Some(&mut opts))?;
    Ok(statuses
        .iter()
        .filter(|s| !s.status().is_ignored())
        .count())
}

/// Refuses to remove a worktree if it contains dirty or untracked files (unless `force=true`).
/// Passes `--force` to `git worktree remove` ONLY when `force == true`.
pub fn safe_remove_worktree(
    main_repo_path: &Path,
    worktree_name: &str,
    worktree_path: &Path,
    force: bool,
) -> Result<WorktreeDeleteOutcome, String> {
    let dirty = count_dirty_entries(worktree_path).map_err(|e| e.to_string())?;
    if dirty > 0 && !force {
        return Ok(WorktreeDeleteOutcome::RefusedDirty {
            modified_or_untracked: dirty,
        });
    }
    let repo_str = main_repo_path.display().to_string();
    let wt_str = worktree_path.display().to_string();
    let mut args = vec!["-C", &repo_str, "worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(&wt_str);

    let out = Command::new("git")
        .args(&args)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "git worktree remove failed for '{}': {}",
            worktree_name,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(WorktreeDeleteOutcome::Deleted)
}

pub fn git2_revwalk_oids(
    repo_path: &Path,
    sort: Sort,
    max_items: Option<usize>,
) -> Result<Vec<String>, git2::Error> {
    let repo = Repository::open(repo_path)?;
    let mut walk = repo.revwalk()?;
    walk.set_sorting(sort)?;
    walk.push_head()?;
    let mut oids = Vec::with_capacity(max_items.unwrap_or(1024));
    for oid in walk {
        let oid = oid?;
        oids.push(oid.to_string());
        if let Some(limit) = max_items {
            if oids.len() >= limit {
                break;
            }
        }
    }
    Ok(oids)
}

pub fn git_cli_revlist_oids(
    repo_path: &Path,
    extra_args: &[&str],
    limit: usize,
) -> Result<Vec<String>, String> {
    let repo_str = repo_path.display().to_string();
    let limit_str = limit.to_string();
    let mut args = vec!["-C", &repo_str, "rev-list"];
    args.extend_from_slice(extra_args);
    args.extend_from_slice(&["-n", &limit_str, "HEAD"]);
    let out = Command::new("git")
        .args(&args)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "git rev-list failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect())
}

pub fn git2_revwalk_count(repo_path: &Path, max_items: Option<usize>) -> Result<usize, git2::Error> {
    Ok(git2_revwalk_oids(repo_path, Sort::TOPOLOGICAL | Sort::TIME, max_items)?.len())
}

pub fn git2_head_diff_paths(repo_path: &Path) -> Result<Vec<String>, git2::Error> {
    let repo = Repository::open(repo_path)?;
    let head = repo.head()?.peel_to_commit()?;
    let parent = head.parent(0)?;
    let head_tree = head.tree()?;
    let parent_tree = parent.tree()?;
    let mut opts = DiffOptions::new();
    let diff = repo.diff_tree_to_tree(Some(&parent_tree), Some(&head_tree), Some(&mut opts))?;
    let mut paths = Vec::new();
    for d in diff.deltas() {
        if let Some(p) = d.new_file().path() {
            paths.push(p.to_string_lossy().into_owned());
        }
    }
    Ok(paths)
}

/// Executes non-interactive fetch (`GIT_TERMINAL_PROMPT=0`) against an explicit remote/url,
/// returning a structured error on auth/missing remote without hanging on credential prompts.
pub fn fetch_noninteractive(repo_path: &Path, remote_or_url: &str) -> Result<(), String> {
    let repo_str = repo_path.display().to_string();
    let out = Command::new("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["-C", &repo_str, "fetch", "--quiet", remote_or_url])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "git fetch '{}' failed (exit={:?}): {}",
            remote_or_url,
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}
