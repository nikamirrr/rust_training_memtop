use std::cmp::{Ordering, Reverse};
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::Path;

fn parse_meminfo_key(raw_parsed_meminfo: &HashMap<&str, &str>, key: &str) -> Option<u64> {
    if let Some(value_string_unit) = raw_parsed_meminfo.get(key)
        && let Some((value_string, unit)) = value_string_unit.trim().split_once(" ")
        && unit == "kB"
    {
        value_string.parse::<u64>().ok()
    } else {
        None
    }
}

// Processes
//
#[derive(Debug)]
pub struct ProcMem {
    pub pid: u32,
    pub name: String,
    pub rss_kb: u64,
}
impl Ord for ProcMem {
    fn cmp(&self, other: &Self) -> Ordering {
        (Reverse(self.rss_kb), self.pid).cmp(&(Reverse(other.rss_kb), other.pid))
    }
}

impl PartialOrd for ProcMem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for ProcMem {
    fn eq(&self, other: &Self) -> bool {
        (self.rss_kb, self.pid) == (other.rss_kb, other.pid)
    }
}

impl Eq for ProcMem {}

impl fmt::Display for ProcMem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "pid={} name={} rss_kb={}",
            self.pid, self.name, self.rss_kb
        )
    }
}

pub fn parse_status(pid: u32, text: &str) -> Option<ProcMem> {
    let raw_parsed_status: HashMap<&str, &str> =
        text.lines().filter_map(|l| l.split_once(":")).collect();
    let result = ProcMem {
        pid,
        name: String::from(raw_parsed_status.get("Name")?.trim()),
        rss_kb: parse_meminfo_key(&raw_parsed_status, "VmRSS")?,
    };

    let reqired = ["VmHWM", "RssAnon", "RssFile", "RssShmem"];
    reqired
        .iter()
        .all(|k| raw_parsed_status.contains_key(k))
        .then_some(())?;

    if let Some(pid_from_file) = raw_parsed_status.get("Pid")?.trim().parse::<u32>().ok()
        && pid_from_file == pid
    {
        Some(result)
    } else {
        None
    }
}

pub fn scan_processes(proc_root: &Path) -> Result<Vec<ProcMem>, String> {
    let mut result: Vec<ProcMem> = vec![];
    for entry in fs::read_dir(proc_root).map_err(|e| e.to_string())? {
        if let Ok(entry) = entry
            && entry.path().is_dir()
            && let Some(name) = entry.file_name().to_str()
            && let Ok(pid) = name.parse::<u32>()
            && let Ok(status_content) = std::fs::read_to_string(entry.path().join("status"))
            && let Some(status) = parse_status(pid, &status_content)
        {
            result.push(status);
        }
    }
    Ok(result)
}
