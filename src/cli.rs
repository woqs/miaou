use std::error::Error;
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub enum CliError {
    MissingPath,
    TooManyArguments,
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingPath => write!(formatter, "missing local HTML file path"),
            Self::TooManyArguments => {
                write!(formatter, "expected exactly one local HTML file path")
            }
        }
    }
}

impl Error for CliError {}

pub fn parse_single_path<I, S>(args: I) -> Result<PathBuf, CliError>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut args = args.into_iter();
    let path: String = args.next().ok_or(CliError::MissingPath)?.into();

    if args.next().is_some() {
        return Err(CliError::TooManyArguments);
    }

    Ok(PathBuf::from(path))
}
