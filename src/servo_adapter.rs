use crate::application::{
    NavigationPort, NavigationState, go_back as navigate_back, go_forward as navigate_forward,
    submit_url,
};
use crate::domain::{LocalDocument, NavigationUrl};
use crate::input_adapter::{
    ContentGeometry, KeyInput, route_cursor_moved, route_keyboard, route_mouse_button,
};
use egui_glow::winit::EguiGlow;
use euclid::Scale;
use euclid::default::{Rect, Size2D};
use servo::{
    EventLoopWaker, InputEvent, OffscreenRenderingContext, RenderingContext, Servo, ServoBuilder,
    WebView, WebViewBuilder, WebViewDelegate, WindowRenderingContext,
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

const NAVIGATION_BAR_HEIGHT_POINTS: f32 = 44.0;

fn navigation_bar_height_pixels(scale_factor: f64) -> u32 {
    (f64::from(NAVIGATION_BAR_HEIGHT_POINTS) * scale_factor).ceil() as u32
}

fn content_size(window_size: PhysicalSize<u32>, scale_factor: f64) -> PhysicalSize<u32> {
    PhysicalSize::new(
        window_size.width.max(1),
        window_size
            .height
            .saturating_sub(navigation_bar_height_pixels(scale_factor))
            .max(1),
    )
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
enum NavigationIntent {
    SubmitUrl,
    Back,
    Forward,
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

struct RunningApp {
    window: Rc<Window>,
    servo: Servo,
    rendering_context: Rc<WindowRenderingContext>,
    webview_rendering_context: Rc<OffscreenRenderingContext>,
    webview: WebView,
    navigator: ServoNavigator,
    navigation_state: Rc<RefCell<NavigationState>>,
    url_input: Rc<RefCell<String>>,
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
            .event_loop_waker(Box::new(initial.waker.clone()))
            .build();
        servo.setup_logging();

        let webview_rendering_context =
            Rc::new(rendering_context.offscreen_context(content_size(window_size, scale_factor)));
        let navigation_state = Rc::new(RefCell::new(NavigationState::new(
            initial.url.clone().into(),
        )));
        let url_input = Rc::new(RefCell::new(initial.url.to_string()));
        let delegate = Rc::new(FrameDelegate {
            window: window.clone(),
            navigation_state: navigation_state.clone(),
            url_input: url_input.clone(),
        });
        let webview = WebViewBuilder::new(&servo, webview_rendering_context.clone())
            .url(initial.url.clone())
            .hidpi_scale_factor(Scale::new(scale_factor as f32))
            .delegate(delegate)
            .build();
        let navigator = ServoNavigator {
            webview: webview.clone(),
        };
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
            webview,
            navigator,
            navigation_state,
            url_input,
            cursor_position: Cell::new(PhysicalPosition::new(0.0, 0.0)),
            modifiers: Cell::new(ModifiersState::empty()),
            egui: RefCell::new(egui),
        });
        app.window.request_redraw();

        Ok(app)
    }

    fn content_geometry(&self) -> ContentGeometry {
        ContentGeometry::new(
            navigation_bar_height_pixels(self.window.scale_factor()),
            self.webview_rendering_context.size(),
        )
    }

    fn notify_input(&self, event: InputEvent) {
        let _input_event_id = self.webview.notify_input_event(event);
    }

    fn route_input_event(&self, event: &WindowEvent, consumed: bool) -> bool {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position.set(*position);
                if let Some(event) =
                    route_cursor_moved(consumed, *position, self.content_geometry())
                {
                    self.notify_input(event);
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
                    self.webview.set_focused(true);
                    self.notify_input(event);
                    return true;
                }
                if consumed {
                    self.webview.set_focused(false);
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
                    self.webview.set_focused(true);
                    self.notify_input(event);
                    return true;
                }
                if consumed {
                    self.webview.set_focused(false);
                    return true;
                }
            }
            WindowEvent::ModifiersChanged(state) => {
                self.modifiers.set(state.state());
            }
            WindowEvent::Focused(focused) => {
                self.webview.set_focused(*focused);
                return true;
            }
            _ => {}
        }

        false
    }

    fn redraw(&self) {
        if let Err(error) = self.rendering_context.make_current() {
            tracing::warn!(?error, "unable to make the rendering context current");
            return;
        }

        let mut egui = self.egui.borrow_mut();
        let mut intent = None;
        {
            let mut url_input = self.url_input.borrow_mut();
            let navigation_state = self.navigation_state.borrow();
            egui.run(&self.window, |ui| {
                egui::Panel::top("navigation_bar")
                    .exact_size(NAVIGATION_BAR_HEIGHT_POINTS)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    self.navigator.can_go_back(),
                                    egui::Button::new("Précédent"),
                                )
                                .clicked()
                            {
                                intent = Some(NavigationIntent::Back);
                            }
                            if ui
                                .add_enabled(
                                    self.navigator.can_go_forward(),
                                    egui::Button::new("Suivant"),
                                )
                                .clicked()
                            {
                                intent = Some(NavigationIntent::Forward);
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
                                intent = Some(NavigationIntent::SubmitUrl);
                            }
                        });
                    });
            });
        }
        self.apply_navigation_intent(intent);

        self.webview.paint();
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

    fn apply_navigation_intent(&self, intent: Option<NavigationIntent>) {
        let navigation_started = match intent {
            Some(NavigationIntent::SubmitUrl) => {
                let input = self.url_input.borrow().clone();
                let mut state = self.navigation_state.borrow_mut();
                submit_url(&mut state, &self.navigator, &input).is_ok()
            }
            Some(NavigationIntent::Back) => navigate_back(&self.navigator),
            Some(NavigationIntent::Forward) => navigate_forward(&self.navigator),
            None => false,
        };

        if navigation_started {
            self.servo.spin_event_loop();
        }
        if intent.is_some() {
            self.window.request_redraw();
        }
    }

    fn resize(&self, size: PhysicalSize<u32>, scale_factor: f64) {
        self.rendering_context
            .resize(PhysicalSize::new(size.width.max(1), size.height.max(1)));

        self.webview
            .set_hidpi_scale_factor(Scale::new(scale_factor as f32));
        self.webview.resize(content_size(size, scale_factor));
        self.window.request_redraw();
    }
}

struct FrameDelegate {
    window: Rc<Window>,
    navigation_state: Rc<RefCell<NavigationState>>,
    url_input: Rc<RefCell<String>>,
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
            WindowEvent::RedrawRequested => app.redraw(),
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
    use super::{content_size, navigation_bar_height_pixels};
    use winit::dpi::PhysicalSize;

    #[test]
    fn converts_the_navigation_bar_height_to_physical_pixels() {
        assert_eq!(navigation_bar_height_pixels(1.0), 44);
        assert_eq!(navigation_bar_height_pixels(2.0), 88);
        assert_eq!(navigation_bar_height_pixels(1.25), 55);
    }

    #[test]
    fn excludes_the_navigation_bar_from_the_servo_content_area() {
        assert_eq!(
            content_size(PhysicalSize::new(800, 600), 1.0),
            PhysicalSize::new(800, 556)
        );
        assert_eq!(
            content_size(PhysicalSize::new(800, 600), 2.0),
            PhysicalSize::new(800, 512)
        );
    }

    #[test]
    fn keeps_the_servo_content_area_non_empty_for_a_tiny_window() {
        assert_eq!(
            content_size(PhysicalSize::new(0, 40), 2.0),
            PhysicalSize::new(1, 1)
        );
    }
}
