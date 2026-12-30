use miaou::application::{NavigationPort, NavigationState, go_back, go_forward, submit_url};
use miaou::domain::NavigationUrl;
use std::cell::{Cell, RefCell};

#[derive(Default)]
struct FakeNavigator {
    loaded: RefCell<Vec<NavigationUrl>>,
    back_allowed: Cell<bool>,
    forward_allowed: Cell<bool>,
    back_calls: Cell<usize>,
    forward_calls: Cell<usize>,
}

impl NavigationPort for FakeNavigator {
    fn load(&self, url: NavigationUrl) {
        self.loaded.borrow_mut().push(url);
    }

    fn go_back(&self) {
        self.back_calls.set(self.back_calls.get() + 1);
    }

    fn go_forward(&self) {
        self.forward_calls.set(self.forward_calls.get() + 1);
    }

    fn can_go_back(&self) -> bool {
        self.back_allowed.get()
    }

    fn can_go_forward(&self) -> bool {
        self.forward_allowed.get()
    }
}

fn url(value: &str) -> NavigationUrl {
    NavigationUrl::parse(value).unwrap()
}

fn state() -> NavigationState {
    NavigationState::new(url("file:///tmp/a.html"))
}

#[test]
fn accepts_file_http_and_https_urls() {
    for (value, scheme, normalized) in [
        ("file:///tmp/a.html", "file", "file:///tmp/a.html"),
        ("http://example.com/a", "http", "http://example.com/a"),
        ("https://example.com", "https", "https://example.com/"),
    ] {
        let parsed = NavigationUrl::parse(value).unwrap();

        assert_eq!(parsed.as_url().scheme(), scheme);
        assert_eq!(parsed.to_string(), normalized);
    }
}

#[test]
fn rejects_an_invalid_url_with_an_explicit_error() {
    let error = NavigationUrl::parse("not a valid URL").unwrap_err();

    assert!(error.to_string().contains("invalid URL"));
    assert!(error.to_string().contains("not a valid URL"));
}

#[test]
fn invalid_submission_preserves_the_current_url_and_does_not_navigate() {
    let navigator = FakeNavigator::default();
    let mut state = state();
    let initial_url = state.current_url().clone();

    let result = submit_url(&mut state, &navigator, "not a valid URL");

    assert!(result.is_err());
    assert_eq!(state.current_url(), &initial_url);
    assert!(
        state
            .invalid_url_error()
            .is_some_and(|error| error.to_string().contains("invalid URL"))
    );
    assert!(navigator.loaded.borrow().is_empty());
}

#[test]
fn valid_submission_loads_the_url_and_clears_a_previous_error() {
    let navigator = FakeNavigator::default();
    let mut state = state();
    submit_url(&mut state, &navigator, "invalid").unwrap_err();
    let destination = url("https://example.com/next");

    let result = submit_url(&mut state, &navigator, destination.as_url().as_str());

    assert!(result.is_ok());
    assert_eq!(
        navigator.loaded.borrow().as_slice(),
        std::slice::from_ref(&destination)
    );
    assert!(state.invalid_url_error().is_none());
    assert_eq!(state.current_url(), &url("file:///tmp/a.html"));

    state.url_changed(destination.clone());
    assert_eq!(state.current_url(), &destination);
}

#[test]
fn url_changes_replace_the_displayed_url_and_clear_an_error() {
    let navigator = FakeNavigator::default();
    let mut state = state();
    submit_url(&mut state, &navigator, "invalid").unwrap_err();
    let redirected = url("https://example.com/final");

    state.url_changed(redirected.clone());

    assert_eq!(state.current_url(), &redirected);
    assert!(state.invalid_url_error().is_none());
}

#[test]
fn back_is_only_requested_when_history_allows_it() {
    let navigator = FakeNavigator::default();

    assert!(!go_back(&navigator));
    assert_eq!(navigator.back_calls.get(), 0);

    navigator.back_allowed.set(true);
    assert!(go_back(&navigator));
    assert_eq!(navigator.back_calls.get(), 1);
}

#[test]
fn forward_is_only_requested_when_history_allows_it() {
    let navigator = FakeNavigator::default();

    assert!(!go_forward(&navigator));
    assert_eq!(navigator.forward_calls.get(), 0);

    navigator.forward_allowed.set(true);
    assert!(go_forward(&navigator));
    assert_eq!(navigator.forward_calls.get(), 1);
}
