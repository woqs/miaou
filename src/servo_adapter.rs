use crate::application::{
    CloseOutcome, NavigationPort, NavigationState, TabCollection, TabId, go_back as navigate_back,
    go_forward as navigate_forward, submit_url,
};
use crate::domain::{LocalDocument, NavigationUrl};
use crate::input_adapter::{
    ContentGeometry, GlobalCommand, KeyInput, global_command, route_cursor_moved, route_keyboard,
    route_mouse_button, route_mouse_wheel,
};
use egui_glow::winit::EguiGlow;
use euclid::Scale;
use euclid::default::{Rect, Size2D};
use servo::{
    EventLoopWaker, InputEvent, OffscreenRenderingContext, Preferences, RenderingContext, Servo,
    ServoBuilder, WebView, WebViewBuilder, WebViewDelegate, WindowRenderingContext,
};
use std::cell::{Cell, RefCell};
use std::error::Error;
use std::io;
use std::path::Path;
use std::rc::Rc;
use url::Url;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

const TAB_STRIP_HEIGHT_POINTS: f32 = 40.0;
const MIN_TAB_WIDTH_POINTS: f32 = 80.0;
const MAX_TAB_WIDTH_POINTS: f32 = 240.0;
const TAB_LIST_SPACING_POINTS: f32 = 8.0;
const TAB_ITEM_SPACING_POINTS: f32 = 2.0;
const TAB_FRAME_PADDING_X_POINTS: f32 = 4.0;
const TAB_CLOSE_BUTTON_WIDTH_POINTS: f32 = 24.0;
const TAB_BUTTON_HEIGHT_POINTS: f32 = 24.0;
const TAB_STRIP_PLUS_RESERVE_POINTS: f32 = 36.0;
const NAVIGATION_BAR_HEIGHT_POINTS: f32 = 44.0;

fn tab_width(available_width: f32, tab_count: usize) -> f32 {
    if tab_count == 0 {
        return 0.0;
    }

    let spacing = TAB_LIST_SPACING_POINTS * tab_count.saturating_sub(1) as f32;
    ((available_width - spacing) / tab_count as f32)
        .clamp(MIN_TAB_WIDTH_POINTS, MAX_TAB_WIDTH_POINTS)
}

fn tab_strip_height_pixels(scale_factor: f64) -> u32 {
    (f64::from(TAB_STRIP_HEIGHT_POINTS) * scale_factor).ceil() as u32
}

fn navigation_bar_height_pixels(scale_factor: f64) -> u32 {
    (f64::from(NAVIGATION_BAR_HEIGHT_POINTS) * scale_factor).ceil() as u32
}

fn chrome_height_pixels(scale_factor: f64) -> u32 {
    tab_strip_height_pixels(scale_factor) + navigation_bar_height_pixels(scale_factor)
}

fn content_size(window_size: PhysicalSize<u32>, scale_factor: f64) -> PhysicalSize<u32> {
    PhysicalSize::new(
        window_size.width.max(1),
        window_size
            .height
            .saturating_sub(chrome_height_pixels(scale_factor))
            .max(1),
    )
}

fn servo_preferences() -> Preferences {
    Preferences {
        dom_intersection_observer_enabled: true,
        ..Preferences::default()
    }
}

/// Convert the one explicitly supplied path into the URL Servo will load.
///
/// Servo requires an absolute path for `Url::from_file_path`. Canonicalizing here
/// also makes the adapter independent from the process's current directory once
/// the path has been resolved.
pub fn local_file_url(path: &Path) -> io::Result<Url> {
    let canonical_path = path.canonicalize()?;

    Url::from_file_path(&canonical_path).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "unable to convert local path '{}' to a file URL",
                canonical_path.display()
            ),
        )
    })
}

/// Run the small native shell around Servo until its window is closed.
pub fn run(document: &LocalDocument) -> Result<(), Box<dyn Error>> {
    let url = local_file_url(document.path())?;

    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| io::Error::other("the rustls crypto provider is already installed"))?;

    let event_loop: EventLoop<WakeEvent> = EventLoop::with_user_event().build()?;
    let mut app = App::new(&event_loop, url);
    event_loop.run_app(&mut app)?;

    if let App::Failed(message) = &app {
        return Err(io::Error::other(message.clone()).into());
    }

    Ok(())
}

