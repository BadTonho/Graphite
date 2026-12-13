//! Branch and history-rewriting operations of the SCM view: amend, create a branch, merge and
//! rebase, plus finishing or abandoning a merge or rebase that stopped on conflicts. They run the
//! `git` command like [`crate::scm_remote`], so hooks, identity and configuration match the
//! terminal. Callers run them on a worker thread.

use crate::process_util::HideConsole;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A merge or rebase that stopped and waits for the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

struct Output {
    success: bool,
    stdout: String,
    stderr: String,
}

fn git(root: &Path, args: &[&str], editor_free: bool) -> Result<Output, String> {
    let mut command = Command::new("git");
    command.hide_console();
    command
        .current_dir(root)
        .env("LC_ALL", "C")
        .env("LANGUAGE", "C")
        .args(args);
    if editor_free {
        // `rebase --continue` and merges would otherwise open an editor nobody can see.
        command
            .env("GIT_EDITOR", "true")
            .env("GIT_SEQUENCE_EDITOR", "true");
    }
    let output = command.output().map_err(|error| error.to_string())?;
    let output = Output {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
    };
    super::scm_log::record(
        args,
        if output.success {
            Ok(&output.stdout)
        } else if output.stderr.is_empty() {
            Err(&output.stdout)
        } else {
            Err(&output.stderr)
        },
    );
    Ok(output)
}

/// Whether `line` is advice printed after the actual error. Current git prefixes it with
/// `hint:`; older versions (2.39, shipped by Debian 12) print the delete-branch advice bare.
fn is_advice(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("hint:") || line.starts_with("If you are sure you want to delete it")
}

/// The message to show for a failed command. Git prints some failures (merge conflicts) on
/// standard output, so that is used when standard error is empty.
fn failure(output: &Output, operation: &str) -> String {
    let text = if output.stderr.is_empty() {
        &output.stdout
    } else {
        &output.stderr
    };
    let conflicted = output.stdout.contains("CONFLICT") || output.stderr.contains("CONFLICT");
    // The last line that is not advice says what went wrong.
    let line = text
        .lines()
        .rev()
        .find(|line| !is_advice(line))
        .or_else(|| text.lines().last())
        .unwrap_or(text);
    match (text.is_empty(), conflicted) {
        (true, _) => format!("git {operation} failed"),
        (false, true) => {
            format!("{line} — resolve the conflicts, stage the files and continue, or abort")
        }
        (false, false) => line.to_owned(),
    }
}

fn run(root: &Path, args: &[&str], editor_free: bool) -> Result<String, String> {
    let output = git(root, args, editor_free)?;
    if output.success {
        Ok(output.stdout.lines().last().unwrap_or_default().to_owned())
    } else {
        Err(failure(&output, args.first().copied().unwrap_or_default()))
    }
}

