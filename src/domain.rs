use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalDocument {
    path: PathBuf,
    html: String,
}

impl LocalDocument {
    pub fn new(path: PathBuf, html: String) -> Self {
        Self { path, html }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn html(&self) -> &str {
        &self.html
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavigationUrl(Url);

impl NavigationUrl {
    pub fn parse(input: &str) -> Result<Self, InvalidNavigationUrl> {
        Url::parse(input.trim())
            .map(Self)
            .map_err(|reason| InvalidNavigationUrl {
                input: input.to_owned(),
                reason,
            })
    }

    pub fn as_url(&self) -> &Url {
        &self.0
    }

    pub fn into_url(self) -> Url {
        self.0
    }
}

impl From<Url> for NavigationUrl {
    fn from(url: Url) -> Self {
        Self(url)
    }
}

impl fmt::Display for NavigationUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidNavigationUrl {
    input: String,
    reason: url::ParseError,
}

impl fmt::Display for InvalidNavigationUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "invalid URL '{}': {}", self.input, self.reason)
    }
}

impl Error for InvalidNavigationUrl {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.reason)
    }
}
