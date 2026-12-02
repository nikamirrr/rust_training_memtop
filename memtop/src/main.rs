use memtop::app::*;
use memtop::cli::*;

fn main() {
    let cli_params = match parse_cli_args() {
        Ok(args) => args,
        Err(_) => {
            std::process::exit(2);
        }
    };
    if memtop(cli_params).is_err() {
        std::process::exit(1);
    }
}