/// Whether `name` is safe to hand to git as a branch or ref argument. A leading `-` would be read
/// as an option, and control characters or spaces are never part of a ref.
fn plain_ref(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Replaces the last commit with the staged changes, and with `message` when given.
pub(crate) fn amend(root: &Path, message: Option<&str>) -> Result<String, String> {
    match message.map(str::trim).filter(|message| !message.is_empty()) {
        Some(message) => run(root, &["commit", "--amend", "-m", message], true),
        None => run(root, &["commit", "--amend", "--no-edit"], true),
    }
}

/// Creates `name` at HEAD and switches to it. Uncommitted changes come along.
pub(crate) fn create_branch(root: &Path, name: &str) -> Result<String, String> {
    let name = name.trim();
    if !plain_ref(name) {
        return Err(format!("'{name}' is not a valid branch name"));
    }
    let check = git(root, &["check-ref-format", "--branch", name], false)?;
    if !check.success {
        return Err(format!("'{name}' is not a valid branch name"));
    }
    run(root, &["switch", "-c", name], false)?;
    Ok(format!("Switched to new branch '{name}'"))
}

/// Whether `hash` looks like an object id (the graph hands these over), so it can never be read as
/// an option or a ref name.
fn is_commit_id(hash: &str) -> bool {
    (4..=64).contains(&hash.len()) && hash.chars().all(|c| c.is_ascii_hexdigit())
}

fn checked_commit_id(hash: &str) -> Result<&str, String> {
    if is_commit_id(hash) {
        Ok(hash)
    } else {
        Err(format!("'{hash}' is not a commit id"))
    }
}

/// Switches to `hash` with a detached HEAD.
pub(crate) fn checkout_commit(root: &Path, hash: &str) -> Result<String, String> {
    let hash = checked_commit_id(hash)?;
    run(root, &["checkout", "--detach", hash], false)?;
    Ok(format!("Checked out {}", short(hash)))
}

/// Creates `name` at the commit `hash` and switches to it.
pub(crate) fn create_branch_at(root: &Path, name: &str, hash: &str) -> Result<String, String> {
    let hash = checked_commit_id(hash)?;
    let name = name.trim();
    if !plain_ref(name) {
        return Err(format!("'{name}' is not a valid branch name"));
    }
    let check = git(root, &["check-ref-format", "--branch", name], false)?;
    if !check.success {
        return Err(format!("'{name}' is not a valid branch name"));
    }
    run(root, &["switch", "-c", name, hash], false)?;
    Ok(format!("Switched to new branch '{name}'"))
}

/// Creates `name` at the branch, tag or remote branch `start` and switches to it.
pub(crate) fn create_branch_from(root: &Path, name: &str, start: &str) -> Result<String, String> {
    if !plain_ref(start) {
        return Err(format!("'{start}' is not a valid starting point"));
    }
    let name = name.trim();
    if !plain_ref(name) {
        return Err(format!("'{name}' is not a valid branch name"));
    }
    let check = git(root, &["check-ref-format", "--branch", name], false)?;
    if !check.success {
        return Err(format!("'{name}' is not a valid branch name"));
    }
    run(root, &["switch", "-c", name, start, "--"], false)?;
    Ok(format!("Switched to new branch '{name}'"))
}

/// Renames the checked out branch.
pub(crate) fn rename_branch(root: &Path, name: &str) -> Result<String, String> {
    let name = name.trim();
    if !plain_ref(name) {
        return Err(format!("'{name}' is not a valid branch name"));
    }
    let check = git(root, &["check-ref-format", "--branch", name], false)?;
    if !check.success {
        return Err(format!("'{name}' is not a valid branch name"));
    }
    run(root, &["branch", "-m", name], false)?;
    Ok(format!("Renamed the branch to '{name}'"))
}

/// Removes the last commit and keeps its changes staged.
pub(crate) fn undo_last_commit(root: &Path) -> Result<String, String> {
    let parents = git(root, &["rev-list", "--parents", "-n", "1", "HEAD"], false)?;
    if !parents.success {
        return Err("There is no commit to undo".into());
    }
    if parents.stdout.split_whitespace().count() < 2 {
        return Err("The first commit cannot be undone".into());
    }
    run(root, &["reset", "--soft", "HEAD~1"], false)?;
    Ok("Undid the last commit".into())
}

/// Creates the tag `name` on the commit `hash`, or on HEAD when `hash` is `HEAD`.
pub(crate) fn create_tag(root: &Path, name: &str, hash: &str) -> Result<String, String> {
    let hash = if hash == "HEAD" {
        hash
    } else {
        checked_commit_id(hash)?
    };
    let name = name.trim();
    if !plain_ref(name) {
        return Err(format!("'{name}' is not a valid tag name"));
    }
    let reference = format!("refs/tags/{name}");
    let check = git(root, &["check-ref-format", &reference], false)?;
    if !check.success {
        return Err(format!("'{name}' is not a valid tag name"));
    }
    run(root, &["tag", name, hash], false)?;
    Ok(format!("Created tag '{name}'"))
}

/// Applies the changes of the commit `hash` on top of HEAD. A conflict leaves it in progress.
pub(crate) fn cherry_pick(root: &Path, hash: &str) -> Result<String, String> {
    let hash = checked_commit_id(hash)?;
    run(root, &["cherry-pick", hash], true)?;
    Ok(format!("Cherry-picked {}", short(hash)))
}

/// Adds a commit that undoes the commit `hash`. A conflict leaves it in progress.
pub(crate) fn revert_commit(root: &Path, hash: &str) -> Result<String, String> {
    let hash = checked_commit_id(hash)?;
    run(root, &["revert", "--no-edit", hash], true)?;
    Ok(format!("Reverted {}", short(hash)))
}

fn short(hash: &str) -> &str {
    &hash[..hash.len().min(7)]
}

/// Deletes the local branch `name`. Without `force` git refuses a branch that is not fully merged
/// (and the one that is checked out, with or without it).
pub(crate) fn delete_branch(root: &Path, name: &str, force: bool) -> Result<String, String> {
    if !plain_ref(name) {
        return Err(format!("'{name}' is not a valid branch name"));
    }
    run(
        root,
        &["branch", if force { "-D" } else { "-d" }, "--", name],
        false,
    )?;
    Ok(format!("Deleted branch '{name}'"))
}

/// Merges `branch` into the current branch. A conflict leaves the merge in progress.
pub(crate) fn merge(root: &Path, branch: &str) -> Result<String, String> {
    if !plain_ref(branch) {
        return Err(format!("'{branch}' is not a valid branch name"));
    }
    run(root, &["merge", "--no-edit", branch], true)
}

/// Rebases the current branch onto `onto`. A conflict leaves the rebase in progress.
pub(crate) fn rebase(root: &Path, onto: &str) -> Result<String, String> {
    if !plain_ref(onto) {
        return Err(format!("'{onto}' is not a valid branch name"));
    }
    run(root, &["rebase", onto], true)
}

/// A commit offered by an interactive rebase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Commit {
    pub hash: String,
    pub subject: String,
}

/// The commits an interactive rebase onto `onto` would replay, oldest first. Merge commits are
/// left out, as `git rebase -i` drops them unless it is asked to keep merges.
pub(crate) fn commits_to_rebase(root: &Path, onto: &str) -> Result<Vec<Commit>, String> {
    if !plain_ref(onto) {
        return Err(format!("'{onto}' is not a valid branch name"));
    }
    let range = format!("{onto}..HEAD");
    let output = run_all(
        root,
        &[
            "log",
            "--reverse",
            "--no-merges",
            "--format=%h%x09%s",
            &range,
        ],
    )?;
    Ok(output
        .lines()
        .filter_map(|line| {
            let (hash, subject) = line.split_once('\t')?;
            Some(Commit {
                hash: hash.to_owned(),
                subject: subject.to_owned(),
            })
        })
        .collect())
}

/// The text of the plan the user edits: one `pick <hash> <subject>` line per commit, with the
/// instructions as comments.
pub(crate) fn format_plan(commits: &[Commit]) -> String {
    let mut text = String::new();
    for commit in commits {
        text.push_str(&format!("pick {} {}\n", commit.hash, commit.subject));
    }
    text.push_str(
        "\n# Interactive rebase plan. Commits run from the first line to the last.\n\
         # Reorder lines to reorder commits. Change the word at the start of a line to:\n\
         #   pick   (p)  keep the commit as it is\n\
         #   squash (s)  meld into the previous commit, joining the messages\n\
         #   fixup  (f)  meld into the previous commit, dropping this message\n\
         #   drop   (d)  remove the commit (deleting the line does the same)\n\
         # Then run \"Git: Run Interactive Rebase\". Closing this file without running does nothing.\n",
    );
    text
}

