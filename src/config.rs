use anyhow::{bail, Context, Result};
use chrono::{Duration, Local, NaiveDate};
use rand::Rng;
use std::env;
use std::path::PathBuf;

const DEFAULT_TARGET_FILE_PATH: &str = "activity.txt";

pub struct CommitRange {
    pub min: u32,
    pub max: u32,
}

impl CommitRange {
    pub fn new(min: u32, max: u32) -> Result<Self> {
        if min > max {
            bail!("Min commits cannot exceed max commits");
        }
        Ok(Self { min, max })
    }

    pub fn pick_random_count(&self, random_generator: &mut impl Rng) -> u32 {
        random_generator.gen_range(self.min..=self.max)
    }
}

pub struct OvertimeRule {
    pub probability_percent: u8,
    pub commit_range: CommitRange,
}

impl OvertimeRule {
    pub fn new(probability_percent: u8, commit_range: CommitRange) -> Result<Self> {
        if probability_percent > 100 {
            bail!("Probability must be between 0 and 100");
        }
        Ok(Self {
            probability_percent,
            commit_range,
        })
    }
}

pub struct DateSpan {
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
}

impl DateSpan {
    pub fn new(start_date: NaiveDate, end_date: NaiveDate) -> Result<Self> {
        if start_date > end_date {
            bail!("Start date cannot be after end date");
        }
        Ok(Self {
            start_date,
            end_date,
        })
    }
}

pub struct RunConfig {
    pub date_span: DateSpan,
    pub normal_day_range: CommitRange,
    pub overtime_rule: Option<OvertimeRule>,
    pub off_day_probability_percent: Option<u8>,
    pub enable_daily_workflow: bool,
    pub repository_directory: PathBuf,
    pub target_file_path: String,
}

pub struct DayPlan {
    pub date: NaiveDate,
    pub commits: u32,
}

pub fn build_commit_schedule(
    run_config: &RunConfig,
    random_generator: &mut impl Rng,
) -> Vec<DayPlan> {
    let mut commit_schedule = Vec::new();
    let mut current_date = run_config.date_span.start_date;

    while current_date <= run_config.date_span.end_date {
        let daily_commit_count = select_commit_count_for_day(run_config, random_generator);
        commit_schedule.push(DayPlan {
            date: current_date,
            commits: daily_commit_count,
        });
        current_date += Duration::days(1);
    }

    commit_schedule
}

pub fn load_daily_config_from_env() -> Result<RunConfig> {
    let today_date = Local::now().date_naive();
    let date_span = DateSpan::new(today_date, today_date)?;
    let normal_min_commits = read_required_env_u32("NORMAL_MIN")?;
    let normal_max_commits = read_required_env_u32("NORMAL_MAX")?;
    let normal_day_range = CommitRange::new(normal_min_commits, normal_max_commits)?;

    let overtime_rule = match read_optional_env_percentage("OVERTIME_CHANCE")? {
        Some(probability_percent) => {
            let overtime_min_commits = read_required_env_u32("OVERTIME_MIN")?;
            let overtime_max_commits = read_required_env_u32("OVERTIME_MAX")?;
            let overtime_range = CommitRange::new(overtime_min_commits, overtime_max_commits)?;
            Some(OvertimeRule::new(probability_percent, overtime_range)?)
        }
        None => None,
    };

    let off_day_probability_percent = read_optional_env_percentage("OFF_DAY_PCT")?;
    let target_file_path = env::var("TARGET_FILE")
        .ok()
        .map(|raw_value| raw_value.trim().to_string())
        .filter(|trimmed_value| !trimmed_value.is_empty())
        .unwrap_or_else(|| String::from(DEFAULT_TARGET_FILE_PATH));

    Ok(RunConfig {
        date_span,
        normal_day_range,
        overtime_rule,
        off_day_probability_percent,
        enable_daily_workflow: false,
        repository_directory: PathBuf::from("."),
        target_file_path,
    })
}

fn select_commit_count_for_day(run_config: &RunConfig, random_generator: &mut impl Rng) -> u32 {
    if let Some(off_day_probability) = run_config.off_day_probability_percent {
        if trigger_probability_check(off_day_probability, random_generator) {
            return 0;
        }
    }

    if let Some(overtime_rule) = &run_config.overtime_rule {
        if trigger_probability_check(overtime_rule.probability_percent, random_generator) {
            return overtime_rule
                .commit_range
                .pick_random_count(random_generator);
        }
    }

    run_config
        .normal_day_range
        .pick_random_count(random_generator)
}

fn trigger_probability_check(probability_percent: u8, random_generator: &mut impl Rng) -> bool {
    if probability_percent == 0 {
        return false;
    }
    if probability_percent >= 100 {
        return true;
    }
    random_generator.gen_range(0..100) < probability_percent
}

fn read_required_env_u32(variable_name: &str) -> Result<u32> {
    let raw_value =
        env::var(variable_name).with_context(|| format!("Missing env var: {}", variable_name))?;
    raw_value
        .trim()
        .parse::<u32>()
        .with_context(|| format!("Invalid u32 in env var: {}", variable_name))
}

fn read_optional_env_percentage(variable_name: &str) -> Result<Option<u8>> {
    match env::var(variable_name) {
        Ok(raw_value) => {
            let trimmed_value = raw_value.trim();
            if trimmed_value.is_empty() {
                return Ok(None);
            }
            let parsed_percentage = trimmed_value
                .parse::<u8>()
                .with_context(|| format!("Invalid u8 in env var: {}", variable_name))?;
            if parsed_percentage > 100 {
                bail!("Env var {} must be between 0 and 100", variable_name);
            }
            Ok(Some(parsed_percentage))
        }
        Err(_) => Ok(None),
    }
}