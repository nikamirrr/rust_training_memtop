use std::env;

#[derive(PartialEq)]
pub enum ExpectParam {
    GeneralParam,
    ProcDir,
    TopN,
    OutFile,
}

pub struct CLIParams {
    pub is_dry_run: bool,
    pub out_filename: String,
    pub top_n: u32,
    pub proc_dir: String,
}

pub fn parse_cli_args() -> Result<CLIParams, &'static str> {
    let mut expect_param = ExpectParam::GeneralParam;
    let mut parsed_params = CLIParams {
        is_dry_run: false,
        out_filename: String::from(""),
        top_n: 5_u32,
        proc_dir: String::from("/proc/"),
    };

    for argument in env::args().skip(1) {
        match expect_param {
            ExpectParam::ProcDir => {
                parsed_params.proc_dir = argument;
                expect_param = ExpectParam::GeneralParam;
            }
            ExpectParam::TopN => {
                if let Ok(n_value) = argument.parse::<u32>()
                    && (1..=50).contains(&n_value)
                {
                    parsed_params.top_n = n_value;
                } else {
                    return Err("Non-numeric top N value");
                }
                expect_param = ExpectParam::GeneralParam;
            }
            ExpectParam::OutFile => {
                parsed_params.out_filename = argument;
                expect_param = ExpectParam::GeneralParam;
            }
            ExpectParam::GeneralParam => {
                if argument == "--dry-run" {
                    parsed_params.is_dry_run = true;
                } else if argument == "--proc-root" {
                    expect_param = ExpectParam::ProcDir;
                } else if argument == "--top-n" {
                    expect_param = ExpectParam::TopN
                } else if argument == "--out" {
                    expect_param = ExpectParam::OutFile
                } else {
                    return Err("Uexpected param");
                }
            }
        }
    }
    if parsed_params.is_dry_run == !parsed_params.out_filename.is_empty()
        || expect_param != ExpectParam::GeneralParam
    {
        Err("Invalid param combination")
    } else {
        Ok(parsed_params)
    }
}
