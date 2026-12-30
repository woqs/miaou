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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TabId(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseOutcome {
    TabClosed,
    WindowClosed,
}

#[derive(Debug)]
struct TabEntry<T> {
    id: TabId,
    value: T,
}

#[derive(Debug)]
pub struct TabCollection<T> {
    entries: Vec<TabEntry<T>>,
    active_id: Option<TabId>,
    next_id: u64,
}

impl<T> TabCollection<T> {
    pub fn new(value: T) -> Self {
        let id = TabId(1);
        Self {
            entries: vec![TabEntry { id, value }],
            active_id: Some(id),
            next_id: 2,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn active_id(&self) -> Option<TabId> {
        self.active_id
    }

    pub fn active(&self) -> Option<&T> {
        self.active_id.and_then(|id| self.get(id))
    }

    pub fn get(&self, id: TabId) -> Option<&T> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| &entry.value)
    }

    pub fn iter(&self) -> impl Iterator<Item = (TabId, &T)> + '_ {
        self.entries.iter().map(|entry| (entry.id, &entry.value))
    }

    pub fn push(&mut self, value: T) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        self.entries.push(TabEntry { id, value });
        self.active_id = Some(id);
        id
    }

    pub fn activate(&mut self, id: TabId) -> bool {
        if self.get(id).is_none() {
            return false;
        }

        self.active_id = Some(id);
        true
    }

    pub fn close(&mut self, id: TabId) -> Option<CloseOutcome> {
        let index = self.entries.iter().position(|entry| entry.id == id)?;

        if self.entries.len() == 1 {
            self.entries.clear();
            self.active_id = None;
            return Some(CloseOutcome::WindowClosed);
        }

        let was_active = self.active_id == Some(id);
        self.entries.remove(index);
        if was_active {
            let new_index = index.min(self.entries.len() - 1);
            self.active_id = Some(self.entries[new_index].id);
        }

        Some(CloseOutcome::TabClosed)
    }
}
