Day 1:
A bad MemTotal line would be ignored with filter_map if there is no ":" separator in parse_meminfo in that line, as a result
the MemTotal key would not be found
If on the MemTotal line the value is not numeric with the " kB" suffix the parse_meminfo_key would return None or fail with .ok() call

Dat 2:
`Vec<ProcMem>` (Scan → Print)
**Created in `scan_processes` (`src/lib.rs`)**
**Moved to `main` (`src/lib.rs` → `src/main.rs`)**
**Consumed into `BinaryHeap` (`src/main.rs`)**
**Converted to `sorted_list` (`src/main.rs`)**
**Consumed when printing (`src/main.rs`)**

Passing references
* **`scan_processes(Path::new(&proc_dir))` & `Path::new(&proc_dir)` (`src/main.rs`)**: Borrows `proc_dir` (`&String` → `&Path`) so `main` keeps ownership of `proc_dir` across both `mem_info_file` and `scan_processes`.
* **`parse_meminfo(&contents)` (`src/main.rs`) & `parse_status(pid, &status_content)` (`src/lib.rs`)**: Borrows file contents as `&str` so parsing functions read slices without taking ownership or reallocating the whole file string.
* **`parse_meminfo_key(&raw_parsed_meminfo, ...)` (`src/lib.rs`)**: Passes `&HashMap<&str, &str>` so the map can be queried multiple times across keys without moving it.
* **`Ord::cmp(&self, other: &Self)` and `fmt::Display::fmt(&self, ...)` (`src/lib.rs`)**: Takes `&self` so `BinaryHeap` comparisons and `println!("{}", prc_mem)` read `ProcMem` fields without consuming the structs.

* **No `.clone()` calls exist** in `src/lib.rs` or `src/main.rs`.
* In `parse_status` (`src/lib.rs`), `String::from(raw_parsed_status.get("Name")?.trim())` allocates an owned `String` from a borrowed `&str` slice—a borrow (`&str`) could not be used here because `ProcMem` outlives the temporary `status_content` string read inside `scan_processes`.


Day 3
There are 2 traits to hide the actualy databases The RW DbConnectorTrait and RO StateDbConnectorTrait. They implement the trains for the MockDBConnector that basically stores the mock data in memory.
