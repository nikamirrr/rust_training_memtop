use std::cmp::{Ordering, Reverse};
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::Path;

#[derive(Default, Debug)]
pub struct MemInfo {
    pub total_kb: u64,
    pub available_kb: u64,
    pub free_kb: u64,
    pub buffers_kb: u64,
    pub cached_kb: u64,
    pub swaptotal_kb: u64,
    pub swapfree_kb: u64,
}

pub const MEMINFO_FILE: &str = "meminfo";

impl MemInfo {
    pub fn used_percent(&self) -> f64 {
        if self.total_kb == 0 || self.total_kb < self.available_kb {
            0_f64
        } else {
            (self.total_kb - self.available_kb) as f64 * 100.0_f64 / self.total_kb as f64
        }
    }
}

impl fmt::Display for MemInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "system total_kb={} available_kb={} used_percent={:.2}",
            self.total_kb,
            self.available_kb,
            self.used_percent()
        )
    }
}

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

pub fn parse_meminfo(text: &str) -> Option<MemInfo> {
    let raw_parsed_meminfo: HashMap<&str, &str> =
        text.lines().filter_map(|l| l.split_once(":")).collect();
    let mut result = MemInfo {
        total_kb: parse_meminfo_key(&raw_parsed_meminfo, "MemTotal")?,
        ..Default::default()
    };

    if result.total_kb == 0 {
        return None;
    }
    result.available_kb = parse_meminfo_key(&raw_parsed_meminfo, "MemAvailable")?;
    if result.available_kb > result.total_kb {
        return None;
    }

    result.free_kb = parse_meminfo_key(&raw_parsed_meminfo, "MemFree")?;
    result.buffers_kb = parse_meminfo_key(&raw_parsed_meminfo, "Buffers")?;
    result.cached_kb = parse_meminfo_key(&raw_parsed_meminfo, "Cached")?;
    result.swaptotal_kb = parse_meminfo_key(&raw_parsed_meminfo, "SwapTotal")?;
    result.swapfree_kb = parse_meminfo_key(&raw_parsed_meminfo, "SwapFree")?;

    Some(result)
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
