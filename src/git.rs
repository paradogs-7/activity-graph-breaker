use crate::config::{DayPlan, RunConfig};
use anyhow::{bail, Context, Result};
use chrono::{Local, NaiveDate};
use rand::Rng;
use std::fs;
use std::path::Path;
use std::process::Command;

const MAX_COMMITS_PER_PUSH_BATCH: usize = 500;

pub fn ensure_git_repository(repository_directory: &Path) -> Result<()> {
    if !repository_directory.join(".git").exists() {
        bail!(
            "Directory is not a git repository: {:?}",
            repository_directory
        );
    }
    Ok(())
}

pub fn create_scheduled_commits(
    run_config: &RunConfig,
    commit_schedule: &[DayPlan],
    random_generator: &mut impl Rng,
) -> Result<u32> {
    let local_utc_offset = Local::now().offset().to_string();
    let mut created_commit_count = 0u32;

    for day_plan in commit_schedule {
        for commit_index in 1..=day_plan.commits {
            let iso_timestamp =
                generate_random_iso_timestamp(day_plan.date, &local_utc_offset, random_generator);
            let commit_message = format!("chore: update {} #{}", day_plan.date, commit_index);
            write_and_commit_activity_file(
                &run_config.repository_directory,
                &run_config.target_file_path,
                &iso_timestamp,
                &commit_message,
                random_generator,
            )?;
            created_commit_count += 1;
        }
    }

    Ok(created_commit_count)
}

pub fn commit_workflow_file(
    repository_directory: &Path,
    workflow_file_path: &Path,
) -> Result<bool> {
    let workflow_path_str = workflow_file_path.to_str().context("Invalid workflow path")?;
    execute_git_command(repository_directory, &["add", workflow_path_str], &[])?;
    if !has_staged_changes(repository_directory)? {
        return Ok(false);
    }
    execute_git_command(
        repository_directory,
        &[
            "commit",
            "-m",
            "ci: configure daily activity workflow",
            "--quiet",
        ],
        &[],
    )?;
    Ok(true)
}

pub fn push_commits_to_remote(repository_directory: &Path) -> Result<()> {
    let (remote_name, branch_name) = match resolve_upstream_remote_and_branch(repository_directory)
    {
        Ok(upstream_target) => upstream_target,
        Err(_) => return execute_git_command(repository_directory, &["push"], &[]),
    };

    let unpushed_commit_shas = list_unpushed_commit_shas(repository_directory)?;
    if unpushed_commit_shas.is_empty() {
        return Ok(());
    }

    if unpushed_commit_shas.len() <= MAX_COMMITS_PER_PUSH_BATCH {
        return execute_git_command(repository_directory, &["push"], &[]);
    }

    push_commit_shas_in_batches(
        repository_directory,
        &remote_name,
        &branch_name,
        &unpushed_commit_shas,
    )
}

fn push_commit_shas_in_batches(
    repository_directory: &Path,
    remote_name: &str,
    branch_name: &str,
    unpushed_commit_shas: &[String],
) -> Result<()> {
    let total_commit_count = unpushed_commit_shas.len();
    let total_batch_count =
        (total_commit_count + MAX_COMMITS_PER_PUSH_BATCH - 1) / MAX_COMMITS_PER_PUSH_BATCH;

    for (batch_index, commit_batch) in unpushed_commit_shas
        .chunks(MAX_COMMITS_PER_PUSH_BATCH)
        .enumerate()
    {
        let batch_tip_sha = &commit_batch[commit_batch.len() - 1];
        let push_refspec = format!("{}:refs/heads/{}", batch_tip_sha, branch_name);
        execute_git_command(
            repository_directory,
            &["push", remote_name, &push_refspec],
            &[],
        )?;
        let pushed_commit_count =
            ((batch_index + 1) * MAX_COMMITS_PER_PUSH_BATCH).min(total_commit_count);
        println!(
            "Pushed batch {}/{} ({}/{} commits).",
            batch_index + 1,
            total_batch_count,
            pushed_commit_count,
            total_commit_count
        );
    }

    Ok(())
}