#[derive(Clone, Debug)]
struct WakeEvent;

#[derive(Clone)]
struct ServoWaker(EventLoopProxy<WakeEvent>);

impl EventLoopWaker for ServoWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {
        if let Err(error) = self.0.send_event(WakeEvent) {
            tracing::warn!(?error, "unable to wake the winit event loop");
        }
    }
}

#[derive(Clone)]
struct Initial {
    waker: ServoWaker,
    url: Url,
}

enum App {
    Initial(Initial),
    Running(Rc<RunningApp>),
    Failed(String),
}

impl App {
    fn new(event_loop: &EventLoop<WakeEvent>, url: Url) -> Self {
        Self::Initial(Initial {
            waker: ServoWaker(event_loop.create_proxy()),
            url,
        })
    }
}

#[derive(Clone, Copy)]
enum AppIntent {
    SubmitUrl,
    Back,
    Forward,
    NewTab,
    ActivateTab(TabId),
    CloseTab(TabId),
}

struct ServoNavigator {
    webview: WebView,
}

impl NavigationPort for ServoNavigator {
    fn load(&self, url: NavigationUrl) {
        self.webview.load(url.into_url());
    }

    fn go_back(&self) {
        let _traversal_id = self.webview.go_back(1);
    }

    fn go_forward(&self) {
        let _traversal_id = self.webview.go_forward(1);
    }

    fn can_go_back(&self) -> bool {
        self.webview.can_go_back()
    }

    fn can_go_forward(&self) -> bool {
        self.webview.can_go_forward()
    }
}

struct Tab {
    webview: WebView,
    navigator: ServoNavigator,
    navigation_state: Rc<RefCell<NavigationState>>,
    url_input: Rc<RefCell<String>>,
    title: Rc<RefCell<String>>,
}

fn build_tab(
    servo: &Servo,
    rendering_context: Rc<OffscreenRenderingContext>,
    window: Rc<Window>,
    url: Url,
    scale_factor: f64,
) -> Tab {
    let navigation_state = Rc::new(RefCell::new(NavigationState::new(url.clone().into())));
    let url_input = Rc::new(RefCell::new(url.to_string()));
    let title = Rc::new(RefCell::new(url.to_string()));
    let delegate = Rc::new(FrameDelegate {
        window,
        navigation_state: navigation_state.clone(),
        url_input: url_input.clone(),
        title: title.clone(),
    });
    let webview = WebViewBuilder::new(servo, rendering_context)
        .url(url)
        .hidpi_scale_factor(Scale::new(scale_factor as f32))
        .delegate(delegate)
        .build();
    let navigator = ServoNavigator {
        webview: webview.clone(),
    };

    Tab {
        webview,
        navigator,
        navigation_state,
        url_input,
        title,
    }
}

struct RunningApp {
    window: Rc<Window>,
    servo: Servo,
    rendering_context: Rc<WindowRenderingContext>,
    webview_rendering_context: Rc<OffscreenRenderingContext>,
    tabs: RefCell<TabCollection<Tab>>,
    last_active_tab_id: Cell<Option<TabId>>,
    cursor_position: Cell<PhysicalPosition<f64>>,
    modifiers: Cell<ModifiersState>,
    egui: RefCell<EguiGlow>,
}

