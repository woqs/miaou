use miaou::application::{CloseOutcome, TabCollection, TabId};
use miaou::input_adapter::{GlobalCommand, global_command};
use winit::event::ElementState;
use winit::keyboard::{Key, ModifiersState};

fn collection() -> TabCollection<&'static str> {
    TabCollection::new("A")
}

fn character(value: &str) -> Key {
    Key::Character(value.into())
}

#[test]
fn a_new_collection_has_one_active_tab() {
    let tabs = collection();
    let active_id = tabs.active_id().unwrap();

    assert_eq!(tabs.len(), 1);
    assert_eq!(tabs.active(), Some(&"A"));
    assert_eq!(tabs.get(active_id), Some(&"A"));
}

#[test]
fn push_activates_the_new_tab_without_replacing_the_first() {
    let mut tabs = collection();
    let first = tabs.active_id().unwrap();

    let second = tabs.push("B");

    assert_eq!(tabs.len(), 2);
    assert_eq!(tabs.active_id(), Some(second));
    assert_eq!(tabs.active(), Some(&"B"));
    assert_eq!(tabs.get(first), Some(&"A"));
}

#[test]
fn activate_switches_tabs_and_rejects_an_unknown_id() {
    let mut tabs = collection();
    let first = tabs.active_id().unwrap();
    let second = tabs.push("B");

    assert!(tabs.activate(first));
    assert_eq!(tabs.active(), Some(&"A"));
    assert!(!tabs.activate(TabId::default()));
    assert_eq!(tabs.active(), Some(&"A"));
    assert!(tabs.activate(second));
    assert_eq!(tabs.active(), Some(&"B"));
}

#[test]
fn closing_an_inactive_tab_preserves_the_active_tab() {
    let mut tabs = collection();
    let first = tabs.active_id().unwrap();
    let second = tabs.push("B");
    let third = tabs.push("C");

    assert_eq!(tabs.close(first), Some(CloseOutcome::TabClosed));

    assert_eq!(tabs.len(), 2);
    assert_eq!(tabs.active_id(), Some(third));
    assert_eq!(tabs.active(), Some(&"C"));
    assert_eq!(tabs.get(second), Some(&"B"));
    assert_eq!(tabs.get(first), None);
}

#[test]
fn closing_the_active_tab_selects_next_then_previous() {
    let mut tabs = collection();
    let first = tabs.active_id().unwrap();
    let second = tabs.push("B");
    let third = tabs.push("C");
    tabs.activate(second);

    assert_eq!(tabs.close(second), Some(CloseOutcome::TabClosed));
    assert_eq!(tabs.active(), Some(&"C"));

    assert_eq!(tabs.close(third), Some(CloseOutcome::TabClosed));
    assert_eq!(tabs.active(), Some(&"A"));
    assert_eq!(tabs.active_id(), Some(first));
}

#[test]
fn closing_the_last_tab_closes_the_window() {
    let mut tabs = collection();
    let only = tabs.active_id().unwrap();

    assert_eq!(tabs.close(only), Some(CloseOutcome::WindowClosed));
    assert!(tabs.is_empty());
    assert_eq!(tabs.active_id(), None);
    assert_eq!(tabs.active(), None);
    assert_eq!(tabs.close(only), None);
}

#[test]
fn cmd_t_opens_a_tab_only_when_pressed() {
    assert_eq!(
        global_command(
            &character("t"),
            ModifiersState::SUPER,
            ElementState::Pressed
        ),
        Some(GlobalCommand::NewTab)
    );
    assert_eq!(
        global_command(
            &character("t"),
            ModifiersState::SUPER,
            ElementState::Released
        ),
        None
    );
}

#[test]
fn cmd_w_closes_the_active_tab() {
    assert_eq!(
        global_command(
            &character("w"),
            ModifiersState::SUPER,
            ElementState::Pressed
        ),
        Some(GlobalCommand::CloseTab)
    );
}

#[test]
fn plain_keys_do_not_trigger_global_commands() {
    assert_eq!(
        global_command(
            &character("t"),
            ModifiersState::empty(),
            ElementState::Pressed
        ),
        None
    );
    assert_eq!(
        global_command(
            &character("w"),
            ModifiersState::empty(),
            ElementState::Pressed
        ),
        None
    );
}

#[test]
fn additional_modifiers_do_not_trigger_global_commands() {
    for modifiers in [
        ModifiersState::CONTROL,
        ModifiersState::SUPER | ModifiersState::SHIFT,
        ModifiersState::SUPER | ModifiersState::ALT,
    ] {
        assert_eq!(
            global_command(&character("t"), modifiers, ElementState::Pressed),
            None
        );
        assert_eq!(
            global_command(&character("w"), modifiers, ElementState::Pressed),
            None
        );
    }
}
