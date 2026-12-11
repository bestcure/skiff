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
    let out = Command::new("git")
        .args([
            "-C",
            &main_repo_path.display().to_string(),
            "worktree",
            "remove",
            "--force",
            &worktree_path.display().to_string(),
        ])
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

pub fn git2_revwalk_count(repo_path: &Path, max_items: Option<usize>) -> Result<usize, git2::Error> {
    let repo = Repository::open(repo_path)?;
    let mut walk = repo.revwalk()?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)?;
    walk.push_head()?;
    let mut count = 0usize;
    for oid in walk {
        let _ = oid?;
        count += 1;
        if let Some(limit) = max_items {
            if count >= limit {
                break;
            }
        }
    }
    Ok(count)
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
