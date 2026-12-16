mod config;
mod git;
mod graph;
mod prompt;
mod workflow;

use anyhow::Result;
use config::{build_schedule, config_from_env};
use git::{apply_schedule, commit_workflow, ensure_git_repo, push_remote};
use graph::render_graph;
use prompt::{ask_bool, collect_config, print_step};
use std::env;
use workflow::write_workflow;

fn main() -> Result<()> {
    let mode = env::args().nth(1);
    if mode.as_deref() == Some("daily") {
        return run_daily_mode();
    }
    run_interactive()
}

fn run_interactive() -> Result<()> {
    let cfg = collect_config()?;
    let mut rng = rand::thread_rng();

    print_step(
        "Step 6: Generating Commits",
        "Creating backdated commits according to your schedule.",
    );
    let schedule = build_schedule(&cfg, &mut rng);
    let total = apply_schedule(&cfg, &schedule, &mut rng)?;
    println!("Created {} commits.", total);

    let mut has_wf_commit = false;
    if cfg.use_workflow {
        let wf_path = write_workflow(&cfg)?;
        has_wf_commit = commit_workflow(&cfg.repo_dir, &wf_path)?;
        println!("Workflow saved at {:?}.", wf_path);
    }

    render_graph(&schedule);

    if total > 0 || has_wf_commit {
        print_step(
            "Step 7: Remote Push",
            "Push all generated commits and workflow updates to your remote repository.",
        );
        if ask_bool("Push changes to remote? (y/n): ")? {
            push_remote(&cfg.repo_dir)?;
            println!("Pushed to remote.");
        }
    }

    Ok(())
}

fn run_daily_mode() -> Result<()> {
    let cfg = config_from_env()?;
    ensure_git_repo(&cfg.repo_dir)?;

    let mut rng = rand::thread_rng();
    let schedule = build_schedule(&cfg, &mut rng);
    let total = apply_schedule(&cfg, &schedule, &mut rng)?;
    println!("Daily run created {} commits.", total);

    if total > 0 {
        push_remote(&cfg.repo_dir)?;
        println!("Pushed daily commits to remote.");
    }

    Ok(())
}