use crate::domain::{InvalidNavigationUrl, LocalDocument, NavigationUrl};
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct LoadError {
    pub path: PathBuf,
    pub source: std::io::Error,
}

impl fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = if self.source.kind() == std::io::ErrorKind::NotFound {
            "local HTML file not found"
        } else {
            "unable to read local HTML file"
        };

        write!(
            formatter,
            "{} '{}': {}",
            message,
            self.path.display(),
            self.source
        )
    }
}

impl Error for LoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

pub trait DocumentLoader {
    fn load(&self, path: &Path) -> Result<LocalDocument, LoadError>;
}

pub fn open_local_file(
    loader: &impl DocumentLoader,
    path: &Path,
) -> Result<LocalDocument, LoadError> {
    loader.load(path)
}

#[derive(Debug)]
pub struct NavigationState {
    current_url: NavigationUrl,
    invalid_url_error: Option<InvalidNavigationUrl>,
}

impl NavigationState {
    pub fn new(current_url: NavigationUrl) -> Self {
        Self {
            current_url,
            invalid_url_error: None,
        }
    }

    pub fn current_url(&self) -> &NavigationUrl {
        &self.current_url
    }

    pub fn invalid_url_error(&self) -> Option<&InvalidNavigationUrl> {
        self.invalid_url_error.as_ref()
    }

    pub fn url_changed(&mut self, url: NavigationUrl) {
        self.current_url = url;
        self.invalid_url_error = None;
    }
}

/// Port between the navigation use cases and the browser engine adapter.
pub trait NavigationPort {
    fn load(&self, url: NavigationUrl);
    fn go_back(&self);
    fn go_forward(&self);
    fn can_go_back(&self) -> bool;
    fn can_go_forward(&self) -> bool;
}

/// Start loading a valid URL. The actual current URL is confirmed later by the
/// engine adapter, since loading and redirects can change it.
pub fn submit_url(
    state: &mut NavigationState,
    navigator: &impl NavigationPort,
    input: &str,
) -> Result<(), InvalidNavigationUrl> {
    let url = match NavigationUrl::parse(input) {
        Ok(url) => url,
        Err(error) => {
            state.invalid_url_error = Some(error.clone());
            return Err(error);
        }
    };

    state.invalid_url_error = None;
    navigator.load(url);
    Ok(())
}

pub fn go_back(navigator: &impl NavigationPort) -> bool {
    if !navigator.can_go_back() {
        return false;
    }

    navigator.go_back();
    true
}

pub fn go_forward(navigator: &impl NavigationPort) -> bool {
    if !navigator.can_go_forward() {
        return false;
    }

    navigator.go_forward();
    true
}
