use clap::Parser;

#[derive(PartialEq)]
pub enum ExpectParam {
    GeneralParam,
    ProcDir,
    TopN,
    OutFile,
}

#[derive(Parser, Debug)]
pub struct CLIParams {
    #[arg(long, default_value_t = false)]
    pub once: bool,

    #[arg(long = "dry-run", default_value_t = false)]
    pub is_dry_run: bool,

    #[arg(long = "out", default_value_t = String::from(""))]
    pub out_filename: String,

    #[arg(long = "top-n", default_value_t = 5)]
    pub top_n: u32,

    #[arg(long, default_value_t = 10)]
    pub interval: u32,

    #[arg(long="proc-root", default_value_t = String::from("/proc/"))]
    pub proc_dir: String,
}

pub fn parse_cli_args() -> Result<CLIParams, &'static str> {
    let mut parsed_params = CLIParams::parse();

    if parsed_params.is_dry_run {
        parsed_params.once = true;
    }

    if parsed_params.is_dry_run != parsed_params.out_filename.is_empty()
        || parsed_params.top_n < 1
        || parsed_params.top_n > 50
        || parsed_params.interval < 1
        || parsed_params.interval > 3600
    {
        Err("Invalid param combination")
    } else {
        Ok(parsed_params)
    }
}
