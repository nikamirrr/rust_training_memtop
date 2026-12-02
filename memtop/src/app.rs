use super::cli::*;
use super::meminfo::*;
use super::procs::*;
use super::publisher::*;
use super::store::*;
use std::collections::BinaryHeap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn memtop(cli_params: CLIParams) {
    let mem_info_file = Path::new(&cli_params.proc_dir).join(MEMINFO_FILE);
    let contents = match std::fs::read_to_string(&mem_info_file) {
        Ok(text) => text,
        Err(_e) => std::process::exit(1),
    };

    if let Some(mem_info) = parse_meminfo(&contents) {
        if let Ok(processes) = scan_processes(Path::new(&cli_params.proc_dir)) {
            let mut heap = BinaryHeap::new();
            for p in processes {
                heap.push(p);
                if heap.len() > cli_params.top_n as usize {
                    heap.pop();
                }
            }
            let sorted_list: Vec<ProcMem> = heap.into_sorted_vec();

            if cli_params.is_dry_run {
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
                let mut p = match Publisher::<JsonFileTable>::new(&cli_params.out_filename) {
                    Ok(publisher) => publisher,
                    Err(e) => {
                        eprintln!("Failed to open {}: {}", cli_params.out_filename, e);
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
