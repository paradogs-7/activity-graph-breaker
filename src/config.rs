use anyhow::{bail, Context, Result};
use chrono::{Duration, Local, NaiveDate};
use rand::Rng;
use std::env;
use std::path::PathBuf;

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

    pub fn pick(&self, rng: &mut impl Rng) -> u32 {
        rng.gen_range(self.min..=self.max)
    }
}

pub struct OvertimeRule {
    pub chance: u8,
    pub range: CommitRange,
}

impl OvertimeRule {
    pub fn new(chance: u8, range: CommitRange) -> Result<Self> {
        if chance > 100 {
            bail!("Probability must be between 0 and 100");
        }
        Ok(Self { chance, range })
    }
}

pub struct DateSpan {
    pub start: NaiveDate,
    pub end: NaiveDate,
}

impl DateSpan {
    pub fn new(start: NaiveDate, end: NaiveDate) -> Result<Self> {
        if start > end {
            bail!("Start date cannot be after end date");
        }
        Ok(Self { start, end })
    }
}

pub struct RunConfig {
    pub span: DateSpan,
    pub normal: CommitRange,
    pub overtime: Option<OvertimeRule>,
    pub off_day_pct: Option<u8>,
    pub use_workflow: bool,
    pub repo_dir: PathBuf,
    pub target_file: String,
}

pub struct DayPlan {
    pub date: NaiveDate,
    pub commits: u32,
}

pub fn build_schedule(cfg: &RunConfig, rng: &mut impl Rng) -> Vec<DayPlan> {
    let mut schedule = Vec::new();
    let mut day = cfg.span.start;

    while day <= cfg.span.end {
        let commits = pick_day_commits(cfg, rng);
        schedule.push(DayPlan { date: day, commits });
        day += Duration::days(1);
    }

    schedule
}

pub fn config_from_env() -> Result<RunConfig> {
    let today = Local::now().date_naive();
    let span = DateSpan::new(today, today)?;
    let norm_min = read_env_u32("NORMAL_MIN")?;
    let norm_max = read_env_u32("NORMAL_MAX")?;
    let normal = CommitRange::new(norm_min, norm_max)?;

    let overtime = match read_env_opt_u8("OVERTIME_CHANCE")? {
        Some(chance) => {
            let ot_min = read_env_u32("OVERTIME_MIN")?;
            let ot_max = read_env_u32("OVERTIME_MAX")?;
            let ot_range = CommitRange::new(ot_min, ot_max)?;
            Some(OvertimeRule::new(chance, ot_range)?)
        }
        None => None,
    };

    let off_day_pct = read_env_opt_u8("OFF_DAY_PCT")?;
    let target_file = env::var("TARGET_FILE").unwrap_or_else(|_| String::from("activity.txt"));

    Ok(RunConfig {
        span,
        normal,
        overtime,
        off_day_pct,
        use_workflow: false,
        repo_dir: PathBuf::from("."),
        target_file,
    })
}

fn pick_day_commits(cfg: &RunConfig, rng: &mut impl Rng) -> u32 {
    if let Some(pct) = cfg.off_day_pct {
        if roll_percent(pct, rng) {
            return 0;
        }
    }

    if let Some(rule) = &cfg.overtime {
        if roll_percent(rule.chance, rng) {
            return rule.range.pick(rng);
        }
    }

    cfg.normal.pick(rng)
}

fn roll_percent(pct: u8, rng: &mut impl Rng) -> bool {
    if pct == 0 {
        return false;
    }
    if pct >= 100 {
        return true;
    }
    rng.gen_range(0..100) < pct
}

fn read_env_u32(key: &str) -> Result<u32> {
    let raw = env::var(key).with_context(|| format!("Missing env var: {}", key))?;
    raw.trim()
        .parse::<u32>()
        .with_context(|| format!("Invalid u32 in env var: {}", key))
}

fn read_env_opt_u8(key: &str) -> Result<Option<u8>> {
    match env::var(key) {
        Ok(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            let val = trimmed
                .parse::<u8>()
                .with_context(|| format!("Invalid u8 in env var: {}", key))?;
            if val > 100 {
                bail!("Env var {} must be between 0 and 100", key);
            }
            Ok(Some(val))
        }
        Err(_) => Ok(None),
    }
}