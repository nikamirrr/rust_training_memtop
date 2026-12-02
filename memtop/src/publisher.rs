use super::meminfo::*;
use super::procs::*;
use super::store::*;
use std::cell::RefCell;
use std::error::Error;
use std::fmt;
use std::rc::Rc;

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
        if let Some(system_val) = self.summary.get("system") {
            for (k, v) in system_val.iter() {
                if k != "updated_at" {
                    write!(f, " {}={}", k, v)?;
                }
            }
        }
        if let Ok(mut rnk_keys) = self.ranks.keys() {
            rnk_keys.sort_by_key(|k| k.parse::<usize>().unwrap_or(usize::MAX));
            for rnk in rnk_keys {
                if let Ok(rnk_numeric) = rnk.parse::<u64>() {
                    writeln!(f)?;
                    write!(f, "MEMTOP_TABLE|{}", rnk_numeric)?;
                    if let Some(rnk_val) = self.ranks.get(rnk.as_str()) {
                        for (k, v) in rnk_val {
                            write!(f, " {}={}", k, v)?;
                        }
                    }
                }
            }
        }
        writeln!(f)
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
