use crate::config::RunConfig;
use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

pub fn write_workflow(cfg: &RunConfig) -> Result<PathBuf> {
    let wf_dir = cfg.repo_dir.join(".github").join("workflows");
    fs::create_dir_all(&wf_dir).context("Failed to create workflows directory")?;

    let wf_file = wf_dir.join("daily-activity.yml");
    let yaml = render_yaml(cfg);
    fs::write(&wf_file, yaml).context("Failed to write workflow file")?;

    Ok(PathBuf::from(".github/workflows/daily-activity.yml"))
}

fn render_yaml(cfg: &RunConfig) -> String {
    let (ot_chance, ot_min, ot_max) = match &cfg.overtime {
        Some(rule) => (
            rule.chance.to_string(),
            rule.range.min.to_string(),
            rule.range.max.to_string(),
        ),
        None => (String::new(), String::new(), String::new()),
    };

    let off_pct = match cfg.off_day_pct {
        Some(pct) => pct.to_string(),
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
        cfg.normal.min,
        cfg.normal.max,
        ot_chance,
        ot_min,
        ot_max,
        off_pct,
        cfg.target_file
    )
}