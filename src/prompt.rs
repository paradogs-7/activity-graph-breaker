use crate::config::{CommitRange, DateSpan, OvertimeRule, RunConfig};
use crate::git::ensure_git_repo;
use anyhow::{bail, Result};
use chrono::NaiveDate;
use std::io::{self, Write};
use std::path::PathBuf;

pub fn collect_config() -> Result<RunConfig> {
    print_step(
        "Step 1: Target Repository",
        "Choose whether to target a custom repository path or use the current directory.",
    );
    let repo_dir = ask_repo_dir()?;

    print_step(
        "Step 2: Date Range",
        "Set the start and end dates for generating backdated commits.",
    );
    let span = ask_date_span()?;

    print_step(
        "Step 3: Commit Volume and Overtime Days",
        "Define daily commit limits and optionally enable high-activity overtime days.",
    );
    let use_overtime = ask_bool("Enable overtime days? (y/n): ")?;

    let (normal, overtime) = if use_overtime {
        let normal = ask_commit_range("Normal day")?;
        let chance = ask_percent("Overtime day probability (0-100): ")?;
        let ot_range = ask_commit_range("Overtime day")?;
        let rule = OvertimeRule::new(chance, ot_range)?;
        (normal, Some(rule))
    } else {
        let normal = ask_commit_range("Daily")?;
        (normal, None)
    };

    print_step(
        "Step 4: Off Days",
        "Optionally leave random days with zero commits for a natural activity pattern.",
    );
    let off_day_pct = ask_off_day_pct()?;

    print_step(
        "Step 5: GitHub Workflows",
        "Optionally create a daily GitHub Actions workflow that applies these same rules.",
    );
    let use_workflow = ask_bool("Enable daily GitHub Workflow? (y/n): ")?;

    Ok(RunConfig {
        span,
        normal,
        overtime,
        off_day_pct,
        use_workflow,
        repo_dir,
        target_file: String::from("activity.txt"),
    })
}

pub fn print_step(title: &str, desc: &str) {
    println!("\n=== {} ===", title);
    println!("{}", desc);
}

pub fn ask_bool(msg: &str) -> Result<bool> {
    loop {
        let raw = ask_line(msg)?.to_lowercase();
        match raw.as_str() {
            "y" | "yes" => return Ok(true),
            "n" | "no" => return Ok(false),
            _ => println!("Please enter y or n."),
        }
    }
}

fn ask_repo_dir() -> Result<PathBuf> {
    let use_custom = ask_bool("Select a custom target repository? (y/n): ")?;
    if !use_custom {
        let path = PathBuf::from(".");
        ensure_git_repo(&path)?;
        return Ok(path);
    }

    loop {
        let raw = ask_line("Target repository path: ")?;
        if raw.is_empty() {
            println!("Path cannot be empty.");
            continue;
        }
        let path = PathBuf::from(raw);
        if ensure_git_repo(&path).is_ok() {
            return Ok(path);
        }
        println!("Not a valid git repository. Try again.");
    }
}

fn ask_line(msg: &str) -> Result<String> {
    print!("{}", msg);
    io::stdout().flush()?;

    let mut buf = String::new();
    let bytes = io::stdin().read_line(&mut buf)?;
    if bytes == 0 {
        bail!("Unexpected end of input");
    }

    Ok(buf.trim().to_string())
}

fn ask_date(msg: &str) -> Result<NaiveDate> {
    loop {
        let raw = ask_line(msg)?;
        match NaiveDate::parse_from_str(&raw, "%Y-%m-%d") {
            Ok(date) => return Ok(date),
            Err(_) => println!("Invalid format. Use YYYY-MM-DD."),
        }
    }
}

fn ask_date_span() -> Result<DateSpan> {
    loop {
        let start = ask_date("Start date (YYYY-MM-DD): ")?;
        let end = ask_date("End date (YYYY-MM-DD): ")?;
        match DateSpan::new(start, end) {
            Ok(span) => return Ok(span),
            Err(err) => println!("{}.", err),
        }
    }
}

fn ask_u32(msg: &str) -> Result<u32> {
    loop {
        let raw = ask_line(msg)?;
        match raw.parse::<u32>() {
            Ok(val) => return Ok(val),
            Err(_) => println!("Please enter a valid non-negative integer."),
        }
    }
}

fn ask_percent(msg: &str) -> Result<u8> {
    loop {
        let raw = ask_line(msg)?;
        match raw.parse::<u8>() {
            Ok(val) if val <= 100 => return Ok(val),
            _ => println!("Please enter an integer between 0 and 100."),
        }
    }
}

fn ask_commit_range(label: &str) -> Result<CommitRange> {
    loop {
        let min_msg = format!("{} min commits: ", label);
        let max_msg = format!("{} max commits: ", label);
        let min = ask_u32(&min_msg)?;
        let max = ask_u32(&max_msg)?;
        match CommitRange::new(min, max) {
            Ok(range) => return Ok(range),
            Err(err) => println!("{}.", err),
        }
    }
}

fn ask_off_day_pct() -> Result<Option<u8>> {
    let use_off_days = ask_bool("Leave random days without commits for naturalness? (y/n): ")?;
    if !use_off_days {
        return Ok(None);
    }
    let pct = ask_percent("Off-day probability (0-100): ")?;
    Ok(Some(pct))
}