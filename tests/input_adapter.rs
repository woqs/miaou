use miaou::input_adapter::{
    ContentGeometry, KeyInput, route_cursor_moved, route_keyboard, route_mouse_button,
};
use servo::{
    Code, DevicePoint, InputEvent, Key as ServoKey, Location, Modifiers, NamedKey as ServoNamedKey,
    WebViewPoint,
};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton};
use winit::keyboard::{Key, KeyCode, KeyLocation, ModifiersState, NamedKey, PhysicalKey};

fn geometry() -> ContentGeometry {
    ContentGeometry::new(88, PhysicalSize::new(800, 512))
}

fn position(x: f64, y: f64) -> PhysicalPosition<f64> {
    PhysicalPosition::new(x, y)
}

fn character_input() -> KeyInput {
    KeyInput::new(
        Key::Character("x".into()),
        PhysicalKey::Code(KeyCode::KeyX),
        KeyLocation::Standard,
        ElementState::Pressed,
        false,
        ModifiersState::SHIFT,
    )
}

fn device_point(point: WebViewPoint) -> DevicePoint {
    match point {
        WebViewPoint::Device(point) => point,
        _ => panic!("expected device coordinates"),
    }
}

#[test]
fn converts_window_position_to_content_device_point() {
    let event = route_cursor_moved(false, position(100.0, 200.0), geometry()).unwrap();

    match event {
        InputEvent::MouseMove(event) => {
            assert_eq!(device_point(event.point), DevicePoint::new(100.0, 112.0));
        }
        _ => panic!("expected a mouse move event"),
    }
}

#[test]
fn rejects_toolbar_and_outside_content_positions() {
    for point in [
        position(100.0, 87.0),
        position(-1.0, 200.0),
        position(801.0, 200.0),
        position(100.0, 600.0),
    ] {
        assert!(route_cursor_moved(false, point, geometry()).is_none());
    }
}

#[test]
fn egui_consumption_prevents_mouse_forwarding() {
    assert!(route_cursor_moved(true, position(100.0, 200.0), geometry()).is_none());
    assert!(
        route_mouse_button(
            true,
            position(100.0, 200.0),
            ElementState::Pressed,
            MouseButton::Left,
            geometry(),
        )
        .is_none()
    );
}

#[test]
fn maps_primary_mouse_down_and_up() {
    for (state, expected_down) in [
        (ElementState::Pressed, true),
        (ElementState::Released, false),
    ] {
        let event = route_mouse_button(
            false,
            position(100.0, 200.0),
            state,
            MouseButton::Left,
            geometry(),
        )
        .unwrap();

        match event {
            InputEvent::MouseButton(event) => {
                assert_eq!(event.button, servo::MouseButton::Primary);
                assert_eq!(
                    matches!(event.action, servo::MouseButtonAction::Down),
                    expected_down
                );
                assert_eq!(device_point(event.point), DevicePoint::new(100.0, 112.0));
            }
            _ => panic!("expected a mouse button event"),
        }
    }
}

#[test]
fn ignores_non_primary_mouse_buttons() {
    assert!(
        route_mouse_button(
            false,
            position(100.0, 200.0),
            ElementState::Pressed,
            MouseButton::Right,
            geometry(),
        )
        .is_none()
    );
}

#[test]
fn maps_character_keyboard_event_with_modifiers() {
    let event = route_keyboard(&character_input(), false, false).unwrap();

    match event {
        InputEvent::Keyboard(event) => {
            assert!(matches!(event.event.state, servo::KeyState::Down));
            assert_eq!(event.event.key, ServoKey::Character("x".to_owned()));
            assert_eq!(event.event.code, Code::KeyX);
            assert_eq!(event.event.location, Location::Standard);
            assert_eq!(event.event.modifiers, Modifiers::SHIFT);
            assert!(!event.event.repeat);
            assert!(!event.event.is_composing);
        }
        _ => panic!("expected a keyboard event"),
    }
}

#[test]
fn maps_backspace_and_key_release() {
    let input = KeyInput::new(
        Key::Named(NamedKey::Backspace),
        PhysicalKey::Code(KeyCode::Backspace),
        KeyLocation::Standard,
        ElementState::Released,
        true,
        ModifiersState::empty(),
    );

    let event = route_keyboard(&input, false, false).unwrap();

    match event {
        InputEvent::Keyboard(event) => {
            assert!(matches!(event.event.state, servo::KeyState::Up));
            assert_eq!(event.event.key, ServoKey::Named(ServoNamedKey::Backspace));
            assert_eq!(event.event.code, Code::Backspace);
            assert!(event.event.repeat);
        }
        _ => panic!("expected a keyboard event"),
    }
}

#[test]
fn maps_super_to_meta() {
    let input = KeyInput::new(
        Key::Named(NamedKey::Meta),
        PhysicalKey::Code(KeyCode::SuperLeft),
        KeyLocation::Left,
        ElementState::Pressed,
        false,
        ModifiersState::SUPER,
    );

    let event = route_keyboard(&input, false, false).unwrap();

    match event {
        InputEvent::Keyboard(event) => {
            assert_eq!(event.event.key, ServoKey::Named(ServoNamedKey::Meta));
            assert_eq!(event.event.code, Code::MetaLeft);
            assert_eq!(event.event.location, Location::Left);
            assert_eq!(event.event.modifiers, Modifiers::META);
        }
        _ => panic!("expected a keyboard event"),
    }
}

#[test]
fn falls_back_to_unidentified_for_unsupported_keys() {
    let input = KeyInput::new(
        Key::Named(NamedKey::F35),
        PhysicalKey::Code(KeyCode::F35),
        KeyLocation::Standard,
        ElementState::Pressed,
        false,
        ModifiersState::empty(),
    );

    let event = route_keyboard(&input, false, false).unwrap();

    match event {
        InputEvent::Keyboard(event) => {
            assert_eq!(
                event.event.key,
                ServoKey::Named(ServoNamedKey::Unidentified)
            );
            assert_eq!(event.event.code, Code::Unidentified);
        }
        _ => panic!("expected a keyboard event"),
    }
}

#[test]
fn consumed_and_synthetic_keyboard_input_is_not_forwarded() {
    let input = character_input();

    assert!(route_keyboard(&input, true, false).is_none());
    assert!(route_keyboard(&input, false, true).is_none());

    let released = KeyInput::new(
        Key::Character("x".into()),
        PhysicalKey::Code(KeyCode::KeyX),
        KeyLocation::Standard,
        ElementState::Released,
        false,
        ModifiersState::SHIFT,
    );
    assert!(route_keyboard(&released, false, true).is_some());
}