fn resolve_upstream_remote_and_branch(repository_directory: &Path) -> Result<(String, String)> {
    let raw_upstream = execute_git_command_stdout(
        repository_directory,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{u}",
        ],
    )?;
    let (remote_name, branch_name) = raw_upstream
        .trim()
        .split_once('/')
        .context("Invalid upstream format")?;
    Ok((remote_name.to_string(), branch_name.to_string()))
}

fn list_unpushed_commit_shas(repository_directory: &Path) -> Result<Vec<String>> {
    let raw_sha_lines =
        execute_git_command_stdout(repository_directory, &["rev-list", "--reverse", "@{u}..HEAD"])?;
    let unpushed_shas = raw_sha_lines
        .lines()
        .map(str::trim)
        .filter(|sha_line| !sha_line.is_empty())
        .map(String::from)
        .collect();
    Ok(unpushed_shas)
}

fn write_and_commit_activity_file(
    repository_directory: &Path,
    target_file_path: &str,
    iso_timestamp: &str,
    commit_message: &str,
    random_generator: &mut impl Rng,
) -> Result<()> {
    let full_target_file_path = repository_directory.join(target_file_path);
    let activity_file_content = format!(
        "timestamp: {}\nnonce: {}\n",
        iso_timestamp,
        random_generator.gen::<u64>()
    );
    fs::write(&full_target_file_path, activity_file_content)
        .context("Failed to write target file")?;

    execute_git_command(repository_directory, &["add", target_file_path], &[])?;

    let commit_date_env_vars = [
        ("GIT_AUTHOR_DATE", iso_timestamp),
        ("GIT_COMMITTER_DATE", iso_timestamp),
    ];
    execute_git_command(
        repository_directory,
        &["commit", "-m", commit_message, "--quiet"],
        &commit_date_env_vars,
    )
}

fn has_staged_changes(repository_directory: &Path) -> Result<bool> {
    let diff_exit_status = Command::new("git")
        .current_dir(repository_directory)
        .args(["diff", "--cached", "--quiet"])
        .status()
        .context("Failed to check staged diff")?;
    Ok(!diff_exit_status.success())
}

fn execute_git_command(
    repository_directory: &Path,
    git_args: &[&str],
    env_overrides: &[(&str, &str)],
) -> Result<()> {
    let mut git_command = Command::new("git");
    git_command.current_dir(repository_directory).args(git_args);
    for (env_key, env_value) in env_overrides {
        git_command.env(env_key, env_value);
    }

    let command_output = git_command.output().context("Failed to execute git")?;
    if !command_output.status.success() {
        let stderr_message = String::from_utf8_lossy(&command_output.stderr);
        bail!("git {:?} failed: {}", git_args, stderr_message.trim());
    }

    Ok(())
}

fn execute_git_command_stdout(repository_directory: &Path, git_args: &[&str]) -> Result<String> {
    let command_output = Command::new("git")
        .current_dir(repository_directory)
        .args(git_args)
        .output()
        .context("Failed to execute git")?;

    if !command_output.status.success() {
        let stderr_message = String::from_utf8_lossy(&command_output.stderr);
        bail!("git {:?} failed: {}", git_args, stderr_message.trim());
    }

    Ok(String::from_utf8_lossy(&command_output.stdout).to_string())
}

fn generate_random_iso_timestamp(
    calendar_date: NaiveDate,
    utc_offset: &str,
    random_generator: &mut impl Rng,
) -> String {
    let random_hour = random_generator.gen_range(9..=22);
    let random_minute = random_generator.gen_range(0..=59);
    let random_second = random_generator.gen_range(0..=59);
    let naive_datetime = calendar_date
        .and_hms_opt(random_hour, random_minute, random_second)
        .expect("valid time");
    format!(
        "{}{}",
        naive_datetime.format("%Y-%m-%dT%H:%M:%S"),
        utc_offset
    )
}