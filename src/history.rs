// history.rs
//
// Session history (FR-16). (Person A, §11.7)
//   lpm record ... > run.csv   takes a sample every interval and prints one
//                              CSV row per matching process
//   lpm history run.csv        shows min / average / max CPU % and memory
//                              for each process in the recording
//
// Each sample is flushed as soon as it is written, so stopping with Ctrl-C
// loses nothing and no signal handler is needed.

use std::collections::HashMap;
use std::io::{Write, stdout};
use std::thread::sleep;
use std::time::Duration;

use crate::export::csv_escape_field;
use crate::model::{Filter, ProcessInfo};
use crate::process_view::apply_filter;
use crate::sampler::{current_time_ms, new_sampler, take_snapshot};
use crate::users::UserTable;

// One row read back from a recording.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryRow {
    pub time_ms: u64,
    pub pid: i32,
    pub start_time_ticks: u64,
    pub name: String,
    // None when the sample had no CPU reading (empty field).
    pub cpu_percent: Option<f64>,
    pub rss_kib: u64,
}

// The min / average / max of one process over a recording.
#[derive(Clone, Debug)]
pub struct HistorySummary {
    pub pid: i32,
    pub start_time_ticks: u64,
    pub name: String,
    pub sample_count: u32,
    // None when no sample of this process had a CPU reading.
    pub cpu_min: Option<f64>,
    pub cpu_average: Option<f64>,
    pub cpu_max: Option<f64>,
    pub rss_min_kib: u64,
    pub rss_average_kib: u64,
    pub rss_max_kib: u64,
}

// Records samples to standard output until `count` samples are done, or
// forever if count is None (like top -b -n). The first snapshot only
// primes the CPU counters, because CPU % needs two readings.
// Stops quietly when the output is closed (for example `| head`).
pub fn record_samples(
    user_table: &UserTable,
    filter: &Filter,
    interval_ms: u64,
    count: Option<u64>,
) -> Result<(), String> {
    let mut sampler = new_sampler();
    take_snapshot(&mut sampler, user_table)?;

    let mut output = stdout();
    if writeln!(output, "{}", history_header()).is_err() {
        return Ok(());
    }

    let mut samples_done: u64 = 0;
    loop {
        if let Some(limit) = count {
            if samples_done >= limit {
                return Ok(());
            }
        }
        sleep(Duration::from_millis(interval_ms));

        let snapshot = take_snapshot(&mut sampler, user_table)?;
        let time_ms = current_time_ms();
        for process in apply_filter(&snapshot.processes, filter) {
            if writeln!(output, "{}", history_row(time_ms, &process)).is_err() {
                return Ok(());
            }
        }
        if output.flush().is_err() {
            return Ok(());
        }
        samples_done += 1;
    }
}

// The first line of a recording.
pub fn history_header() -> String {
    String::from("time_ms,pid,start_time,name,cpu_percent,rss_kib")
}

// One process at one moment as a CSV line. CPU % is per core (K-013),
// and empty when there is no reading.
pub fn history_row(time_ms: u64, process: &ProcessInfo) -> String {
    let cpu_text = match process.cpu_percent_per_core {
        Some(percent) => format!("{:.1}", percent),
        None => String::new(),
    };
    format!(
        "{},{},{},{},{},{}",
        time_ms,
        process.pid,
        process.start_time_ticks,
        csv_escape_field(process.name.clone()),
        cpu_text,
        process.rss_kib
    )
}

// Reads a recording back. The header and lines that can't be read are
// skipped; the second value returned is how many lines were bad, so the
// CLI can say so instead of hiding it.
pub fn parse_history_text(text: String) -> (Vec<HistoryRow>, u32) {
    let mut rows = Vec::new();
    let mut bad_lines = 0;
    for line in text.lines() {
        if line.is_empty() || line == history_header() {
            continue;
        }
        match parse_history_line(line.to_string()) {
            Some(row) => rows.push(row),
            None => bad_lines += 1,
        }
    }
    (rows, bad_lines)
}

// Reads one CSV line of a recording; None if it doesn't have the six
// expected fields or a number is wrong.
fn parse_history_line(line: String) -> Option<HistoryRow> {
    let fields = split_csv_line(line);
    if fields.len() != 6 {
        return None;
    }
    let cpu_percent = if fields[4].is_empty() {
        None
    } else {
        Some(fields[4].parse::<f64>().ok()?)
    };
    Some(HistoryRow {
        time_ms: fields[0].parse::<u64>().ok()?,
        pid: fields[1].parse::<i32>().ok()?,
        start_time_ticks: fields[2].parse::<u64>().ok()?,
        name: fields[3].clone(),
        cpu_percent,
        rss_kib: fields[5].parse::<u64>().ok()?,
    })
}

