// export.rs
//
// Turns the process list into CSV or JSON (FR-19). (Person A, §11.6)
// The text is printed to standard output and the user redirects it to a
// file, like ps and util-linux --json (K-043):
//     lpm export --csv > processes.csv
//
// CSV is written by hand (RFC 4180), JSON through serde_json (K-026).
// Fields that start with "=", "+", "-" or "@" are NOT changed, like ps and
// glances; a spreadsheet may treat them as formulas (K-039).

use crate::model::{CpuMode, ProcessInfo};
use crate::sampler::convert_to_whole_machine;

// Quotes one CSV field when it has to be (RFC 4180): if it contains a
// comma, a double quote, CR or LF, wrap it in quotes and double every
// quote inside. Test U-09.
pub fn csv_escape_field(text: String) -> String {
    let needs_quotes =
        text.contains(',') || text.contains('"') || text.contains('\r') || text.contains('\n');
    if !needs_quotes {
        return text;
    }
    format!("\"{}\"", text.replace('"', "\"\""))
}

// The first line of the CSV file: the column names.
pub fn csv_header() -> String {
    String::from("pid,ppid,user,state,nice,cpu_percent,memory_percent,rss_kib,threads,name,command")
}

// One process as one CSV line. The CPU column is empty when there is no
// reading yet. processes_to_csv converts CPU % to the chosen convention
// before calling this.
pub fn process_to_csv_row(process: &ProcessInfo) -> String {
    let cpu_text = match process.cpu_percent_per_core {
        Some(percent) => format!("{:.1}", percent),
        None => String::new(),
    };
    let fields = vec![
        process.pid.to_string(),
        process.ppid.to_string(),
        csv_escape_field(process.user_name.clone()),
        process.state.to_string(),
        process.nice.to_string(),
        cpu_text,
        format!("{:.1}", process.memory_percent),
        process.rss_kib.to_string(),
        process.thread_count.to_string(),
        csv_escape_field(process.name.clone()),
        csv_escape_field(process.cmdline.clone()),
    ];
    fields.join(",")
}

// The whole CSV text: header plus one line per process.
// For the whole-machine convention the CPU values are divided by the CPU
// count first, so the file shows what the screen shows.
pub fn processes_to_csv(list: &Vec<ProcessInfo>, cpu_mode: CpuMode, cpu_count: u32) -> String {
    let mut text = csv_header();
    text.push('\n');
    for process in list {
        let mut row_process = process.clone();
        if cpu_mode == CpuMode::WholeMachine {
            if let Some(percent) = row_process.cpu_percent_per_core {
                row_process.cpu_percent_per_core =
                    Some(convert_to_whole_machine(percent, cpu_count));
            }
        }
        text.push_str(&process_to_csv_row(&row_process));
        text.push('\n');
    }
    text
}

// The process list as pretty-printed JSON (an array of objects whose keys
// are the ProcessInfo field names). CPU % is always per core here, and
// the key name says so (cpu_percent_per_core).
pub fn processes_to_json(list: &Vec<ProcessInfo>) -> Result<String, String> {
    match serde_json::to_string_pretty(list) {
        Ok(text) => Ok(text),
        Err(error) => Err(format!("could not create JSON: {}", error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_process() -> ProcessInfo {
        ProcessInfo {
            pid: 42,
            ppid: 1,
            start_time_ticks: 100,
            name: String::from("my,app"),
            cmdline: String::from("say \"hi\"\nbye"),
            state: 'S',
            effective_uid: 1000,
            user_name: String::from("alice"),
            nice: -5,
            thread_count: 3,
            rss_kib: 2048,
            memory_percent: 1.25,
            cpu_percent_per_core: Some(80.0),
            cpu_ticks: 7,
            is_kernel_thread: false,
        }
    }

    // Test U-09.
    #[test]
    fn csv_quoting() {
        assert_eq!(csv_escape_field(String::from("plain")), "plain");
        assert_eq!(csv_escape_field(String::from("a,b")), "\"a,b\"");
        assert_eq!(
            csv_escape_field(String::from("say \"hi\"")),
            "\"say \"\"hi\"\"\""
        );
        assert_eq!(
            csv_escape_field(String::from("line\nbreak")),
            "\"line\nbreak\""
        );
        assert_eq!(csv_escape_field(String::from("cr\rhere")), "\"cr\rhere\"");
    }

    #[test]
    fn csv_rows_and_whole_machine() {
        let list = vec![sample_process()];
        let per_core = processes_to_csv(&list, CpuMode::PerCore, 4);
        assert!(per_core.starts_with("pid,ppid,"));
        assert!(per_core.contains("42,1,alice,S,-5,80.0,1.2,2048,3,\"my,app\","));
        let whole = processes_to_csv(&list, CpuMode::WholeMachine, 4);
        assert!(whole.contains(",20.0,"));
    }

    #[test]
    fn json_has_the_fields() {
        let text = processes_to_json(&vec![sample_process()]).unwrap();
        assert!(text.contains("\"pid\": 42"));
        assert!(text.contains("\"cpu_percent_per_core\": 80.0"));
        // The newline in the command line is escaped, not written raw.
        assert!(text.contains("\\nbye"));
    }
}
