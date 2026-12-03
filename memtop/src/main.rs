use memtop::app::*;
use memtop::cli::*;

fn main() {
    if ctrlc::set_handler(move || {
        std::process::exit(0);
    })
    .is_err()
    {
        std::process::exit(1);
    }
    let cli_params = match parse_cli_args() {
        Ok(args) => args,
        Err(_) => {
            std::process::exit(2);
        }
    };
    if memtop_loop(&cli_params).is_err() {
        std::process::exit(1);
    }
}