// Splits one CSV line into fields, undoing the quoting of
// csv_escape_field: inside quotes a comma is part of the field and ""
// means one quote character.
fn split_csv_line(line: String) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut inside_quotes = false;
    let characters: Vec<char> = line.chars().collect();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if inside_quotes {
            if character == '"' {
                let next_is_quote = index + 1 < characters.len() && characters[index + 1] == '"';
                if next_is_quote {
                    current.push('"');
                    index += 1;
                } else {
                    inside_quotes = false;
                }
            } else {
                current.push(character);
            }
        } else if character == '"' {
            inside_quotes = true;
        } else if character == ',' {
            fields.push(current.clone());
            current = String::new();
        } else {
            current.push(character);
        }
        index += 1;
    }
    fields.push(current);
    fields
}

// Groups the rows by process (pid + start time, so a reused PID counts as
// a different process) and works out min / average / max. Sorted by PID.
pub fn summarize_history(rows: &Vec<HistoryRow>) -> Vec<HistorySummary> {
    let mut rows_by_process: HashMap<(i32, u64), Vec<HistoryRow>> = HashMap::new();
    for row in rows {
        let key = (row.pid, row.start_time_ticks);
        rows_by_process.entry(key).or_default().push(row.clone());
    }

    let mut summaries = Vec::new();
    for (_key, process_rows) in rows_by_process {
        summaries.push(summarize_one_process(&process_rows));
    }
    summaries.sort_by(|a, b| {
        a.pid
            .cmp(&b.pid)
            .then(a.start_time_ticks.cmp(&b.start_time_ticks))
    });
    summaries
}

// The min / average / max for the rows of one process (never empty).
fn summarize_one_process(rows: &Vec<HistoryRow>) -> HistorySummary {
    let first = &rows[0];

    let mut cpu_values: Vec<f64> = Vec::new();
    let mut rss_min = u64::MAX;
    let mut rss_max = 0;
    let mut rss_sum: u64 = 0;
    for row in rows {
        if let Some(percent) = row.cpu_percent {
            cpu_values.push(percent);
        }
        rss_min = rss_min.min(row.rss_kib);
        rss_max = rss_max.max(row.rss_kib);
        rss_sum += row.rss_kib;
    }

    let mut cpu_min = None;
    let mut cpu_max = None;
    let mut cpu_average = None;
    if !cpu_values.is_empty() {
        let mut lowest = cpu_values[0];
        let mut highest = cpu_values[0];
        let mut sum = 0.0;
        for value in &cpu_values {
            lowest = lowest.min(*value);
            highest = highest.max(*value);
            sum += value;
        }
        cpu_min = Some(lowest);
        cpu_max = Some(highest);
        cpu_average = Some(sum / cpu_values.len() as f64);
    }

    HistorySummary {
        pid: first.pid,
        start_time_ticks: first.start_time_ticks,
        name: first.name.clone(),
        sample_count: rows.len() as u32,
        cpu_min,
        cpu_average,
        cpu_max,
        rss_min_kib: rss_min,
        rss_average_kib: rss_sum / rows.len() as u64,
        rss_max_kib: rss_max,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_round_trip_through_csv() {
        let text = "time_ms,pid,start_time,name,cpu_percent,rss_kib\n\
                    1000,42,7,\"a,b \"\"c\"\"\",12.5,100\n\
                    2000,42,7,\"a,b \"\"c\"\"\",,300\n\
                    this is not a row\n";
        let (rows, bad_lines) = parse_history_text(text.to_string());
        assert_eq!(bad_lines, 1);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "a,b \"c\"");
        assert_eq!(rows[0].cpu_percent, Some(12.5));
        assert_eq!(rows[1].cpu_percent, None);
    }

    #[test]
    fn summary_min_average_max() {
        let text = "1000,42,7,app,10.0,100\n\
                    2000,42,7,app,30.0,300\n\
                    3000,42,9,app,,50\n";
        let (rows, _) = parse_history_text(text.to_string());
        let summaries = summarize_history(&rows);
        // Same PID, different start time: two processes.
        assert_eq!(summaries.len(), 2);
        let first = &summaries[0];
        assert_eq!(first.sample_count, 2);
        assert_eq!(first.cpu_min, Some(10.0));
        assert_eq!(first.cpu_average, Some(20.0));
        assert_eq!(first.cpu_max, Some(30.0));
        assert_eq!(first.rss_average_kib, 200);
        assert_eq!(summaries[1].cpu_average, None);
    }
}
