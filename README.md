# activity-graph-breaker

A Rust CLI tool that generates backdated Git commits across a specified date range, previews the resulting contribution graph in the terminal, and optionally creates a GitHub Actions workflow for automated daily commits.

## Requirements

- Rust toolchain (Edition 2021) and `cargo`
- `git` installed and available in `PATH`
- An initialized Git repository with a configured `user.name` and `user.email`
- A configured remote and working authentication (SSH key or credential helper) if pushing
- Optional: A terminal supporting 24-bit ANSI TrueColor (`COLORTERM=truecolor` or `24bit`) for the colored contribution graph preview; incompatible terminals automatically fall back to ASCII

## Build and Run

Build the release binary:

```bash
cargo build --release
```

Run interactively:

```bash
./target/release/activity-graph-breaker
```

Run in non-interactive daily mode (used by GitHub Actions):

```bash
cargo run --release -- daily
```

## Interactive Workflow

Every interactive prompt is protected by a validation loop and has no default option. Empty input is rejected until a valid value is entered.

1. **Target Repository**: Choose whether to specify a custom repository path (`y`) or use the current directory (`n`). The selected path must contain a `.git` directory.
2. **Date Range**: Enter inclusive start and end dates in `YYYY-MM-DD` format. `start` must not be after `end`.
3. **Commit Volume and Overtime Days**:
   - If overtime days are disabled: enter minimum and maximum daily commits.
   - If overtime days are enabled: enter normal day min/max commits, overtime probability (`0` to `100`), and overtime day min/max commits.
4. **Off Days**: Optionally enable commitless days by entering an off-day probability (`0` to `100`).
5. **GitHub Workflows**: Optionally generate `.github/workflows/daily-activity.yml` in the target repository using the exact rules entered in previous steps.
6. **Commit Generation**: For each scheduled commit, `activity.txt` is overwritten with a timestamp and a random `u64` nonce, staged with `git add`, and committed with `GIT_AUTHOR_DATE` and `GIT_COMMITTER_DATE` set to a random time between `09:00:00` and `22:59:59` (local timezone offset).
7. **Graph Preview and Push**: Displays a contribution graph scaled to the maximum daily commit count in the generated schedule (24-bit ANSI color when supported, or plain ASCII `. : + * #` with a compatibility notice otherwise), along with total commits, active days, and off days. Prompts whether to run `git push`.

## Daily Probability Precedence

Both backdated schedule generation and GitHub Actions daily runs evaluate each day in the following order:

1. **Off-day check (`off_day_pct`)**: If enabled and triggered, the day gets `0` commits.
2. **Overtime check (`overtime.chance`)**: If enabled and triggered, a random count is chosen from `[overtime.min, overtime.max]`.
3. **Normal fallback**: Otherwise, a random count is chosen from `[normal.min, normal.max]`.

A probability of `0` never triggers; `100` always triggers. Setting `off_day_pct` to `100` results in `0` commits for every day regardless of overtime or normal ranges.

## GitHub Actions Setup

When enabled in Step 5, the tool writes and commits `.github/workflows/daily-activity.yml` scheduled for `12:00 UTC` daily (`cron: "0 12 * * *"`) with manual trigger support (`workflow_dispatch`).

### Required Repository Variables

Configure these in **Settings -> Secrets and variables -> Actions -> Variables**:

- `COMMIT_EMAIL` (required): Must match a verified email address on your GitHub account (or your GitHub `noreply` email).
- `COMMIT_NAME` (optional): Commit author name. Falls back to `github.actor` if unset.

### Daily Mode Environment Variables

The `daily` subcommand reads configuration from the following environment variables (populated automatically in the generated YAML):

| Variable | Required | Description |
| --- | --- | --- |
| `NORMAL_MIN` | Yes | Minimum commits on a normal day (`u32`) |
| `NORMAL_MAX` | Yes | Maximum commits on a normal day (`u32`) |
| `OVERTIME_CHANCE` | No | Overtime probability `0`–`100` (empty disables overtime) |
| `OVERTIME_MIN` | Conditional | Required if `OVERTIME_CHANCE` is non-empty (`u32`) |
| `OVERTIME_MAX` | Conditional | Required if `OVERTIME_CHANCE` is non-empty (`u32`) |
| `OFF_DAY_PCT` | No | Off-day probability `0`–`100` (empty disables off days) |
| `TARGET_FILE` | No | File modified per commit (defaults to `activity.txt`) |

