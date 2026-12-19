use crate::config::RunConfig;
use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

const WORKFLOW_RELATIVE_FILE_PATH: &str = ".github/workflows/daily-activity.yml";

pub fn write_daily_workflow_file(run_config: &RunConfig) -> Result<PathBuf> {
    let workflow_directory = run_config
        .repository_directory
        .join(".github")
        .join("workflows");
    fs::create_dir_all(&workflow_directory).context("Failed to create workflows directory")?;

    let workflow_file_path = workflow_directory.join("daily-activity.yml");
    let workflow_yaml_content = render_daily_workflow_yaml(run_config);
    fs::write(&workflow_file_path, workflow_yaml_content)
        .context("Failed to write workflow file")?;

    Ok(PathBuf::from(WORKFLOW_RELATIVE_FILE_PATH))
}

fn render_daily_workflow_yaml(run_config: &RunConfig) -> String {
    let (overtime_chance_str, overtime_min_str, overtime_max_str) = match &run_config.overtime_rule
    {
        Some(overtime_rule) => (
            overtime_rule.probability_percent.to_string(),
            overtime_rule.commit_range.min.to_string(),
            overtime_rule.commit_range.max.to_string(),
        ),
        None => (String::new(), String::new(), String::new()),
    };

    let off_day_percent_str = match run_config.off_day_probability_percent {
        Some(probability_percent) => probability_percent.to_string(),
        None => String::new(),
    };

    format!(
        "name: Daily Activity\n\
\n\
on:\n\
  schedule:\n\
    - cron: \"0 12 * * *\"\n\
  workflow_dispatch:\n\
\n\
permissions:\n\
  contents: write\n\
\n\
jobs:\n\
  daily-commit:\n\
    runs-on: ubuntu-latest\n\
    steps:\n\
      - uses: actions/checkout@v4\n\
      - uses: dtolnay/rust-toolchain@stable\n\
      - name: Configure git identity\n\
        run: |\n\
          git config user.name \"${{{{ vars.COMMIT_NAME || github.actor }}}}\"\n\
          git config user.email \"${{{{ vars.COMMIT_EMAIL }}}}\"\n\
      - name: Run daily activity\n\
        env:\n\
          NORMAL_MIN: \"{}\"\n\
          NORMAL_MAX: \"{}\"\n\
          OVERTIME_CHANCE: \"{}\"\n\
          OVERTIME_MIN: \"{}\"\n\
          OVERTIME_MAX: \"{}\"\n\
          OFF_DAY_PCT: \"{}\"\n\
          TARGET_FILE: \"{}\"\n\
        run: cargo run --release -- daily\n",
        run_config.normal_day_range.min,
        run_config.normal_day_range.max,
        overtime_chance_str,
        overtime_min_str,
        overtime_max_str,
        off_day_percent_str,
        run_config.target_file_path
    )
}