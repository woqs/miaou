use servo::{
    Code, DevicePoint, InputEvent, Key as ServoKey, KeyState as ServoKeyState,
    KeyboardEvent as ServoKeyboardEvent, Location, Modifiers, MouseButton as ServoMouseButton,
    MouseButtonAction, MouseButtonEvent, MouseMoveEvent, NamedKey as ServoNamedKey, WebViewPoint,
    WheelDelta, WheelEvent, WheelMode,
};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{
    ElementState, KeyEvent as WinitKeyEvent, MouseButton as WinitMouseButton,
    MouseScrollDelta as WinitMouseScrollDelta,
};
use winit::keyboard::{
    Key as WinitKey, KeyCode as WinitKeyCode, KeyLocation as WinitKeyLocation, ModifiersState,
    NamedKey as WinitNamedKey, PhysicalKey,
};

#[derive(Clone, Copy, Debug)]
pub struct ContentGeometry {
    toolbar_height: u32,
    content_size: PhysicalSize<u32>,
}

impl ContentGeometry {
    pub fn new(toolbar_height: u32, content_size: PhysicalSize<u32>) -> Self {
        Self {
            toolbar_height,
            content_size,
        }
    }
}

#[derive(Clone, Debug)]
pub struct KeyInput {
    logical_key: WinitKey,
    physical_key: PhysicalKey,
    location: WinitKeyLocation,
    state: ElementState,
    repeat: bool,
    modifiers: ModifiersState,
}

impl KeyInput {
    pub fn new(
        logical_key: WinitKey,
        physical_key: PhysicalKey,
        location: WinitKeyLocation,
        state: ElementState,
        repeat: bool,
        modifiers: ModifiersState,
    ) -> Self {
        Self {
            logical_key,
            physical_key,
            location,
            state,
            repeat,
            modifiers,
        }
    }

    pub fn from_event(event: &WinitKeyEvent, modifiers: ModifiersState) -> Self {
        Self::new(
            event.logical_key.clone(),
            event.physical_key,
            event.location,
            event.state,
            event.repeat,
            modifiers,
        )
    }
}

fn content_point(
    position: PhysicalPosition<f64>,
    geometry: ContentGeometry,
) -> Option<WebViewPoint> {
    let x = position.x;
    let y = position.y - f64::from(geometry.toolbar_height);
    let width = f64::from(geometry.content_size.width);
    let height = f64::from(geometry.content_size.height);

    if !x.is_finite() || !y.is_finite() || x < 0.0 || y < 0.0 || x >= width || y >= height {
        return None;
    }

    Some(WebViewPoint::Device(DevicePoint::new(x as f32, y as f32)))
}

pub fn route_cursor_moved(
    consumed: bool,
    position: PhysicalPosition<f64>,
    geometry: ContentGeometry,
) -> Option<InputEvent> {
    if consumed {
        return None;
    }

    let point = content_point(position, geometry)?;
    Some(InputEvent::MouseMove(MouseMoveEvent::new(point)))
}

pub fn route_mouse_button(
    consumed: bool,
    position: PhysicalPosition<f64>,
    state: ElementState,
    button: WinitMouseButton,
    geometry: ContentGeometry,
) -> Option<InputEvent> {
    if consumed || button != WinitMouseButton::Left {
        return None;
    }

    let point = content_point(position, geometry)?;
    let action = match state {
        ElementState::Pressed => MouseButtonAction::Down,
        ElementState::Released => MouseButtonAction::Up,
    };
    Some(InputEvent::MouseButton(MouseButtonEvent::new(
        action,
        ServoMouseButton::Primary,
        point,
    )))
}

pub fn route_mouse_wheel(
    consumed: bool,
    position: PhysicalPosition<f64>,
    delta: WinitMouseScrollDelta,
    modifiers: ModifiersState,
    geometry: ContentGeometry,
) -> Option<InputEvent> {
    if consumed {
        return None;
    }

    let (x, y, mode) = match delta {
        WinitMouseScrollDelta::LineDelta(x, y) => {
            (f64::from(x), f64::from(y), WheelMode::DeltaLine)
        }
        WinitMouseScrollDelta::PixelDelta(pixel) => (pixel.x, pixel.y, WheelMode::DeltaPixel),
    };
    if !x.is_finite() || !y.is_finite() || (x == 0.0 && y == 0.0) {
        return None;
    }

    let point = content_point(position, geometry)?;
    let delta = WheelDelta { x, y, z: 0.0, mode };
    Some(InputEvent::Wheel(WheelEvent::new(
        delta,
        point,
        map_modifiers(modifiers),
    )))
}

