use serde_json::{Value, json};
use std::cell::RefCell;
use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::fmt;
use std::fs;
use std::fs::File;
use std::io::ErrorKind;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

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

pub trait KvTable {
    fn set(&mut self, key: &str, fields: &[(String, String)]) -> Result<(), String>;
    fn del(&mut self, key: &str) -> Result<(), String>;
    fn keys(&self) -> Result<Vec<String>, String>;
}

#[derive(Default, Debug)]
pub struct MemTable {
    data: BTreeMap<String, Vec<(String, String)>>,
}

impl MemTable {
    pub fn get(&self, key: &str) -> Option<&Vec<(String, String)>> {
        self.data.get(key)
    }
}

impl KvTable for MemTable {
    fn set(&mut self, key: &str, fields: &[(String, String)]) -> Result<(), String> {
        let key_data = self.data.entry(String::from(key)).or_default();

        for (new_name, new_value) in fields {
            let mut found = false;
            for (old_name, old_value) in key_data.iter_mut() {
                if new_name == old_name {
                    *old_value = new_value.clone();
                    found = true;
                    break;
                }
            }
            if !found {
                key_data.push((new_name.clone(), new_value.clone()));
            }
        }

        Ok(())
    }
    fn del(&mut self, key: &str) -> Result<(), String> {
        match self.data.remove(key) {
            Some(_) => Ok(()),
            None => Err(format!("{} does not exists", key)),
        }
    }
    fn keys(&self) -> Result<Vec<String>, String> {
        Ok(self.data.keys().cloned().collect())
    }
}

#[derive(Default, Debug)]
pub struct Publisher<T: KvTable> {
    summary: T,
    ranks: T,
}