## Warnings and Edge Cases

- **Separate Target Repository with GitHub Actions**: The generated workflow executes `cargo run --release -- daily` inside the repository. If you target a separate repository that does not contain this Rust project (`Cargo.toml` and `src/`), the GitHub Actions job will fail unless the Rust project is present in that repository or the workflow is modified to fetch a prebuilt binary.
- **Local History Is Modified Before Push Confirmation**: Commits and the optional workflow commit are created locally in Step 6 before the Step 7 push prompt. Answering `n` to push does not undo local commits. To discard unpushed commits, reset to your remote branch (for example, `git reset --hard origin/main`).
- **Running Inside the Source Repository**: Choosing `n` at Step 1 targets the current directory (`.`). Running `cargo run` from inside the `activity-graph-breaker` repository will write `activity.txt` and backdated commits into the tool's own Git history.
- **Dirty Working Tree**: If the target repository already has staged changes, the first generated `git commit` will include them. Run the tool only on a clean working tree.
- **Missing Upstream Branch or Detached HEAD**: `git push` requires an upstream tracking branch to be set (for example, via an initial `git push -u origin main`). Pushing from a detached HEAD or a branch without an upstream will fail.
- **GitHub Contribution Graph Indexing**:
  - Commits appear on your profile only if the commit email matches a verified email on your GitHub account.
  - Commits must be on the repository's default branch (`main` or `master`).
  - For private repositories, **Private contributions** must be enabled in your GitHub profile settings.
  - Future-dated commits are not displayed in the past-year graph.
  - Large pushes may take several minutes for GitHub to index.
- **GitHub Actions Permissions**: Repository workflow permissions must allow write access (`contents: write`), and scheduled cron workflows in GitHub Actions may be delayed during peak load or automatically disabled after 60 days of repository inactivity.
- **Timezone Offset**: Backdated timestamps use the system's current UTC offset (`Local::now().offset()`) for all dates in the range without historical DST adjustments. On GitHub Actions runners (`ubuntu-latest`), the timezone is UTC (`+00:00`).
- **Target File Overwrite**: Every commit overwrites `activity.txt` in the target repository. Do not store unrelated data in a file with that name.
- **Performance on Large Ranges**: Each commit invokes `git add` and `git commit` as external processes. Generating thousands of commits over multi-year ranges will take significant execution time and may trigger GitHub push size or rate limits.
- **Terminal Rendering and ASCII Fallback**: Ranges exceeding 53 weeks are split into 53-week blocks to avoid line wrapping. TrueColor support is detected via the `COLORTERM` environment variable (`truecolor` or `24bit`) and disabled if `NO_COLOR` is set. When TrueColor is unavailable, the tool prints a terminal incompatibility notice and renders the graph using plain ASCII symbols (`.`, `:`, `+`, `*`, `#`) without ANSI escape codes. Some TrueColor-capable environments (such as certain `tmux` or SSH sessions) do not export `COLORTERM` by default and will trigger the ASCII fallback unless `COLORTERM=truecolor` is set.
- **EOF on Standard Input**: Closing stdin or piping incomplete input terminates interactive mode with an error.

## Project Structure

- `src/main.rs`: Entry point, mode routing (`interactive` vs `daily`), and execution flow.
- `src/config.rs`: Domain types (`CommitRange`, `OvertimeRule`, `DateSpan`, `RunConfig`, `DayPlan`), schedule builder, and environment variable parser.
- `src/prompt.rs`: Loop-protected interactive CLI prompts and step descriptions.
- `src/git.rs`: Git repository validation, backdated commit execution, workflow committing, and remote pushing.
- `src/workflow.rs`: GitHub Actions YAML generation.
- `src/graph.rs`: Terminal contribution graph renderer, intensity scaling, and TrueColor/ASCII fallback detection.