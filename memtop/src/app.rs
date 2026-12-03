use super::cli::*;
use super::meminfo::*;
use super::procs::*;
use super::publisher::*;
use super::store::*;
use std::collections::BinaryHeap;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{thread, time::Duration};
use thiserror::Error;
use tracing::warn;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Error)]
pub enum MemTopError {
    #[error("I/O error: {0}")]
    IoError(#[from] io::Error),

    #[error("Error reading meminfo file {0}")]
    MemInfoReadError(String, io::Error),

    #[error("Error parsing meminfo file {0}: {1}")]
    MemInfoParseError(String, String),

    #[error("Error scanning processes {0}")]
    ProcessScanError(String),

    #[error("Error publishing to the memory")]
    MemPublishError(),

    #[error("Error publishing to he JSON file: {0}")]
    JSONPublishError(String),

    #[error("Bad system time: {0}")]
    SystemTimeError(#[from] std::time::SystemTimeError),

    #[error("Output filename is missing")]
    JSONNameMissingError,
}

pub fn memtop(cli_params: &CLIParams) -> Result<(), MemTopError> {
    let mem_info_file = Path::new(&cli_params.proc_dir).join(MEMINFO_FILE);
    let contents = match std::fs::read_to_string(&mem_info_file) {
        Ok(text) => text,
        Err(e) => {
            return Err(MemTopError::MemInfoReadError(
                mem_info_file.display().to_string(),
                e,
            ));
        }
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
                    SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
                )
                .is_err()
                {
                    return Err(MemTopError::MemPublishError());
                };
                println!("{}", p);
            } else if !cli_params.out_filename.is_empty() {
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
                    SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
                )
                .is_err()
                {
                    return Err(MemTopError::JSONPublishError(
                        cli_params.out_filename.clone(),
                    ));
                };
            } else {
                return Err(MemTopError::JSONNameMissingError);
            }
        } else {
            return Err(MemTopError::ProcessScanError(cli_params.proc_dir.clone()));
        }
    } else {
        return Err(MemTopError::MemInfoParseError(
            mem_info_file.display().to_string(),
            contents,
        ));
    }
    Ok(())
}

pub fn memtop_loop(cli_params: &CLIParams) -> Result<(), MemTopError> {
    if cli_params.once {
        memtop(cli_params)
    } else {
        let sleep_time = Duration::from_secs(cli_params.interval as u64);
        tracing_subscriber::fmt()
            .with_writer(std::io::stderr)
            .with_env_filter(EnvFilter::from_default_env()) // Optional: respects RUST_LOG
            .init();

        loop {
            if let Err(result) = memtop(cli_params) {
                warn!("{}", result);
            }
            thread::sleep(sleep_time);
        }
    }
}
