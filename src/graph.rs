use crate::config::DayPlan;
use chrono::{Datelike, Duration, NaiveDate};
use std::collections::HashMap;
use std::env;

const MAX_WEEKS: usize = 53;

pub fn render_graph(schedule: &[DayPlan]) {
    if schedule.is_empty() {
        return;
    }

    let use_color = has_truecolor();
    let map = build_map(schedule);
    let max_val = schedule.iter().map(|p| p.commits).max().unwrap_or(0);
    let first = schedule[0].date;
    let last = schedule[schedule.len() - 1].date;

    let start_pad = first.weekday().num_days_from_sunday() as i64;
    let end_pad = (6 - last.weekday().num_days_from_sunday()) as i64;
    let grid_start = first - Duration::days(start_pad);
    let grid_end = last + Duration::days(end_pad);
    let total_days = (grid_end - grid_start).num_days() + 1;
    let weeks = (total_days / 7) as usize;

    println!();
    if !use_color {
        println!(
            "Notice: High-quality graph preview is unavailable due to terminal incompatibility. Using ASCII fallback."
        );
        println!();
    }

    let mut offset_w = 0;
    while offset_w < weeks {
        let chunk_w = (weeks - offset_w).min(MAX_WEEKS);
        let chunk_start = grid_start + Duration::days((offset_w * 7) as i64);
        render_chunk(chunk_start, chunk_w, &map, max_val, use_color);
        offset_w += chunk_w;
        if offset_w < weeks {
            println!();
        }
    }

    let total: u32 = schedule.iter().map(|p| p.commits).sum();
    let active = schedule.iter().filter(|p| p.commits > 0).count();
    let off = schedule.len() - active;
    let disp_w = weeks.min(MAX_WEEKS);
    render_legend(total, active, off, disp_w, use_color);
    println!();
}

fn has_truecolor() -> bool {
    if env::var_os("NO_COLOR").is_some() {
        return false;
    }
    match env::var("COLORTERM") {
        Ok(val) => {
            let lower = val.to_lowercase();
            lower.contains("truecolor") || lower.contains("24bit")
        }
        Err(_) => false,
    }
}

fn build_map(schedule: &[DayPlan]) -> HashMap<NaiveDate, u32> {
    let mut map = HashMap::with_capacity(schedule.len());
    for plan in schedule {
        map.insert(plan.date, plan.commits);
    }
    map
}

fn render_chunk(
    chunk_start: NaiveDate,
    chunk_w: usize,
    map: &HashMap<NaiveDate, u32>,
    max_val: u32,
    use_color: bool,
) {
    render_months(chunk_start, chunk_w, map);

    for row in 0..7 {
        print!("{}", day_label(row));
        for col in 0..chunk_w {
            let day = chunk_start + Duration::days((col * 7 + row) as i64);
            match map.get(&day) {
                Some(&count) => {
                    let lvl = commit_level(count, max_val);
                    print!("{}", cell_symbol(lvl, use_color));
                }
                None => print!("  "),
            }
        }
        println!();
    }
}

fn render_months(chunk_start: NaiveDate, chunk_w: usize, map: &HashMap<NaiveDate, u32>) {
    let mut chars = vec![' '; chunk_w * 2 + 2];
    let mut prev_month = None;
    let mut last_end = 0usize;

    for col in 0..chunk_w {
        let mut col_day = chunk_start + Duration::days((col * 7) as i64);
        for d in 0..7 {
            let cand = col_day + Duration::days(d);
            if map.contains_key(&cand) {
                col_day = cand;
                break;
            }
        }

        let month = col_day.month();
        if prev_month != Some(month) {
            let pos = col * 2;
            let abbr = month_abbr(month);
            if pos >= last_end && pos + 3 <= chars.len() {
                for (idx, ch) in abbr.chars().enumerate() {
                    chars[pos + idx] = ch;
                }
                last_end = pos + 4;
            }
            prev_month = Some(month);
        }
    }

    let line: String = chars.into_iter().collect();
    println!("    {}", line.trim_end());
}

fn render_legend(total: u32, active: usize, off: usize, disp_w: usize, use_color: bool) {
    let left = format!("Total: {} commits | Active: {}d | Off: {}d", total, active, off);
    let grid_w = disp_w * 2 + 4;
    let pad = grid_w.saturating_sub(left.len() + 19).max(2);
    print!(
        "{}{}Less {}{}{}{}{}More\n",
        left,
        " ".repeat(pad),
        cell_symbol(0, use_color),
        cell_symbol(1, use_color),
        cell_symbol(2, use_color),
        cell_symbol(3, use_color),
        cell_symbol(4, use_color),
    );
}

fn day_label(row: usize) -> &'static str {
    match row {
        1 => "Mon ",
        3 => "Wed ",
        5 => "Fri ",
        _ => "    ",
    }
}

fn month_abbr(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        _ => "Dec",
    }
}

fn commit_level(count: u32, max_val: u32) -> u8 {
    if count == 0 {
        return 0;
    }
    if max_val <= 1 {
        return 4;
    }
    let ratio = count as f64 / max_val as f64;
    if ratio <= 0.25 {
        1
    } else if ratio <= 0.50 {
        2
    } else if ratio <= 0.75 {
        3
    } else {
        4
    }
}

fn cell_symbol(lvl: u8, use_color: bool) -> &'static str {
    if use_color {
        color_cell(lvl)
    } else {
        ascii_cell(lvl)
    }
}

fn color_cell(lvl: u8) -> &'static str {
    match lvl {
        0 => "\x1b[38;2;48;54;61m■\x1b[0m ",
        1 => "\x1b[38;2;14;68;41m■\x1b[0m ",
        2 => "\x1b[38;2;0;109;50m■\x1b[0m ",
        3 => "\x1b[38;2;38;166;65m■\x1b[0m ",
        _ => "\x1b[38;2;57;211;83m■\x1b[0m ",
    }
}

fn ascii_cell(lvl: u8) -> &'static str {
    match lvl {
        0 => ". ",
        1 => ": ",
        2 => "+ ",
        3 => "* ",
        _ => "# ",
    }
}