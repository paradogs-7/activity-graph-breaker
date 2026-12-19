use crate::config::{CommitRange, DateSpan, OvertimeRule, RunConfig};
use crate::git::ensure_git_repository;
use anyhow::{bail, Result};
use chrono::NaiveDate;
use std::io::{self, Write};
use std::path::PathBuf;

const DEFAULT_ACTIVITY_FILE_NAME: &str = "activity.txt";

pub fn collect_interactive_config() -> Result<RunConfig> {
    print_step_header(
        "Step 1: Target Repository",
        "Choose whether to apply commits to the current repository or another local git repository.",
    );
    let repository_directory = prompt_target_repository_directory()?;

    print_step_header(
        "Step 2: Date Range",
        "Set the start and end dates for generating backdated commits.",
    );
    let date_span = prompt_date_span()?;

    print_step_header(
        "Step 3: Commit Volume and Overtime Days",
        "Define daily commit limits and optionally enable high-activity overtime days.",
    );
    let enable_overtime_days = prompt_yes_no("Enable overtime days? (y/n): ")?;

    let (normal_day_range, overtime_rule) = if enable_overtime_days {
        let overtime_probability = prompt_percentage("Overtime day probability (0-100): ")?;
        let normal_range = prompt_commit_range("Normal day")?;
        let overtime_range = prompt_commit_range("Overtime day")?;
        let rule = OvertimeRule::new(overtime_probability, overtime_range)?;
        (normal_range, Some(rule))
    } else {
        let daily_range = prompt_commit_range("Daily")?;
        (daily_range, None)
    };

    print_step_header(
        "Step 4: Off Days",
        "Optionally leave random days with zero commits for a natural activity pattern.",
    );
    let off_day_probability_percent = prompt_off_day_probability()?;

    print_step_header(
        "Step 5: GitHub Workflows",
        "Optionally create a daily GitHub Actions workflow that applies these same rules.",
    );
    let enable_daily_workflow = prompt_yes_no("Enable daily GitHub Workflow? (y/n): ")?;

    Ok(RunConfig {
        date_span,
        normal_day_range,
        overtime_rule,
        off_day_probability_percent,
        enable_daily_workflow,
        repository_directory,
        target_file_path: String::from(DEFAULT_ACTIVITY_FILE_NAME),
    })
}

pub fn print_step_header(step_title: &str, step_description: &str) {
    println!("\n=== {} ===", step_title);
    println!("{}", step_description);
}

pub fn prompt_yes_no(prompt_message: &str) -> Result<bool> {
    loop {
        let normalized_answer = read_trimmed_input_line(prompt_message)?.to_lowercase();
        match normalized_answer.as_str() {
            "y" | "yes" => return Ok(true),
            "n" | "no" => return Ok(false),
            _ => println!("Please enter y or n."),
        }
    }
}

fn prompt_target_repository_directory() -> Result<PathBuf> {
    loop {
        let use_other_repository =
            prompt_yes_no("Apply commits to another local git repository? (y/n): ")?;
        if !use_other_repository {
            let current_directory = PathBuf::from(".");
            if ensure_git_repository(&current_directory).is_ok() {
                return Ok(current_directory);
            }
            println!(
                "Current directory is not a git repository. Please select another local repository."
            );
            continue;
        }

        return prompt_existing_repository_path();
    }
}

fn prompt_existing_repository_path() -> Result<PathBuf> {
    loop {
        let raw_directory_input = read_trimmed_input_line("Target repository directory path: ")?;
        if raw_directory_input.is_empty() {
            println!("Directory path cannot be empty.");
            continue;
        }
        let candidate_repository_path = PathBuf::from(raw_directory_input);
        if ensure_git_repository(&candidate_repository_path).is_ok() {
            return Ok(candidate_repository_path);
        }
        println!("Not a valid git repository. Try again.");
    }
}

fn read_trimmed_input_line(prompt_message: &str) -> Result<String> {
    print!("{}", prompt_message);
    io::stdout().flush()?;

    let mut input_buffer = String::new();
    let bytes_read = io::stdin().read_line(&mut input_buffer)?;
    if bytes_read == 0 {
        bail!("Unexpected end of input");
    }

    Ok(input_buffer.trim().to_string())
}

fn prompt_calendar_date(prompt_message: &str) -> Result<NaiveDate> {
    loop {
        let raw_date_input = read_trimmed_input_line(prompt_message)?;
        match NaiveDate::parse_from_str(&raw_date_input, "%Y-%m-%d") {
            Ok(parsed_date) => return Ok(parsed_date),
            Err(_) => println!("Invalid format. Use YYYY-MM-DD."),
        }
    }
}

fn prompt_date_span() -> Result<DateSpan> {
    loop {
        let start_date = prompt_calendar_date("Start date (YYYY-MM-DD): ")?;
        let end_date = prompt_calendar_date("End date (YYYY-MM-DD): ")?;
        match DateSpan::new(start_date, end_date) {
            Ok(date_span) => return Ok(date_span),
            Err(validation_error) => println!("{}.", validation_error),
        }
    }
}

fn prompt_non_negative_integer(prompt_message: &str) -> Result<u32> {
    loop {
        let raw_number_input = read_trimmed_input_line(prompt_message)?;
        match raw_number_input.parse::<u32>() {
            Ok(parsed_value) => return Ok(parsed_value),
            Err(_) => println!("Please enter a valid non-negative integer."),
        }
    }
}

fn prompt_percentage(prompt_message: &str) -> Result<u8> {
    loop {
        let raw_percentage_input = read_trimmed_input_line(prompt_message)?;
        match raw_percentage_input.parse::<u8>() {
            Ok(parsed_percentage) if parsed_percentage <= 100 => return Ok(parsed_percentage),
            _ => println!("Please enter an integer between 0 and 100."),
        }
    }
}

fn prompt_commit_range(day_category_label: &str) -> Result<CommitRange> {
    loop {
        let min_prompt = format!("{} min commits: ", day_category_label);
        let max_prompt = format!("{} max commits: ", day_category_label);
        let min_commits = prompt_non_negative_integer(&min_prompt)?;
        let max_commits = prompt_non_negative_integer(&max_prompt)?;
        match CommitRange::new(min_commits, max_commits) {
            Ok(commit_range) => return Ok(commit_range),
            Err(validation_error) => println!("{}.", validation_error),
        }
    }
}

fn prompt_off_day_probability() -> Result<Option<u8>> {
    let enable_off_days =
        prompt_yes_no("Leave random days without commits for naturalness? (y/n): ")?;
    if !enable_off_days {
        return Ok(None);
    }
    let probability_percent = prompt_percentage("Off-day probability (0-100): ")?;
    Ok(Some(probability_percent))
}