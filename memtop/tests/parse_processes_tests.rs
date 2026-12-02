#[cfg(test)]
mod tests {
    use memtop::*;
    use procs::*;
    use std::fs;
    use std::path::Path;
    use tempfile::{TempDir, tempdir};

    struct TestEnv {
        dir: TempDir,
    }
    impl TestEnv {
        fn new() -> Self {
            Self {
                dir: tempdir().expect("failed to create temp dir"),
            }
        }
        fn with_file(self, relative_path: &str, content: &str) -> Self {
            let full_path = self.dir.path().join(relative_path);
            if let Some(parent) = full_path.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(full_path, content).unwrap();
            self
        }

        fn path(&self) -> &Path {
            self.dir.path()
        }
    }

    #[test]
    fn parse_empty() {
        let env = TestEnv::new();
        let test_result = scan_processes(env.path());
        assert!(test_result.is_ok());
        assert!(test_result.unwrap().is_empty());
    }

    #[test]
    fn parse_non_numeric_folder() {
        let env = TestEnv::new().with_file("sdfdsf/status", "sdfdf");
        let test_result = scan_processes(env.path());
        assert!(test_result.is_ok());
        assert!(test_result.unwrap().is_empty());
    }

    #[test]
    fn parse_bad_folder() {
        let test_result = scan_processes(Path::new(
            "j234kl2j34kl23j4e2kl3ej2kl3djkfjaklsfjsflkjsdfklsjdflksdfjldksfjkl23rj2kl3e4",
        ));
        assert!(test_result.is_err());
    }

    #[test]
    fn parse_single_file() {
        let env = TestEnv::new()
            .with_file("3434/status", "Name:  test_process\nVmRSS: 1234 kB\nPid: 3434\nVmHWM: 33434 kB\nRssAnon: 2334 kB\nRssFile: 2234 kB\nRssShmem: 23443 kB\n")
            .with_file("3435/status", "Name:  test_process\nPid: 3435\nVmHWM: 33434 kB\nRssAnon: 2334 kB\nRssFile: 2234 kB\nRssShmem: 23443 kB\n")
            .with_file("sdfdsf/status", "sdfdf")
            .with_file("144/status", "sdfdf")
            .with_file("34345/status", "Name:  test_process\nVmRSS: 1234 kB\nPid: 3434\nVmHWM: 33434 kB\nRssAnon: 2334 kB\nRssFile: 2234 kB\nRssShmem: 23443 kB\n");
        let test_result = scan_processes(env.path());
        assert!(test_result.is_ok());
        let processes = test_result.unwrap();
        assert_eq!(processes.len(), 1);
        let test_proc = &processes[0];

        assert_eq!(test_proc.name, "test_process");
        assert_eq!(test_proc.pid, 3434);
        assert_eq!(test_proc.rss_kb, 1234);
    }
}
