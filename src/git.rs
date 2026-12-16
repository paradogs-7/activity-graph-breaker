use crate::config::{DayPlan, RunConfig};
use anyhow::{bail, Context, Result};
use chrono::{Local, NaiveDate};
use rand::Rng;
use std::fs;
use std::path::Path;
use std::process::Command;

const PUSH_BATCH: usize = 500;

pub fn ensure_git_repo(repo_dir: &Path) -> Result<()> {
    if !repo_dir.join(".git").exists() {
        bail!("Directory is not a git repository: {:?}", repo_dir);
    }
    Ok(())
}

pub fn apply_schedule(cfg: &RunConfig, schedule: &[DayPlan], rng: &mut impl Rng) -> Result<u32> {
    let offset = Local::now().offset().to_string();
    let mut total = 0u32;

    for plan in schedule {
        for idx in 1..=plan.commits {
            let iso_time = random_iso_time(plan.date, &offset, rng);
            let msg = format!("chore: update {} #{}", plan.date, idx);
            commit_for_day(&cfg.repo_dir, &cfg.target_file, &iso_time, &msg, rng)?;
            total += 1;
        }
    }

    Ok(total)
}

pub fn commit_workflow(repo_dir: &Path, wf_path: &Path) -> Result<bool> {
    let wf_str = wf_path.to_str().context("Invalid workflow path")?;
    run_git(repo_dir, &["add", wf_str], &[])?;
    if !has_staged_diff(repo_dir)? {
        return Ok(false);
    }
    run_git(
        repo_dir,
        &["commit", "-m", "ci: configure daily activity workflow", "--quiet"],
        &[],
    )?;
    Ok(true)
}

pub fn push_remote(repo_dir: &Path) -> Result<()> {
    let target = match upstream_target(repo_dir) {
        Ok(val) => val,
        Err(_) => return run_git(repo_dir, &["push"], &[]),
    };

    let shas = unpushed_shas(repo_dir)?;
    if shas.is_empty() {
        return Ok(());
    }

    if shas.len() <= PUSH_BATCH {
        return run_git(repo_dir, &["push"], &[]);
    }

    push_in_batches(repo_dir, &target.0, &target.1, &shas)
}

fn push_in_batches(repo_dir: &Path, remote: &str, branch: &str, shas: &[String]) -> Result<()> {
    let total = shas.len();
    let batches = (total + PUSH_BATCH - 1) / PUSH_BATCH;

    for (idx, chunk) in shas.chunks(PUSH_BATCH).enumerate() {
        let sha = &chunk[chunk.len() - 1];
        let refspec = format!("{}:refs/heads/{}", sha, branch);
        run_git(repo_dir, &["push", remote, &refspec], &[])?;
        let done = ((idx + 1) * PUSH_BATCH).min(total);
        println!("Pushed batch {}/{} ({}/{} commits).", idx + 1, batches, done, total);
    }

    Ok(())
}

fn upstream_target(repo_dir: &Path) -> Result<(String, String)> {
    let raw = run_git_stdout(
        repo_dir,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    )?;
    let (remote, branch) = raw
        .trim()
        .split_once('/')
        .context("Invalid upstream format")?;
    Ok((remote.to_string(), branch.to_string()))
}

fn unpushed_shas(repo_dir: &Path) -> Result<Vec<String>> {
    let raw = run_git_stdout(repo_dir, &["rev-list", "--reverse", "@{u}..HEAD"])?;
    let shas = raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect();
    Ok(shas)
}

fn commit_for_day(
    repo_dir: &Path,
    target_file: &str,
    iso_time: &str,
    msg: &str,
    rng: &mut impl Rng,
) -> Result<()> {
    let file_path = repo_dir.join(target_file);
    let body = format!("timestamp: {}\nnonce: {}\n", iso_time, rng.gen::<u64>());
    fs::write(&file_path, body).context("Failed to write target file")?;

    run_git(repo_dir, &["add", target_file], &[])?;

    let envs = [
        ("GIT_AUTHOR_DATE", iso_time),
        ("GIT_COMMITTER_DATE", iso_time),
    ];
    run_git(repo_dir, &["commit", "-m", msg, "--quiet"], &envs)
}

fn has_staged_diff(repo_dir: &Path) -> Result<bool> {
    let status = Command::new("git")
        .current_dir(repo_dir)
        .args(["diff", "--cached", "--quiet"])
        .status()
        .context("Failed to check staged diff")?;
    Ok(!status.success())
}

fn run_git(repo_dir: &Path, args: &[&str], envs: &[(&str, &str)]) -> Result<()> {
    let mut cmd = Command::new("git");
    cmd.current_dir(repo_dir).args(args);
    for (key, val) in envs {
        cmd.env(key, val);
    }

    let out = cmd.output().context("Failed to execute git")?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("git {:?} failed: {}", args, err.trim());
    }

    Ok(())
}

fn run_git_stdout(repo_dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .current_dir(repo_dir)
        .args(args)
        .output()
        .context("Failed to execute git")?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("git {:?} failed: {}", args, err.trim());
    }

    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn random_iso_time(date: NaiveDate, offset: &str, rng: &mut impl Rng) -> String {
    let hour = rng.gen_range(9..=22);
    let min = rng.gen_range(0..=59);
    let sec = rng.gen_range(0..=59);
    let dt = date.and_hms_opt(hour, min, sec).expect("valid time");
    format!("{}{}", dt.format("%Y-%m-%dT%H:%M:%S"), offset)
}