impl RunningApp {
    fn new(event_loop: &ActiveEventLoop, initial: &Initial) -> Result<Rc<Self>, Box<dyn Error>> {
        let display_handle = event_loop.display_handle()?;
        let window = Rc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_title("Miaou")
                    .with_inner_size(PhysicalSize::new(800_u32, 600_u32)),
            )?,
        );
        let window_size = window.inner_size();
        let scale_factor = window.scale_factor();
        let window_handle = window.window_handle()?;
        let rendering_context = Rc::new(
            WindowRenderingContext::new(display_handle, window_handle, window_size).map_err(
                |error| {
                    io::Error::other(format!(
                        "unable to create the Servo rendering context: {error:?}"
                    ))
                },
            )?,
        );
        rendering_context.make_current().map_err(|error| {
            io::Error::other(format!(
                "unable to make the Servo rendering context current: {error:?}"
            ))
        })?;

        let servo = ServoBuilder::default()
            .preferences(servo_preferences())
            .event_loop_waker(Box::new(initial.waker.clone()))
            .build();
        servo.setup_logging();

        let webview_rendering_context =
            Rc::new(rendering_context.offscreen_context(content_size(window_size, scale_factor)));
        let initial_tab = build_tab(
            &servo,
            webview_rendering_context.clone(),
            window.clone(),
            initial.url.clone(),
            scale_factor,
        );
        let egui = EguiGlow::new(
            event_loop,
            rendering_context.glow_gl_api(),
            None,
            Some(scale_factor as f32),
            true,
        );

        let app = Rc::new(Self {
            window,
            servo,
            rendering_context,
            webview_rendering_context,
            tabs: RefCell::new(TabCollection::new(initial_tab)),
            last_active_tab_id: Cell::new(None),
            cursor_position: Cell::new(PhysicalPosition::new(0.0, 0.0)),
            modifiers: Cell::new(ModifiersState::empty()),
            egui: RefCell::new(egui),
        });
        app.window.request_redraw();

        Ok(app)
    }

    fn active_webview(&self) -> Option<WebView> {
        self.tabs.borrow().active().map(|tab| tab.webview.clone())
    }

    fn content_geometry(&self) -> ContentGeometry {
        ContentGeometry::new(
            chrome_height_pixels(self.window.scale_factor()),
            self.webview_rendering_context.size(),
        )
    }

    fn notify_input(&self, webview: &WebView, event: InputEvent) {
        let _input_event_id = webview.notify_input_event(event);
    }

    fn route_input_event(&self, event: &WindowEvent, consumed: bool) -> bool {
        let Some(webview) = self.active_webview() else {
            return false;
        };

        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position.set(*position);
                if let Some(event) =
                    route_cursor_moved(consumed, *position, self.content_geometry())
                {
                    self.notify_input(&webview, event);
                    return true;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(event) = route_mouse_wheel(
                    consumed,
                    self.cursor_position.get(),
                    *delta,
                    self.modifiers.get(),
                    self.content_geometry(),
                ) {
                    self.notify_input(&webview, event);
                    return true;
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(event) = route_mouse_button(
                    consumed,
                    self.cursor_position.get(),
                    *state,
                    *button,
                    self.content_geometry(),
                ) {
                    webview.set_focused(true);
                    self.notify_input(&webview, event);
                    return true;
                }
                if consumed {
                    webview.set_focused(false);
                    return true;
                }
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                let input = KeyInput::from_event(event, self.modifiers.get());
                if let Some(event) = route_keyboard(&input, consumed, *is_synthetic) {
                    webview.set_focused(true);
                    self.notify_input(&webview, event);
                    return true;
                }
                if consumed {
                    webview.set_focused(false);
                    return true;
                }
            }
            WindowEvent::ModifiersChanged(state) => {
                self.modifiers.set(state.state());
            }
            WindowEvent::Focused(focused) => {
                webview.set_focused(*focused);
                return true;
            }
            _ => {}
        }

        false
    }

    fn create_blank_tab(&self) {
        let url = Url::parse("about:blank").expect("about:blank is a valid URL");
        let tab = build_tab(
            &self.servo,
            self.webview_rendering_context.clone(),
            self.window.clone(),
            url,
            self.window.scale_factor(),
        );
        tab.webview.hide();
        tab.webview.set_focused(false);

        if let Some(previous) = self.active_webview() {
            previous.hide();
            previous.set_focused(false);
        }

        let current = {
            let mut tabs = self.tabs.borrow_mut();
            tabs.push(tab);
            tabs.active().map(|tab| tab.webview.clone())
        };
        if let Some(webview) = current {
            webview.show();
            webview.set_focused(true);
        }

        self.servo.spin_event_loop();
        self.window.request_redraw();
    }

    fn activate_tab(&self, id: TabId) {
        let (previous, current) = {
            let mut tabs = self.tabs.borrow_mut();
            if tabs.active_id() == Some(id) {
                return;
            }

            let previous = tabs.active().map(|tab| tab.webview.clone());
            if !tabs.activate(id) {
                return;
            }
            let current = tabs.active().map(|tab| tab.webview.clone());
            (previous, current)
        };

        if let Some(webview) = previous {
            webview.hide();
            webview.set_focused(false);
        }
        if let Some(webview) = current {
            webview.show();
            webview.set_focused(true);
        }

        self.servo.spin_event_loop();
        self.window.request_redraw();
    }

    fn close_tab(&self, id: TabId) -> bool {
        let (outcome, previous, current, active_changed) = {
            let mut tabs = self.tabs.borrow_mut();
            let previous_id = tabs.active_id();
            let previous = tabs.active().map(|tab| tab.webview.clone());
            let Some(outcome) = tabs.close(id) else {
                return false;
            };
            let current_id = tabs.active_id();
            let current = tabs.active().map(|tab| tab.webview.clone());
            (outcome, previous, current, previous_id != current_id)
        };

        if active_changed {
            if let Some(webview) = previous {
                webview.hide();
                webview.set_focused(false);
            }
            if let Some(webview) = current {
                webview.show();
                webview.set_focused(true);
            }
        }

        self.servo.spin_event_loop();
        if matches!(outcome, CloseOutcome::WindowClosed) {
            return true;
        }

        self.window.request_redraw();
        false
    }

    fn close_active_tab(&self) -> bool {
        let active_id = self.tabs.borrow().active_id();
        match active_id {
            Some(id) => self.close_tab(id),
            None => true,
        }
    }

    fn redraw(&self, event_loop: &ActiveEventLoop) {
        if let Err(error) = self.rendering_context.make_current() {
            tracing::warn!(?error, "unable to make the rendering context current");
            return;
        }

        let mut egui = self.egui.borrow_mut();
        let mut intent = None;
        {
            let tabs = self.tabs.borrow();
            let Some(active_tab) = tabs.active() else {
                return;
            };
            let active_id = tabs.active_id();
            let scroll_active_into_view = self.last_active_tab_id.get() != active_id;
            self.last_active_tab_id.set(active_id);
            let mut url_input = active_tab.url_input.borrow_mut();
            let navigation_state = active_tab.navigation_state.borrow();

            egui.run(&self.window, |ui| {
                egui::Panel::top("tab_strip")
                    .exact_size(TAB_STRIP_HEIGHT_POINTS)
                    .show(ui, |ui| {
                        ui.style_mut().always_scroll_the_only_direction = true;
                        let available_width =
                            (ui.available_width() - TAB_STRIP_PLUS_RESERVE_POINTS).max(0.0);
                        let current_tab_width = tab_width(available_width, tabs.len());
                        ui.horizontal(|ui| {
                            egui::ScrollArea::horizontal()
                                .id_salt("tab_strip_scroll")
                                .max_width(available_width)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = TAB_LIST_SPACING_POINTS;
                                    ui.horizontal(|ui| {
                                        for (id, tab) in tabs.iter() {
                                            let active = Some(id) == active_id;
                                            let title_width = (current_tab_width
                                                - 2.0 * TAB_FRAME_PADDING_X_POINTS
                                                - TAB_ITEM_SPACING_POINTS
                                                - TAB_CLOSE_BUTTON_WIDTH_POINTS)
                                                .max(0.0);
                                            let visuals = ui.visuals();
                                            let (fill, text_color) = if active {
                                                (
                                                    visuals.selection.bg_fill,
                                                    visuals.selection.stroke.color,
                                                )
                                            } else {
                                                (
                                                    visuals.widgets.inactive.bg_fill,
                                                    visuals.widgets.inactive.fg_stroke.color,
                                                )
                                            };
                                            let close_hover_fill = visuals.widgets.hovered.bg_fill;
                                            let close_active_fill = visuals.widgets.active.bg_fill;
                                            ui.scope(|ui| {
                                                let visuals = ui.visuals_mut();
                                                for widget in [
                                                    &mut visuals.widgets.inactive,
                                                    &mut visuals.widgets.hovered,
                                                    &mut visuals.widgets.active,
                                                ] {
                                                    widget.bg_fill = fill;
                                                    widget.weak_bg_fill = fill;
                                                    widget.bg_stroke = egui::Stroke::NONE;
                                                    widget.fg_stroke.color = text_color;
                                                }
                                                ui.spacing_mut().item_spacing.x =
                                                    TAB_ITEM_SPACING_POINTS;
                                                egui::Frame::default()
                                                    .fill(fill)
                                                    .stroke(egui::Stroke::NONE)
                                                    .corner_radius(egui::CornerRadius::same(4))
                                                    .outer_margin(egui::Margin::symmetric(0, 0))
                                                    .inner_margin(egui::Margin::symmetric(
                                                        TAB_FRAME_PADDING_X_POINTS as i8,
                                                        2,
                                                    ))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            let title = tab.title.borrow();
                                                            let title_response = ui
                                                                .add_sized(
                                                                    [
                                                                        title_width,
                                                                        TAB_BUTTON_HEIGHT_POINTS,
                                                                    ],
                                                                    egui::Button::new(title.as_str())
                                                                        .selected(active)
                                                                        .truncate(),
                                                                )
                                                                .on_hover_text(title.as_str());
                                                            if active && scroll_active_into_view {
                                                                title_response.scroll_to_me(Some(
                                                                    egui::Align::Center,
                                                                ));
                                                            }
                                                            if title_response.clicked() {
                                                                intent = Some(
                                                                    AppIntent::ActivateTab(id),
                                                                );
                                                            }
                                                            ui.scope(|ui| {
                                                                let visuals = ui.visuals_mut();
                                                                visuals.widgets.hovered.bg_fill =
                                                                    close_hover_fill;
                                                                visuals
                                                                    .widgets
                                                                    .hovered
                                                                    .weak_bg_fill =
                                                                    close_hover_fill;
                                                                visuals.widgets.active.bg_fill =
                                                                    close_active_fill;
                                                                visuals
                                                                    .widgets
                                                                    .active
                                                                    .weak_bg_fill =
                                                                    close_active_fill;
                                                                if ui
                                                                    .add_sized(
                                                                        [
                                                                            TAB_CLOSE_BUTTON_WIDTH_POINTS,
                                                                            TAB_BUTTON_HEIGHT_POINTS,
                                                                        ],
                                                                        egui::Button::new("×"),
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    intent = Some(
                                                                        AppIntent::CloseTab(id),
                                                                    );
                                                                }
                                                            });
                                                        });
                                                    });
                                            });
                                        }
                                    });
                                });
                            if ui.button("+").clicked() {
                                intent = Some(AppIntent::NewTab);
                            }
                        });
                    });

                egui::Panel::top("navigation_bar")
                    .exact_size(NAVIGATION_BAR_HEIGHT_POINTS)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    active_tab.navigator.can_go_back(),
                                    egui::Button::new("Précédent"),
                                )
                                .clicked()
                            {
                                intent = Some(AppIntent::Back);
                            }
                            if ui
                                .add_enabled(
                                    active_tab.navigator.can_go_forward(),
                                    egui::Button::new("Suivant"),
                                )
                                .clicked()
                            {
                                intent = Some(AppIntent::Forward);
                            }
                            if let Some(error) = navigation_state.invalid_url_error() {
                                ui.colored_label(egui::Color32::RED, "URL invalide")
                                    .on_hover_text(error.to_string());
                            }

                            let url_response = ui.add(
                                egui::TextEdit::singleline(&mut *url_input)
                                    .hint_text("URL")
                                    .desired_width(f32::INFINITY),
                            );
                            if url_response.lost_focus()
                                && ui.input(|input| input.key_pressed(egui::Key::Enter))
                            {
                                intent = Some(AppIntent::SubmitUrl);
                            }
                        });
                    });
            });
        }

        if self.apply_intent(intent) {
            event_loop.exit();
            return;
        }

        if let Some(webview) = self.active_webview() {
            webview.paint();
        }
        self.rendering_context.prepare_for_rendering();

        let size = self.webview_rendering_context.size();
        let target_rect: Rect<i32> =
            Rect::from_size(Size2D::new(size.width as i32, size.height as i32));
        if let Some(render_to_parent) = self.webview_rendering_context.render_to_parent_callback() {
            let gl = self.rendering_context.glow_gl_api();
            render_to_parent(gl.as_ref(), target_rect);
        }

        egui.paint(&self.window);
        self.rendering_context.present();
    }

    fn apply_intent(&self, intent: Option<AppIntent>) -> bool {
        let navigation_started = match intent {
            Some(AppIntent::SubmitUrl) => {
                let tabs = self.tabs.borrow();
                let Some(tab) = tabs.active() else {
                    return false;
                };
                let input = tab.url_input.borrow().clone();
                let mut state = tab.navigation_state.borrow_mut();
                submit_url(&mut state, &tab.navigator, &input).is_ok()
            }
            Some(AppIntent::Back) => {
                let tabs = self.tabs.borrow();
                let Some(tab) = tabs.active() else {
                    return false;
                };
                navigate_back(&tab.navigator)
            }
            Some(AppIntent::Forward) => {
                let tabs = self.tabs.borrow();
                let Some(tab) = tabs.active() else {
                    return false;
                };
                navigate_forward(&tab.navigator)
            }
            Some(AppIntent::NewTab) => {
                self.create_blank_tab();
                return false;
            }
            Some(AppIntent::ActivateTab(id)) => {
                self.activate_tab(id);
                return false;
            }
            Some(AppIntent::CloseTab(id)) => return self.close_tab(id),
            None => false,
        };

        if navigation_started {
            self.servo.spin_event_loop();
        }
        if intent.is_some() {
            self.window.request_redraw();
        }
        false
    }

    fn resize(&self, size: PhysicalSize<u32>, scale_factor: f64) {
        self.rendering_context
            .resize(PhysicalSize::new(size.width.max(1), size.height.max(1)));

        {
            let tabs = self.tabs.borrow();
            for (_, tab) in tabs.iter() {
                tab.webview
                    .set_hidpi_scale_factor(Scale::new(scale_factor as f32));
                tab.webview.resize(content_size(size, scale_factor));
            }
        }

        self.servo.spin_event_loop();
        self.window.request_redraw();
    }
}