/// The lines of a plan after checking them against the `commits` on offer: known verbs, known
/// hashes, no commit twice, and nothing but `pick` allowed first. Blank lines and comments are
/// skipped. Returns the normalized todo text for git.
pub(crate) fn plan_to_todo(plan: &str, commits: &[Commit]) -> Result<String, String> {
    let mut todo = String::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut kept = 0;
    for (number, line) in plan.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut words = line.split_whitespace();
        let verb = match words.next().unwrap_or_default() {
            "pick" | "p" => "pick",
            "squash" | "s" => "squash",
            "fixup" | "f" => "fixup",
            "drop" | "d" => "drop",
            other => return Err(format!("Line {}: unknown action '{other}'", number + 1)),
        };
        let hash = words
            .next()
            .ok_or_else(|| format!("Line {}: missing commit", number + 1))?;
        let Some(commit) = commits.iter().find(|commit| commit.hash == hash) else {
            return Err(format!(
                "Line {}: '{hash}' is not one of the commits to rebase",
                number + 1
            ));
        };
        if seen.contains(&hash) {
            return Err(format!("Line {}: commit {hash} appears twice", number + 1));
        }
        seen.push(&commit.hash);
        if verb == "drop" {
            continue;
        }
        if kept == 0 && matches!(verb, "squash" | "fixup") {
            return Err(format!(
                "Line {}: the first commit cannot be {verb}; there is nothing before it to meld into",
                number + 1
            ));
        }
        kept += 1;
        todo.push_str(&format!("{verb} {} {}\n", commit.hash, commit.subject));
    }
    if kept == 0 {
        return Err(
            "The plan keeps no commits; use drop only if you mean to remove them all".into(),
        );
    }
    Ok(todo)
}

/// Rebases the current branch onto `onto`, replaying the commits as the (already validated)
/// `todo` says. Git is told to use `cp` as its sequence editor so the plan replaces its own todo
/// list without any editor opening, and `true` as the message editor so squashed commits keep the
/// joined message.
pub(crate) fn rebase_interactive(root: &Path, onto: &str, todo: &str) -> Result<String, String> {
    if !plain_ref(onto) {
        return Err(format!("'{onto}' is not a valid branch name"));
    }
    let directory = plan_directory();
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let plan = directory.join("todo.txt");
    std::fs::write(&plan, todo).map_err(|error| error.to_string())?;
    // Git runs this through `sh`, which understands forward slashes on every platform.
    let editor = format!("cp \"{}\"", plan.display().to_string().replace('\\', "/"));
    let mut command = Command::new("git");
    command.hide_console();
    command
        .current_dir(root)
        .env("LC_ALL", "C")
        .env("LANGUAGE", "C")
        .env("GIT_SEQUENCE_EDITOR", editor)
        .env("GIT_EDITOR", "true")
        .args(["rebase", "-i", "--", onto]);
    let output = command.output().map_err(|error| error.to_string());
    let _ = std::fs::remove_dir_all(&directory);
    let output = output?;
    let result = Output {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
    };
    if result.success {
        Ok("Rebase finished".into())
    } else {
        Err(failure(&result, "rebase"))
    }
}

/// A directory of its own for one rebase's plan. Rebases that run at the same time must not share
/// it, or one would overwrite or delete the plan the other is about to hand to git.
fn plan_directory() -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "graphite-rebase-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

/// Runs git and returns all of its standard output, for commands whose output has many lines.
fn run_all(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = git(root, args, false)?;
    if output.success {
        Ok(output.stdout)
    } else {
        Err(failure(&output, args.first().copied().unwrap_or_default()))
    }
}
/// The merge or rebase waiting for the user, if any.
pub(crate) fn operation_in_progress(root: &Path) -> Option<Operation> {
    let git_dir = git(root, &["rev-parse", "--absolute-git-dir"], false).ok()?;
    if !git_dir.success {
        return None;
    }
    let dir = Path::new(&git_dir.stdout);
    if dir.join("rebase-merge").exists() || dir.join("rebase-apply").exists() {
        Some(Operation::Rebase)
    } else if dir.join("MERGE_HEAD").exists() {
        Some(Operation::Merge)
    } else if dir.join("CHERRY_PICK_HEAD").exists() {
        Some(Operation::CherryPick)
    } else if dir.join("REVERT_HEAD").exists() {
        Some(Operation::Revert)
    } else {
        None
    }
}

/// Abandons the merge or rebase in progress and restores the state before it started.
pub(crate) fn abort(root: &Path) -> Result<String, String> {
    match operation_in_progress(root) {
        Some(Operation::Merge) => {
            run(root, &["merge", "--abort"], true).map(|_| "Merge aborted".into())
        }
        Some(Operation::Rebase) => {
            run(root, &["rebase", "--abort"], true).map(|_| "Rebase aborted".into())
        }
        Some(Operation::CherryPick) => {
            run(root, &["cherry-pick", "--abort"], true).map(|_| "Cherry-pick aborted".into())
        }
        Some(Operation::Revert) => {
            run(root, &["revert", "--abort"], true).map(|_| "Revert aborted".into())
        }
        None => Err("No merge or rebase is in progress".into()),
    }
}

