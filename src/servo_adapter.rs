use crate::domain::LocalDocument;
use euclid::Scale;
use servo::{
    EventLoopWaker, RenderingContext, Servo, ServoBuilder, WebView, WebViewBuilder,
    WebViewDelegate, WindowRenderingContext,
};
use std::cell::RefCell;
use std::error::Error;
use std::io;
use std::path::Path;
use std::rc::Rc;
use url::Url;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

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

struct RunningApp {
    window: Rc<Window>,
    servo: Servo,
    rendering_context: Rc<WindowRenderingContext>,
    webview: RefCell<Option<WebView>>,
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
        let window_handle = window.window_handle()?;
        let rendering_context = Rc::new(
            WindowRenderingContext::new(display_handle, window_handle, window.inner_size())
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to create the Servo rendering context: {error:?}"
                    ))
                })?,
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

        let app = Rc::new(Self {
            window,
            servo,
            rendering_context,
            webview: RefCell::new(None),
        });
        let delegate = Rc::new(FrameDelegate {
            window: app.window.clone(),
        });
        let webview = WebViewBuilder::new(&app.servo, app.rendering_context.clone())
            .url(initial.url.clone())
            .hidpi_scale_factor(Scale::new(app.window.scale_factor() as f32))
            .delegate(delegate)
            .build();

        *app.webview.borrow_mut() = Some(webview);
        app.window.request_redraw();

        Ok(app)
    }

    fn webview(&self) -> Option<WebView> {
        self.webview.borrow().clone()
    }
}

struct FrameDelegate {
    window: Rc<Window>,
}

impl WebViewDelegate for FrameDelegate {
    fn notify_new_frame_ready(&self, _webview: WebView) {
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

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                if let Some(webview) = app.webview() {
                    webview.paint();
                }
                app.rendering_context.present();
            }
            WindowEvent::Resized(size) => {
                if let Some(webview) = app.webview() {
                    webview.resize(size);
                }
                app.window.request_redraw();
            }
            _ => {}
        }
    }
}