impl<T: KvTable> Publisher<T> {
    pub fn publish(
        &mut self,
        mem: &MemInfo,
        top: &[ProcMem],
        now_epoch: u64,
    ) -> Result<(), String> {
        self.summary.set(
            "system",
            &[
                (String::from("total_kb"), mem.total_kb.to_string()),
                (String::from("available_kb"), mem.available_kb.to_string()),
                (
                    String::from("used_percent"),
                    format!("{:.2}", mem.used_percent()),
                ),
                (String::from("updated_at"), now_epoch.to_string()),
            ],
        )?;

        for (index, prc_mem) in top.iter().enumerate() {
            self.ranks.set(
                (index + 1).to_string().as_str(),
                &[
                    (String::from("pid"), prc_mem.pid.to_string()),
                    (String::from("name"), prc_mem.name.clone()),
                    (String::from("rss_kb"), prc_mem.rss_kb.to_string()),
                    (
                        String::from("mem_percent"),
                        format!(
                            "{:.2}",
                            prc_mem.rss_kb as f64 * 100_f64 / mem.total_kb as f64
                        ),
                    ),
                ],
            )?;
        }
        let rank_keys = self.ranks.keys()?;
        for k in rank_keys {
            if let Ok(k_numeric) = k.parse::<u64>()
                && k_numeric > top.len() as u64
            {
                self.ranks.del(k.as_str())?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for Publisher<MemTable> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MEMTOP_SUMMARY|system")?;
        for (k, v) in self
            .summary
            .get("system")
            .expect("system key not found")
            .iter()
        {
            if k != "updated_at" {
                write!(f, " {}={}", k, v)?;
            }
        }
        let mut rnk_keys = self.ranks.keys().expect("keys not found");
        rnk_keys.sort_by_key(|k| k.parse::<usize>().unwrap_or(usize::MAX));
        for rnk in rnk_keys {
            if let Ok(rnk_numeric) = rnk.parse::<u64>() {
                writeln!(f)?;
                write!(f, "MEMTOP_TABLE|{}", rnk_numeric)?;

                for (k, v) in self.ranks.get(rnk.as_str()).expect("key not found") {
                    write!(f, " {}={}", k, v)?;
                }
            }
        }
        writeln!(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publisher_empty() {
        let p = Publisher::<MemTable>::default();
        assert!(p.summary.keys().unwrap().is_empty());
        assert!(p.ranks.keys().unwrap().is_empty());
    }

    #[test]
    fn publisher_simple() {
        let mut p = Publisher::<MemTable>::default();
        let mem_info = MemInfo {
            total_kb: 1_u64,
            available_kb: 2_u64,
            free_kb: 3_u64,
            buffers_kb: 4_u64,
            cached_kb: 5_u64,
            swaptotal_kb: 6_u64,
            swapfree_kb: 7_u64,
        };
        let procs = [
            ProcMem {
                pid: 100,
                name: String::from("sdfdf"),
                rss_kb: 56,
            },
            ProcMem {
                pid: 101,
                name: String::from("sdfdfds"),
                rss_kb: 50,
            },
        ];

        let _ = p.publish(&mem_info, &procs, 12345657_u64);
        assert_eq!(p.summary.keys().unwrap(), ["system"]);
        assert_eq!(p.ranks.keys().unwrap(), [1.to_string(), 2.to_string()]);

        assert_eq!(
            p.summary.get("system").unwrap(),
            &[
                (String::from("total_kb"), String::from("1")),
                (String::from("available_kb"), String::from("2")),
                (String::from("used_percent"), String::from("0.00")),
                (String::from("updated_at"), String::from("12345657"))
            ]
        );
        assert_eq!(
            p.ranks.get("1").unwrap(),
            &[
                (String::from("pid"), String::from("100")),
                (String::from("name"), String::from("sdfdf")),
                (String::from("rss_kb"), String::from("56")),
                (String::from("mem_percent"), String::from("5600.00"))
            ]
        );
        assert_eq!(
            p.ranks.get("2").unwrap(),
            &[
                (String::from("pid"), String::from("101")),
                (String::from("name"), String::from("sdfdfds")),
                (String::from("rss_kb"), String::from("50")),
                (String::from("mem_percent"), String::from("5000.00"))
            ]
        );
        let procs = [ProcMem {
            pid: 1001,
            name: String::from("sdfdf1"),
            rss_kb: 57,
        }];
        let _ = p.publish(&mem_info, &procs, 123456578_u64);
        assert_eq!(p.summary.keys().unwrap(), ["system"]);
        assert_eq!(p.ranks.keys().unwrap(), [1.to_string()]);

        assert_eq!(
            p.summary.get("system").unwrap(),
            &[
                (String::from("total_kb"), String::from("1")),
                (String::from("available_kb"), String::from("2")),
                (String::from("used_percent"), String::from("0.00")),
                (String::from("updated_at"), String::from("123456578"))
            ]
        );
        assert_eq!(
            p.ranks.get("1").unwrap(),
            &[
                (String::from("pid"), String::from("1001")),
                (String::from("name"), String::from("sdfdf1")),
                (String::from("rss_kb"), String::from("57")),
                (String::from("mem_percent"), String::from("5700.00"))
            ]
        );

        let _ = p.ranks.set(
            "testnan",
            &[
                (String::from("a"), String::from("1")),
                (String::from("b"), String::from("2")),
            ],
        );
        let _ = p.publish(&mem_info, &procs, 123456578_u64);
        assert_eq!(p.summary.keys().unwrap(), ["system"]);
        assert_eq!(
            p.ranks.keys().unwrap(),
            [1.to_string(), String::from("testnan")]
        );

        assert_eq!(
            p.summary.get("system").unwrap(),
            &[
                (String::from("total_kb"), String::from("1")),
                (String::from("available_kb"), String::from("2")),
                (String::from("used_percent"), String::from("0.00")),
                (String::from("updated_at"), String::from("123456578"))
            ]
        );
        assert_eq!(
            p.ranks.get("1").unwrap(),
            &[
                (String::from("pid"), String::from("1001")),
                (String::from("name"), String::from("sdfdf1")),
                (String::from("rss_kb"), String::from("57")),
                (String::from("mem_percent"), String::from("5700.00"))
            ]
        );
        assert_eq!(
            p.ranks.get("testnan").unwrap(),
            &[
                (String::from("a"), String::from("1")),
                (String::from("b"), String::from("2"))
            ]
        );
    }
}

#[derive(Default, Debug)]
pub struct JsonDataFile {
    pub path: String,
    pub data: Value,
}

impl JsonDataFile {
    pub fn new(path: impl Into<String>) -> Result<Self, Box<dyn Error>> {
        let path = path.into();

        let data = match fs::read_to_string(&path) {
            Ok(contents) => serde_json::from_str(&contents)?,
            Err(e) if e.kind() == ErrorKind::NotFound => json!({}),
            Err(e) => return Err(e.into()),
        };

        Ok(Self { path, data })
    }

    pub fn save(&self) -> Result<(), Box<dyn Error>> {
        let target_path = Path::new(&self.path);

        if let Some(parent) = target_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }

        let mut tmp_os_str = target_path.as_os_str().to_os_string();
        tmp_os_str.push(format!(".{}.tmp", std::process::id()));
        let tmp_path = PathBuf::from(tmp_os_str);

        let write_result = (|| -> Result<(), Box<dyn Error>> {
            let contents = serde_json::to_string_pretty(&self.data)?;
            let mut file = File::create(&tmp_path)?;
            file.write_all(contents.as_bytes())?;
            file.sync_all()?; // Ensures data hits disk, not just OS cache
            Ok(())
        })();

        if let Err(e) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }

        if let Err(e) = fs::rename(&tmp_path, target_path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(e.into());
        }

        Ok(())
    }
}

impl Drop for JsonDataFile {
    fn drop(&mut self) {
        self.save().expect("Failed to save the json file");
    }
}

pub struct JsonFileTable {
    name: String,
    store: Rc<RefCell<JsonDataFile>>,
}

impl JsonFileTable {
    pub fn new(name: impl Into<String>, store: Rc<RefCell<JsonDataFile>>) -> Self {
        Self {
            name: name.into(),
            store,
        }
    }
    pub fn get(&self, key: &str) -> Option<Vec<(String, String)>> {
        let mut result = Vec::<(String, String)>::new();
        let file = self.store.borrow();
        let stored_data = &file.data.get(&self.name)?.get(key)?;
        let map = stored_data.as_object()?;

        for (k, v) in map {
            if let Some(val_str) = v.as_str() {
                result.push((k.clone(), val_str.to_string()));
            }
        }

        Some(result)
    }
}

impl KvTable for JsonFileTable {
    fn set(&mut self, key: &str, fields: &[(String, String)]) -> Result<(), String> {
        if !fields.is_empty() {
            let mut file = self.store.borrow_mut();

            let table = file
                .data
                .as_object_mut()
                .ok_or_else(|| "Root JSON is not an object".to_string())?
                .entry(&self.name)
                .or_insert_with(|| json!({}));

            let stored_data = table
                .as_object_mut()
                .ok_or_else(|| format!("Table '{}' is not an object", self.name))?
                .entry(key)
                .or_insert_with(|| json!({}));

            for (new_name, new_value) in fields {
                stored_data[new_name] = json!(new_value);
            }

            file.save().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    fn del(&mut self, key: &str) -> Result<(), String> {
        let mut file = self.store.borrow_mut();

        if let Some(table_data) = file.data.get_mut(&self.name) {
            let table_data_map = table_data.as_object_mut().expect("Invalid table format");

            match table_data_map.remove(key) {
                Some(_) => {
                    if table_data_map.is_empty() {
                        file.data
                            .as_object_mut()
                            .expect("Table is not an object")
                            .remove(&self.name);
                    }
                    file.save().map_err(|e| e.to_string())?;
                    Ok(())
                }
                None => Err(format!("{} does not exists", key)),
            }
        } else {
            Ok(())
        }
    }

    fn keys(&self) -> Result<Vec<String>, String> {
        let file = self.store.borrow();

        let Some(map) = file.data.get(&self.name).and_then(|v| v.as_object()) else {
            return Ok(Vec::<String>::new());
        };

        Ok(map.keys().cloned().collect())
    }
}

impl Publisher<JsonFileTable> {
    pub fn new(path: impl Into<String>) -> Result<Self, Box<dyn Error>> {
        let store = Rc::new(RefCell::new(JsonDataFile::new(path)?));
        let summary = JsonFileTable::new("MEMTOP_SUMMARY", Rc::clone(&store));
        let ranks = JsonFileTable::new("MEMTOP_TABLE", Rc::clone(&store));
        Ok(Self { summary, ranks })
    }
}