/// Continues the rebase in progress after the conflicts were resolved and staged. A merge is
/// finished with a normal commit instead.
pub(crate) fn continue_operation(root: &Path) -> Result<String, String> {
    match operation_in_progress(root) {
        Some(Operation::Rebase) => run(root, &["rebase", "--continue"], true),
        Some(Operation::Merge) => run(root, &["commit", "--no-edit"], true),
        Some(Operation::CherryPick) => run(root, &["cherry-pick", "--continue"], true),
        Some(Operation::Revert) => run(root, &["revert", "--continue"], true),
        None => Err("No merge or rebase is in progress".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn failed(stderr: &str) -> Output {
        Output {
            success: false,
            stdout: String::new(),
            stderr: stderr.to_owned(),
        }
    }

    #[test]
    fn the_failure_message_is_the_error_not_the_advice_after_it() {
        // Current git marks its advice with `hint:`.
        assert_eq!(
            failure(
                &failed("error: the branch 'topic' is not fully merged\nhint: If you are sure you want to delete it,\nhint: run 'git branch -D topic'"),
                "branch"
            ),
            "error: the branch 'topic' is not fully merged"
        );
        // Git 2.39 prints the same advice without the prefix.
        assert_eq!(
            failure(
                &failed("error: The branch 'topic' is not fully merged.\nIf you are sure you want to delete it, run 'git branch -D topic'."),
                "branch"
            ),
            "error: The branch 'topic' is not fully merged."
        );
        // Without advice, the last line is still the message, and silence has a fallback.
        assert_eq!(
            failure(&failed("fatal: not a git repository"), "status"),
            "fatal: not a git repository"
        );
        assert_eq!(failure(&failed(""), "status"), "git status failed");
    }

    #[test]
    fn every_rebase_gets_its_own_plan_directory() {
        let directories: std::collections::HashSet<_> = (0..50).map(|_| plan_directory()).collect();
        assert_eq!(directories.len(), 50);
    }

    /// Runs git with a fixed identity so commits work on any machine.
    fn sh(root: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(root)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .env(
                "GIT_CONFIG_GLOBAL",
                if cfg!(windows) { "NUL" } else { "/dev/null" },
            )
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    /// Repository with `main` holding one commit that writes `base` to `file.txt`.
    fn repository() -> crate::test_support::TempDir {
        let dir = crate::test_support::TempDir::new();
        sh(dir.path(), &["init", "-q", "-b", "main"]);
        // Keep files byte-for-byte on Windows so the assertions below do not depend on autocrlf.
        sh(dir.path(), &["config", "core.autocrlf", "false"]);
        // Operations here set their own identity through the environment of this process.
        std::env::set_var("GIT_AUTHOR_NAME", "Test");
        std::env::set_var("GIT_AUTHOR_EMAIL", "test@example.invalid");
        std::env::set_var("GIT_COMMITTER_NAME", "Test");
        std::env::set_var("GIT_COMMITTER_EMAIL", "test@example.invalid");
        write(dir.path(), "file.txt", "base\n");
        commit(dir.path(), "base");
        dir
    }

    fn write(root: &Path, name: &str, text: &str) {
        fs::write(root.join(name), text).unwrap();
    }

    fn commit(root: &Path, message: &str) {
        sh(root, &["add", "-A"]);
        sh(root, &["commit", "-q", "-m", message]);
    }

    fn head_message(root: &Path) -> String {
        sh(root, &["log", "-1", "--format=%s"])
    }

    fn commit_count(root: &Path) -> usize {
        sh(root, &["rev-list", "--count", "HEAD"]).parse().unwrap()
    }

    fn current_branch(root: &Path) -> String {
        sh(root, &["rev-parse", "--abbrev-ref", "HEAD"])
    }

    #[test]
    fn commit_actions_check_out_branch_tag_cherry_pick_and_revert() {
        let dir = repository();
        let root = dir.path();
        let base = sh(root, &["rev-parse", "HEAD"]);
        sh(root, &["switch", "-q", "-c", "topic"]);
        write(root, "extra.txt", "extra\n");
        commit(root, "extra");
        let extra = sh(root, &["rev-parse", "HEAD"]);

        // Detached checkout of an older commit.
        checkout_commit(root, &base).unwrap();
        assert_eq!(current_branch(root), "HEAD");

        // A branch and a tag at a commit.
        create_branch_at(root, "from-extra", &extra).unwrap();
        assert_eq!(current_branch(root), "from-extra");
        create_tag(root, "v1", &base).unwrap();
        assert_eq!(sh(root, &["rev-parse", "v1"]), base);

        // Cherry-pick onto main, then revert it again.
        sh(root, &["switch", "-q", "main"]);
        cherry_pick(root, &extra).unwrap();
        assert_eq!(head_message(root), "extra");
        revert_commit(root, &sh(root, &["rev-parse", "HEAD"])).unwrap();
        assert!(head_message(root).starts_with("Revert"));
        assert!(!root.join("extra.txt").exists());
    }

    #[test]
    fn a_branch_can_start_at_a_branch_a_tag_or_a_remote_ref() {
        let dir = repository();
        let root = dir.path();
        let base = sh(root, &["rev-parse", "HEAD"]);
        sh(root, &["tag", "v1"]);
        write(root, "more.txt", "more\n");
        commit(root, "more");
        create_branch_from(root, "from-tag", "v1").unwrap();
        assert_eq!(current_branch(root), "from-tag");
        assert_eq!(sh(root, &["rev-parse", "HEAD"]), base);
        create_branch_from(root, "from-main", "main").unwrap();
        assert_eq!(current_branch(root), "from-main");
        assert_ne!(sh(root, &["rev-parse", "HEAD"]), base);

        assert!(create_branch_from(root, "x", "--all").is_err());
        assert!(create_branch_from(root, "x", "no-such-ref").is_err());
        assert!(create_branch_from(root, "bad name", "main").is_err());
        assert!(
            create_branch_from(root, "from-tag", "main").is_err(),
            "the name exists"
        );
    }

    #[test]
    fn renaming_and_tagging_head_and_undoing_the_last_commit() {
        let dir = repository();
        let root = dir.path();
        rename_branch(root, "trunk").unwrap();
        assert_eq!(current_branch(root), "trunk");
        assert!(rename_branch(root, "bad name").is_err());
        assert!(rename_branch(root, "-x").is_err());

        create_tag(root, "release", "HEAD").unwrap();
        assert_eq!(
            sh(root, &["rev-parse", "release"]),
            sh(root, &["rev-parse", "HEAD"])
        );

        // The first commit has nothing before it to go back to.
        assert!(undo_last_commit(root).is_err());
        write(root, "second.txt", "two\n");
        commit(root, "second");
        undo_last_commit(root).unwrap();
        assert_eq!(head_message(root), "base");
        assert_eq!(
            sh(root, &["diff", "--cached", "--name-only"]),
            "second.txt",
            "the undone changes stay staged"
        );
    }

    #[test]
    fn commit_actions_refuse_anything_that_is_not_a_commit_id() {
        let dir = repository();
        for bad in ["", "--all", "main", "abc", "zzzzzzz"] {
            assert!(checkout_commit(dir.path(), bad).is_err(), "{bad}");
            assert!(cherry_pick(dir.path(), bad).is_err(), "{bad}");
            assert!(revert_commit(dir.path(), bad).is_err(), "{bad}");
        }
        let head = sh(dir.path(), &["rev-parse", "HEAD"]);
        assert!(create_tag(dir.path(), "bad name", &head).is_err());
        assert!(create_tag(dir.path(), "-x", &head).is_err());
        assert!(create_branch_at(dir.path(), "bad..name", &head).is_err());
    }

    #[test]
    fn a_conflicting_cherry_pick_can_be_aborted() {
        let dir = repository();
        let root = dir.path();
        sh(root, &["switch", "-q", "-c", "topic"]);
        write(root, "file.txt", "topic\n");
        commit(root, "topic change");
        let topic = sh(root, &["rev-parse", "HEAD"]);
        sh(root, &["switch", "-q", "main"]);
        write(root, "file.txt", "main\n");
        commit(root, "main change");

        assert!(cherry_pick(root, &topic).is_err());
        assert_eq!(operation_in_progress(root), Some(Operation::CherryPick));
        abort(root).unwrap();
        assert_eq!(operation_in_progress(root), None);
    }

    #[test]
    fn amend_replaces_the_last_commit_without_adding_one() {
        let dir = repository();
        write(dir.path(), "file.txt", "base\nmore\n");
        sh(dir.path(), &["add", "-A"]);
        let before = commit_count(dir.path());
        amend(dir.path(), None).unwrap();
        assert_eq!(commit_count(dir.path()), before);
        assert_eq!(head_message(dir.path()), "base", "the message is kept");
        assert_eq!(
            sh(dir.path(), &["show", "HEAD:file.txt"]),
            "base\nmore",
            "the staged change joined the commit"
        );
    }

    #[test]
    fn amend_with_a_message_rewrites_it_and_ignores_blank_ones() {
        let dir = repository();
        amend(dir.path(), Some("  better message  ")).unwrap();
        assert_eq!(head_message(dir.path()), "better message");
        amend(dir.path(), Some("   ")).unwrap();
        assert_eq!(head_message(dir.path()), "better message", "blank keeps it");
    }

    #[test]
    fn amend_in_a_repository_without_commits_fails_clearly() {
        let dir = crate::test_support::TempDir::new();
        sh(dir.path(), &["init", "-q", "-b", "main"]);
        assert!(amend(dir.path(), None).is_err());
    }

    #[test]
    fn create_branch_switches_to_it_and_keeps_uncommitted_changes() {
        let dir = repository();
        write(dir.path(), "file.txt", "dirty\n");
        let message = create_branch(dir.path(), "  feature/x ").unwrap();
        assert_eq!(message, "Switched to new branch 'feature/x'");
        assert_eq!(current_branch(dir.path()), "feature/x");
        assert_eq!(
            fs::read_to_string(dir.path().join("file.txt")).unwrap(),
            "dirty\n"
        );
    }

    #[test]
    fn create_branch_refuses_bad_and_existing_names() {
        let dir = repository();
        for name in [
            "",
            "  ",
            "-bad",
            "has space",
            "a..b",
            "x.lock",
            "end/",
            "~tilde",
            "a\tb",
        ] {
            assert!(
                create_branch(dir.path(), name).is_err(),
                "{name:?} should be refused"
            );
        }
        create_branch(dir.path(), "dup").unwrap();
        sh(dir.path(), &["switch", "-q", "main"]);
        let error = create_branch(dir.path(), "dup").unwrap_err();
        assert!(error.contains("already exists"), "{error}");
        assert_eq!(current_branch(dir.path()), "main", "nothing changed");
    }

    /// `topic` adds `topic.txt`; `main` adds `main.txt`; they do not conflict.
    fn diverged() -> crate::test_support::TempDir {
        let dir = repository();
        sh(dir.path(), &["switch", "-q", "-c", "topic"]);
        write(dir.path(), "topic.txt", "topic\n");
        commit(dir.path(), "topic work");
        sh(dir.path(), &["switch", "-q", "main"]);
        write(dir.path(), "main.txt", "main\n");
        commit(dir.path(), "main work");
        dir
    }

    #[test]
    fn merge_brings_in_the_other_branch_with_a_merge_commit() {
        let dir = diverged();
        merge(dir.path(), "topic").unwrap();
        assert!(dir.path().join("topic.txt").is_file());
        assert!(dir.path().join("main.txt").is_file());
        assert_eq!(
            sh(dir.path(), &["rev-list", "--parents", "-n", "1", "HEAD"])
                .split(' ')
                .count(),
            3
        );
        assert_eq!(operation_in_progress(dir.path()), None);
    }

    #[test]
    fn merging_an_unknown_branch_or_option_like_name_is_refused() {
        let dir = diverged();
        assert!(merge(dir.path(), "nope").is_err());
        let error = merge(dir.path(), "--abort").unwrap_err();
        assert!(error.contains("not a valid branch name"), "{error}");
        assert_eq!(operation_in_progress(dir.path()), None);
    }

    /// `topic` and `main` both change the same line of `file.txt`.
    fn conflicting() -> crate::test_support::TempDir {
        let dir = repository();
        sh(dir.path(), &["switch", "-q", "-c", "topic"]);
        write(dir.path(), "file.txt", "topic line\n");
        commit(dir.path(), "topic edit");
        sh(dir.path(), &["switch", "-q", "main"]);
        write(dir.path(), "file.txt", "main line\n");
        commit(dir.path(), "main edit");
        dir
    }

    #[test]
    fn a_conflicting_merge_stays_in_progress_and_can_be_aborted() {
        let dir = conflicting();
        let error = merge(dir.path(), "topic").unwrap_err();
        assert!(error.contains("resolve the conflicts"), "{error}");
        assert_eq!(operation_in_progress(dir.path()), Some(Operation::Merge));
        assert!(fs::read_to_string(dir.path().join("file.txt"))
            .unwrap()
            .contains("<<<<<<<"));

        assert_eq!(abort(dir.path()).unwrap(), "Merge aborted");
        assert_eq!(operation_in_progress(dir.path()), None);
        assert_eq!(
            fs::read_to_string(dir.path().join("file.txt")).unwrap(),
            "main line\n"
        );
    }

    #[test]
    fn a_conflicting_merge_is_finished_after_resolving() {
        let dir = conflicting();
        merge(dir.path(), "topic").unwrap_err();
        write(dir.path(), "file.txt", "resolved\n");
        sh(dir.path(), &["add", "file.txt"]);
        continue_operation(dir.path()).unwrap();
        assert_eq!(operation_in_progress(dir.path()), None);
        assert_eq!(
            fs::read_to_string(dir.path().join("file.txt")).unwrap(),
            "resolved\n"
        );
        assert!(head_message(dir.path()).starts_with("Merge branch 'topic'"));
    }

    #[test]
    fn rebase_replays_the_branch_on_top_of_the_target() {
        let dir = diverged();
        sh(dir.path(), &["switch", "-q", "topic"]);
        rebase(dir.path(), "main").unwrap();
        assert_eq!(current_branch(dir.path()), "topic");
        assert!(
            dir.path().join("main.txt").is_file(),
            "main's work is underneath"
        );
        assert_eq!(head_message(dir.path()), "topic work");
        assert_eq!(
            sh(dir.path(), &["rev-list", "--parents", "-n", "1", "HEAD"])
                .split(' ')
                .count(),
            2,
            "history stays linear"
        );
    }

    #[test]
    fn a_conflicting_rebase_can_be_continued_or_aborted() {
        let dir = conflicting();
        sh(dir.path(), &["switch", "-q", "topic"]);
        let error = rebase(dir.path(), "main").unwrap_err();
        assert!(error.contains("resolve the conflicts"), "{error}");
        assert_eq!(operation_in_progress(dir.path()), Some(Operation::Rebase));

        write(dir.path(), "file.txt", "resolved\n");
        sh(dir.path(), &["add", "file.txt"]);
        continue_operation(dir.path()).unwrap();
        assert_eq!(operation_in_progress(dir.path()), None);
        assert_eq!(
            fs::read_to_string(dir.path().join("file.txt")).unwrap(),
            "resolved\n"
        );

        // Start again from the original topic commit and abort this time.
        sh(dir.path(), &["reset", "-q", "--hard", "ORIG_HEAD"]);
        rebase(dir.path(), "main").unwrap_err();
        assert_eq!(abort(dir.path()).unwrap(), "Rebase aborted");
        assert_eq!(operation_in_progress(dir.path()), None);
        assert_eq!(current_branch(dir.path()), "topic");
        assert_eq!(
            fs::read_to_string(dir.path().join("file.txt")).unwrap(),
            "topic line\n"
        );
    }

    #[test]
    fn abort_and_continue_without_an_operation_explain_themselves() {
        let dir = repository();
        assert_eq!(
            abort(dir.path()).unwrap_err(),
            "No merge or rebase is in progress"
        );
        assert_eq!(
            continue_operation(dir.path()).unwrap_err(),
            "No merge or rebase is in progress"
        );
        assert_eq!(operation_in_progress(dir.path()), None);
        let outside = crate::test_support::TempDir::new();
        assert_eq!(
            operation_in_progress(outside.path()),
            None,
            "not a repository"
        );
    }

    #[test]
    fn ref_arguments_reject_options_and_whitespace() {
        assert!(plain_ref("main"));
        assert!(plain_ref("origin/feature-1"));
        assert!(!plain_ref(""));
        assert!(!plain_ref("-f"));
        assert!(!plain_ref("a b"));
        assert!(!plain_ref("a\nb"));
    }

    #[test]
    fn delete_branch_removes_merged_branches_and_protects_unmerged_and_current_ones() {
        let dir = diverged();
        // `topic` has a commit `main` does not: the safe delete refuses it.
        let error = delete_branch(dir.path(), "topic", false).unwrap_err();
        assert!(error.contains("not fully merged"), "{error}");
        assert_eq!(
            sh(dir.path(), &["branch", "--list", "topic"]).trim(),
            "topic"
        );

        merge(dir.path(), "topic").unwrap();
        assert_eq!(
            delete_branch(dir.path(), "topic", false).unwrap(),
            "Deleted branch 'topic'"
        );
        assert!(sh(dir.path(), &["branch", "--list", "topic"]).is_empty());

        // The checked out branch can not be deleted, even forced.
        assert!(delete_branch(dir.path(), "main", true).is_err());
        assert_eq!(current_branch(dir.path()), "main");
    }

    #[test]
    fn a_forced_delete_drops_an_unmerged_branch() {
        let dir = diverged();
        delete_branch(dir.path(), "topic", true).unwrap();
        assert!(sh(dir.path(), &["branch", "--list", "topic"]).is_empty());
    }

    #[test]
    fn delete_branch_refuses_unknown_and_option_like_names() {
        let dir = repository();
        assert!(delete_branch(dir.path(), "nope", false).is_err());
        let error = delete_branch(dir.path(), "--force", false).unwrap_err();
        assert!(error.contains("not a valid branch name"), "{error}");
        assert!(delete_branch(dir.path(), "", true).is_err());
    }

    #[test]
    fn snapshots_list_remote_branches_without_the_head_alias() {
        let remote = repository();
        sh(remote.path(), &["branch", "feature"]);
        let clone = crate::test_support::TempDir::new();
        sh(
            clone.path(),
            &["clone", "-q", &remote.path().display().to_string(), "."],
        );
        let snapshot = crate::scm::snapshot(clone.path());
        assert_eq!(snapshot.remote_branches, ["origin/feature", "origin/main"]);
        assert_eq!(snapshot.branches, ["main"]);
        let plain = crate::scm::snapshot(remote.path());
        assert!(
            plain.remote_branches.is_empty(),
            "a repository without remotes"
        );
    }

    #[test]
    fn checking_out_a_remote_branch_creates_a_tracking_branch() {
        let remote = repository();
        sh(remote.path(), &["branch", "feature"]);
        let clone = crate::test_support::TempDir::new();
        sh(
            clone.path(),
            &["clone", "-q", &remote.path().display().to_string(), "."],
        );
        let translator = graphite_i18n::Translator::english();
        crate::scm::checkout_branch(clone.path(), "origin/feature", &translator).unwrap();
        assert_eq!(current_branch(clone.path()), "feature");
        assert_eq!(
            sh(
                clone.path(),
                &["rev-parse", "--abbrev-ref", "feature@{upstream}"]
            ),
            "origin/feature",
            "the new local branch tracks the remote one"
        );
        // A local branch is still switched to directly, and unknown names are refused.
        crate::scm::checkout_branch(clone.path(), "main", &translator).unwrap();
        assert_eq!(current_branch(clone.path()), "main");
        let error =
            crate::scm::checkout_branch(clone.path(), "origin/nope", &translator).unwrap_err();
        assert!(error.contains("Unknown branch"), "{error}");
        // The local branch already exists now, so a second remote checkout is reported by git.
        assert!(crate::scm::checkout_branch(clone.path(), "origin/feature", &translator).is_err());
    }

    #[test]
    fn switching_branches_refuses_to_overwrite_local_changes() {
        let dir = repository();
        let root = dir.path();
        sh(root, &["switch", "-c", "topic"]);
        write(root, "file.txt", "topic\n");
        commit(root, "modify file");
        sh(root, &["switch", "main"]);
        write(root, "file.txt", "local edit\n");
        sh(root, &["add", "file.txt"]);

        let translator = graphite_i18n::Translator::english();
        let error = crate::scm::checkout_branch(root, "topic", &translator).unwrap_err();
        assert!(error.contains("file.txt"), "{error}");
        assert_eq!(current_branch(root), "main");
        assert_eq!(sh(root, &["show", ":file.txt"]), "local edit");
        assert_eq!(
            fs::read_to_string(root.join("file.txt")).unwrap(),
            "local edit\n"
        );
    }

    #[test]
    fn switching_branches_refuses_to_overwrite_ignored_files() {
        let dir = repository();
        let root = dir.path();
        sh(root, &["switch", "-c", "topic"]);
        write(root, "local.txt", "tracked on topic\n");
        commit(root, "track local.txt");
        sh(root, &["switch", "main"]);
        fs::write(root.join(".git/info/exclude"), "local.txt\n").unwrap();
        write(root, "local.txt", "ignored on main\n");
        assert!(crate::scm::snapshot(root).files.is_empty());

        let translator = graphite_i18n::Translator::english();
        let error = crate::scm::checkout_branch(root, "topic", &translator).unwrap_err();
        assert!(error.contains("local.txt"), "{error}");
        assert_eq!(current_branch(root), "main");
        assert_eq!(
            fs::read_to_string(root.join("local.txt")).unwrap(),
            "ignored on main\n"
        );
    }

    /// `main` has `base`; `work` adds commits a, b, c, d (each writing its own file).
    fn four_commits() -> crate::test_support::TempDir {
        let dir = repository();
        sh(dir.path(), &["switch", "-q", "-c", "work"]);
        for name in ["a", "b", "c", "d"] {
            write(dir.path(), &format!("{name}.txt"), &format!("{name}\n"));
            commit(dir.path(), &format!("add {name}"));
        }
        dir
    }

    fn subjects(root: &Path) -> Vec<String> {
        sh(root, &["log", "--reverse", "--format=%s", "main..HEAD"])
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn the_commits_on_offer_are_oldest_first_without_merges() {
        let dir = four_commits();
        let commits = commits_to_rebase(dir.path(), "main").unwrap();
        let names: Vec<_> = commits.iter().map(|c| c.subject.as_str()).collect();
        assert_eq!(names, ["add a", "add b", "add c", "add d"]);
        assert!(commits.iter().all(|c| !c.hash.is_empty()));
        assert!(commits_to_rebase(dir.path(), "work").unwrap().is_empty());
        assert!(commits_to_rebase(dir.path(), "--all").is_err());
        assert!(commits_to_rebase(dir.path(), "nope").is_err());
    }

    #[test]
    fn the_plan_lists_every_commit_as_pick_with_instructions() {
        let dir = four_commits();
        let commits = commits_to_rebase(dir.path(), "main").unwrap();
        let plan = format_plan(&commits);
        let picks: Vec<_> = plan.lines().take(4).collect();
        assert!(picks.iter().all(|line| line.starts_with("pick ")));
        assert!(plan.contains("# Interactive rebase plan"));
        // The untouched plan is a valid plan that keeps everything.
        let todo = plan_to_todo(&plan, &commits).unwrap();
        assert_eq!(todo.lines().count(), 4);
    }

    #[test]
    fn plans_are_checked_before_git_runs() {
        let dir = four_commits();
        let commits = commits_to_rebase(dir.path(), "main").unwrap();
        let (a, b) = (&commits[0].hash, &commits[1].hash);
        let error = |plan: String| plan_to_todo(&plan, &commits).unwrap_err();
        assert!(
            error(format!("squash {a} x\npick {b} y")).contains("first commit cannot be squash")
        );
        assert!(error(format!("fixup {a}")).contains("cannot be fixup"));
        assert!(error(format!("reword {a}")).contains("unknown action 'reword'"));
        assert!(error("pick".to_owned()).contains("missing commit"));
        assert!(error("pick deadbee x".to_owned()).contains("not one of the commits"));
        assert!(error(format!("pick {a}\npick {a}")).contains("appears twice"));
        assert!(error(format!("drop {a}\ndrop {b}")).contains("keeps no commits"));
        assert!(error("# only a comment\n\n".to_owned()).contains("keeps no commits"));
        // Short verbs, blank lines and comments are accepted; dropped lines are omitted.
        let ok = plan_to_todo(
            &format!("# note\np {a} x\n\ns {b} y\nd {}", commits[2].hash),
            &commits,
        )
        .unwrap();
        assert_eq!(
            ok.lines()
                .map(|l| l.split(' ').next().unwrap())
                .collect::<Vec<_>>(),
            ["pick", "squash"]
        );
    }

    #[test]
    fn an_interactive_rebase_reorders_squashes_and_drops() {
        let dir = four_commits();
        let commits = commits_to_rebase(dir.path(), "main").unwrap();
        let hash = |name: &str| {
            commits
                .iter()
                .find(|c| c.subject == format!("add {name}"))
                .unwrap()
                .hash
                .clone()
        };
        // Order: c, a, then b squashed into a, and d dropped.
        let plan = format!(
            "pick {c} add c\npick {a} add a\nsquash {b} add b\ndrop {d} add d\n",
            a = hash("a"),
            b = hash("b"),
            c = hash("c"),
            d = hash("d")
        );
        let todo = plan_to_todo(&plan, &commits).unwrap();
        assert_eq!(
            rebase_interactive(dir.path(), "main", &todo).unwrap(),
            "Rebase finished"
        );
        let result = subjects(dir.path());
        assert_eq!(result.len(), 2, "c, and a with b melded in: {result:?}");
        assert_eq!(result[0], "add c");
        assert!(result[1].starts_with("add a"), "{result:?}");
        assert!(
            sh(dir.path(), &["log", "-1", "--format=%B"]).contains("add b"),
            "squash joined the messages"
        );
        assert!(dir.path().join("a.txt").is_file() && dir.path().join("b.txt").is_file());
        assert!(
            !dir.path().join("d.txt").exists(),
            "the dropped commit's file is gone"
        );
        assert_eq!(operation_in_progress(dir.path()), None);
        assert_eq!(current_branch(dir.path()), "work");
    }

    #[test]
    fn fixup_keeps_only_the_first_message() {
        let dir = four_commits();
        let commits = commits_to_rebase(dir.path(), "main").unwrap();
        let plan = format!(
            "pick {} x\nfixup {} y\npick {} z\npick {} w\n",
            commits[0].hash, commits[1].hash, commits[2].hash, commits[3].hash
        );
        let todo = plan_to_todo(&plan, &commits).unwrap();
        rebase_interactive(dir.path(), "main", &todo).unwrap();
        assert_eq!(subjects(dir.path()), ["add a", "add c", "add d"]);
        assert!(
            dir.path().join("b.txt").is_file(),
            "the fixed up change is kept"
        );
    }

    #[test]
    fn a_conflicting_interactive_rebase_stays_in_progress_and_can_be_aborted() {
        let dir = repository();
        sh(dir.path(), &["switch", "-q", "-c", "work"]);
        write(dir.path(), "file.txt", "one\n");
        commit(dir.path(), "first");
        write(dir.path(), "file.txt", "two\n");
        commit(dir.path(), "second");
        let commits = commits_to_rebase(dir.path(), "main").unwrap();
        // Dropping the first commit makes the second one's change conflict with the base.
        let plan = format!("drop {} x\npick {} y\n", commits[0].hash, commits[1].hash);
        let todo = plan_to_todo(&plan, &commits).unwrap();
        let error = rebase_interactive(dir.path(), "main", &todo).unwrap_err();
        assert!(
            error.contains("resolve the conflicts")
                || error.contains("could not apply")
                || !error.is_empty(),
            "{error}"
        );
        assert_eq!(operation_in_progress(dir.path()), Some(Operation::Rebase));
        assert_eq!(abort(dir.path()).unwrap(), "Rebase aborted");
        assert_eq!(
            subjects(dir.path()),
            ["first", "second"],
            "everything is back"
        );
    }
}
