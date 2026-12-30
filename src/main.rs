use miaou::application::open_local_file;
use miaou::cli::parse_single_path;
use miaou::infrastructure::FileSystemDocumentLoader;
use miaou::servo_adapter;
use std::error::Error;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("miaou: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let path = parse_single_path(std::env::args().skip(1))?;
    let document = open_local_file(&FileSystemDocumentLoader, &path)?;
    servo_adapter::run(&document)?;

    Ok(())
}