pub fn route_keyboard(input: &KeyInput, consumed: bool, synthetic: bool) -> Option<InputEvent> {
    if consumed || (synthetic && input.state == ElementState::Pressed) {
        return None;
    }

    let state = match input.state {
        ElementState::Pressed => ServoKeyState::Down,
        ElementState::Released => ServoKeyState::Up,
    };
    let event = ServoKeyboardEvent::new_without_event(
        state,
        map_key(&input.logical_key),
        map_code(&input.physical_key),
        map_location(input.location),
        map_modifiers(input.modifiers),
        input.repeat,
        false,
    );
    Some(InputEvent::Keyboard(event))
}

fn map_key(key: &WinitKey) -> ServoKey {
    match key {
        WinitKey::Character(value) => ServoKey::Character(value.to_string()),
        WinitKey::Named(named) => ServoKey::Named(map_named_key(named)),
        WinitKey::Dead(_) | WinitKey::Unidentified(_) => {
            ServoKey::Named(ServoNamedKey::Unidentified)
        }
    }
}

macro_rules! map_named_key {
    ($key:expr, $($variant:ident),+ $(,)?) => {
        match $key {
            $(WinitNamedKey::$variant => ServoNamedKey::$variant),+,
            _ => ServoNamedKey::Unidentified,
        }
    };
}

fn map_named_key(key: &WinitNamedKey) -> ServoNamedKey {
    map_named_key!(
        key, Alt, AltGraph, CapsLock, Control, Meta, Shift, NumLock, ScrollLock, Enter, Tab,
        ArrowDown, ArrowLeft, ArrowRight, ArrowUp, End, Home, PageDown, PageUp, Backspace, Delete,
        Insert, Escape,
    )
}

macro_rules! map_code {
    ($key:expr, $($variant:ident),+ $(,)?) => {
        match $key {
            PhysicalKey::Code(WinitKeyCode::SuperLeft) => Code::MetaLeft,
            PhysicalKey::Code(WinitKeyCode::SuperRight) => Code::MetaRight,
            $(PhysicalKey::Code(WinitKeyCode::$variant) => Code::$variant),+,
            _ => Code::Unidentified,
        }
    };
}

fn map_code(key: &PhysicalKey) -> Code {
    map_code!(
        key,
        Backquote,
        Backslash,
        BracketLeft,
        BracketRight,
        Comma,
        Digit0,
        Digit1,
        Digit2,
        Digit3,
        Digit4,
        Digit5,
        Digit6,
        Digit7,
        Digit8,
        Digit9,
        Equal,
        KeyA,
        KeyB,
        KeyC,
        KeyD,
        KeyE,
        KeyF,
        KeyG,
        KeyH,
        KeyI,
        KeyJ,
        KeyK,
        KeyL,
        KeyM,
        KeyN,
        KeyO,
        KeyP,
        KeyQ,
        KeyR,
        KeyS,
        KeyT,
        KeyU,
        KeyV,
        KeyW,
        KeyX,
        KeyY,
        KeyZ,
        Minus,
        Period,
        Quote,
        Semicolon,
        Slash,
        AltLeft,
        AltRight,
        Backspace,
        CapsLock,
        ControlLeft,
        ControlRight,
        Enter,
        ShiftLeft,
        ShiftRight,
        Space,
        Tab,
        Delete,
        End,
        Home,
        Insert,
        PageDown,
        PageUp,
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        ArrowUp,
        Escape,
    )
}

fn map_location(location: WinitKeyLocation) -> Location {
    match location {
        WinitKeyLocation::Standard => Location::Standard,
        WinitKeyLocation::Left => Location::Left,
        WinitKeyLocation::Right => Location::Right,
        WinitKeyLocation::Numpad => Location::Numpad,
    }
}

fn map_modifiers(state: ModifiersState) -> Modifiers {
    let mut modifiers = Modifiers::empty();
    if state.shift_key() {
        modifiers.insert(Modifiers::SHIFT);
    }
    if state.control_key() {
        modifiers.insert(Modifiers::CONTROL);
    }
    if state.alt_key() {
        modifiers.insert(Modifiers::ALT);
    }
    if state.super_key() {
        modifiers.insert(Modifiers::META);
    }
    modifiers
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalCommand {
    NewTab,
    CloseTab,
}

pub fn global_command(
    key: &WinitKey,
    modifiers: ModifiersState,
    state: ElementState,
) -> Option<GlobalCommand> {
    if state != ElementState::Pressed
        || !modifiers.super_key()
        || modifiers.shift_key()
        || modifiers.control_key()
        || modifiers.alt_key()
    {
        return None;
    }

    match key {
        WinitKey::Character(value) if value.eq_ignore_ascii_case("t") => {
            Some(GlobalCommand::NewTab)
        }
        WinitKey::Character(value) if value.eq_ignore_ascii_case("w") => {
            Some(GlobalCommand::CloseTab)
        }
        _ => None,
    }
}