fn page_title(title: Option<String>, url: &str) -> String {
    title.unwrap_or_else(|| url.to_owned())
}

struct FrameDelegate {
    window: Rc<Window>,
    navigation_state: Rc<RefCell<NavigationState>>,
    url_input: Rc<RefCell<String>>,
    title: Rc<RefCell<String>>,
}

impl FrameDelegate {
    fn sync_url(&self, url: Url) {
        let url = NavigationUrl::from(url);
        *self.url_input.borrow_mut() = url.to_string();
        self.navigation_state.borrow_mut().url_changed(url);
    }
}

impl WebViewDelegate for FrameDelegate {
    fn notify_new_frame_ready(&self, _webview: WebView) {
        self.window.request_redraw();
    }

    fn notify_url_changed(&self, _webview: WebView, url: Url) {
        self.sync_url(url);
        self.window.request_redraw();
    }

    fn notify_history_changed(&self, _webview: WebView, entries: Vec<Url>, current: usize) {
        if let Some(url) = entries.get(current).cloned() {
            self.sync_url(url);
        }
        self.window.request_redraw();
    }

    fn notify_page_title_changed(&self, _webview: WebView, title: Option<String>) {
        let url = self.url_input.borrow().clone();
        *self.title.borrow_mut() = page_title(title, &url);
        self.window.request_redraw();
    }
}

