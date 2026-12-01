use memtop::*;
use std::collections::BinaryHeap;
use std::env;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(PartialEq)]
enum ExpectParam {
    GeneralParam,
    ProcDir,
    TopN,
    OutFile,
}

fn main() {
    let mut is_dry_run = false;
    let mut out_filename: String = String::from("");
    let mut expect_param = ExpectParam::GeneralParam;
    let mut top_n = 5_u32;
    let mut proc_dir = String::from("/proc/");

    for argument in env::args().skip(1) {
        match expect_param {
            ExpectParam::ProcDir => {
                proc_dir = argument;
                expect_param = ExpectParam::GeneralParam;
            }
            ExpectParam::TopN => {
                if let Ok(n_value) = argument.parse::<u32>()
                    && (1..=50).contains(&n_value)
                {
                    top_n = n_value;
                } else {
                    std::process::exit(2);
                }
                expect_param = ExpectParam::GeneralParam;
            }
            ExpectParam::OutFile => {
                out_filename = argument;
                expect_param = ExpectParam::GeneralParam;
            }
            ExpectParam::GeneralParam => {
                if argument == "--dry-run" {
                    is_dry_run = true;
                } else if argument == "--proc-root" {
                    expect_param = ExpectParam::ProcDir;
                } else if argument == "--top-n" {
                    expect_param = ExpectParam::TopN
                } else if argument == "--out" {
                    expect_param = ExpectParam::OutFile
                } else {
                    std::process::exit(2);
                }
            }
        }
    }

    if is_dry_run == !out_filename.is_empty() || expect_param != ExpectParam::GeneralParam {
        std::process::exit(2);
    }
    let mem_info_file = Path::new(&proc_dir).join(MEMINFO_FILE);
    let contents = match std::fs::read_to_string(&mem_info_file) {
        Ok(text) => text,
        Err(_e) => std::process::exit(1),
    };

    if let Some(mem_info) = parse_meminfo(&contents) {
        if let Ok(processes) = scan_processes(Path::new(&proc_dir)) {
            let mut heap = BinaryHeap::new();
            for p in processes {
                heap.push(p);
                if heap.len() > top_n as usize {
                    heap.pop();
                }
            }
            let sorted_list: Vec<ProcMem> = heap.into_sorted_vec();

            if is_dry_run {
                let mut p = Publisher::<MemTable>::default();

                if p.publish(
                    &mem_info,
                    &sorted_list,
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .expect("System time is before Unix epoch")
                        .as_secs(),
                )
                .is_err()
                {
                    std::process::exit(1);
                };
                println!("{}", p);
            } else {
                let mut p = match Publisher::<JsonFileTable>::new(&out_filename) {
                    Ok(publisher) => publisher,
                    Err(e) => {
                        eprintln!("Failed to open {}: {}", out_filename, e);
                        std::process::exit(1);
                    }
                };

                if p.publish(
                    &mem_info,
                    &sorted_list,
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .expect("System time is before Unix epoch")
                        .as_secs(),
                )
                .is_err()
                {
                    std::process::exit(1);
                };
                //                println!("{}", p);
            }
        } else {
            std::process::exit(1);
        }
    } else {
        std::process::exit(1);
    }
}
