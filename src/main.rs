mod config;
mod git;
mod graph;
mod prompt;
mod workflow;

use anyhow::Result;
use config::{build_commit_schedule, load_daily_config_from_env};
use git::{
    commit_workflow_file, create_scheduled_commits, ensure_git_repository, push_commits_to_remote,
};
use graph::render_graph;
use prompt::{collect_interactive_config, print_step_header, prompt_yes_no};
use std::env;
use workflow::write_daily_workflow_file;

fn main() -> Result<()> {
    let cli_subcommand = env::args().nth(1);
    if cli_subcommand.as_deref() == Some("daily") {
        return run_daily_mode();
    }
    run_interactive_mode()
}

fn run_interactive_mode() -> Result<()> {
    let run_config = collect_interactive_config()?;
    let mut random_generator = rand::thread_rng();

    print_step_header(
        "Step 6: Generating Commits",
        "Creating backdated commits according to your schedule.",
    );
    let commit_schedule = build_commit_schedule(&run_config, &mut random_generator);
    let created_commit_count =
        create_scheduled_commits(&run_config, &commit_schedule, &mut random_generator)?;
    println!("Created {} commits.", created_commit_count);

    let mut workflow_commit_created = false;
    if run_config.enable_daily_workflow {
        let workflow_file_path = write_daily_workflow_file(&run_config)?;
        workflow_commit_created =
            commit_workflow_file(&run_config.repository_directory, &workflow_file_path)?;
        println!("Workflow saved at {:?}.", workflow_file_path);
    }

    render_graph(&commit_schedule);

    if created_commit_count > 0 || workflow_commit_created {
        print_step_header(
            "Step 7: Remote Push",
            "Push all generated commits and workflow updates to your remote repository.",
        );
        if prompt_yes_no("Push changes to remote? (y/n): ")? {
            push_commits_to_remote(&run_config.repository_directory)?;
            println!("Pushed to remote.");
        }
    }

    Ok(())
}

fn run_daily_mode() -> Result<()> {
    let run_config = load_daily_config_from_env()?;
    ensure_git_repository(&run_config.repository_directory)?;

    let mut random_generator = rand::thread_rng();
    let commit_schedule = build_commit_schedule(&run_config, &mut random_generator);
    let created_commit_count =
        create_scheduled_commits(&run_config, &commit_schedule, &mut random_generator)?;
    println!("Daily run created {} commits.", created_commit_count);

    if created_commit_count > 0 {
        push_commits_to_remote(&run_config.repository_directory)?;
        println!("Pushed daily commits to remote.");
    }

    Ok(())
}