impl ApplicationHandler<WakeEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let initial = match self {
            Self::Initial(initial) => initial.clone(),
            _ => return,
        };

        match RunningApp::new(event_loop, &initial) {
            Ok(app) => *self = Self::Running(app),
            Err(error) => {
                *self = Self::Failed(format!("unable to initialize Servo: {error}"));
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: WakeEvent) {
        if let Self::Running(app) = self {
            app.servo.spin_event_loop();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let app = match self {
            Self::Running(app) => app.clone(),
            _ => return,
        };

        if let WindowEvent::KeyboardInput { event, .. } = &event
            && let Some(command) =
                global_command(&event.logical_key, app.modifiers.get(), event.state)
        {
            match command {
                GlobalCommand::NewTab => app.create_blank_tab(),
                GlobalCommand::CloseTab => {
                    if app.close_active_tab() {
                        event_loop.exit();
                    }
                }
            }
            return;
        }

        app.servo.spin_event_loop();

        let response = app.egui.borrow_mut().on_window_event(&app.window, &event);
        if response.repaint {
            app.window.request_redraw();
        }
        if app.route_input_event(&event, response.consumed) {
            app.servo.spin_event_loop();
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => app.redraw(event_loop),
            WindowEvent::Resized(size) => app.resize(size, app.window.scale_factor()),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                app.resize(app.window.inner_size(), scale_factor);
            }
            _ => {}
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        let Self::Running(app) = self else {
            return;
        };

        if let Err(error) = app.rendering_context.make_current() {
            tracing::warn!(
                ?error,
                "unable to prepare the rendering context for shutdown"
            );
            return;
        }
        app.egui.borrow_mut().destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        chrome_height_pixels, content_size, navigation_bar_height_pixels, page_title,
        servo_preferences, tab_width,
    };
    use servo::Preferences;
    use winit::dpi::PhysicalSize;

    #[test]
    fn enables_intersection_observer_from_the_default_preferences() {
        let defaults = Preferences::default();
        assert!(!defaults.dom_intersection_observer_enabled);

        let preferences = servo_preferences();

        assert!(preferences.dom_intersection_observer_enabled);
    }

    #[test]
    fn converts_the_navigation_bar_height_to_physical_pixels() {
        assert_eq!(navigation_bar_height_pixels(1.0), 44);
        assert_eq!(navigation_bar_height_pixels(2.0), 88);
        assert_eq!(navigation_bar_height_pixels(1.25), 55);
    }

    #[test]
    fn combines_the_tab_strip_and_navigation_bar_heights() {
        assert_eq!(chrome_height_pixels(1.0), 84);
        assert_eq!(chrome_height_pixels(2.0), 168);
        assert_eq!(chrome_height_pixels(1.25), 105);
    }

    #[test]
    fn excludes_the_chrome_from_the_servo_content_area() {
        assert_eq!(
            content_size(PhysicalSize::new(800, 600), 1.0),
            PhysicalSize::new(800, 516)
        );
        assert_eq!(
            content_size(PhysicalSize::new(800, 600), 2.0),
            PhysicalSize::new(800, 432)
        );
    }

    #[test]
    fn uses_the_url_when_the_page_title_is_missing() {
        assert_eq!(page_title(None, "about:blank"), "about:blank");
        assert_eq!(page_title(Some("Miaou".to_owned()), "about:blank"), "Miaou");
    }

    #[test]
    fn shrinks_tabs_to_fit_before_scrolling_is_required() {
        assert_eq!(tab_width(1_000.0, 4), 240.0);
        assert_eq!(tab_width(1_032.0, 5), 200.0);
        assert_eq!(tab_width(1_032.0, 5) * 5.0, 1_000.0);
    }

    #[test]
    fn keeps_a_compact_minimum_width_when_tabs_must_scroll() {
        assert_eq!(tab_width(432.0, 5), 80.0);
        assert_eq!(tab_width(300.0, 5), 80.0);
        assert_eq!(tab_width(800.0, 0), 0.0);
    }

    #[test]
    fn keeps_the_servo_content_area_non_empty_for_a_tiny_window() {
        assert_eq!(
            content_size(PhysicalSize::new(0, 40), 2.0),
            PhysicalSize::new(1, 1)
        );
    }
}
