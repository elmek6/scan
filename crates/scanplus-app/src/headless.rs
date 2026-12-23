//! Window-free drawing for tests: a view is laid out and drawn with iced's software renderer
//! into a PNG file, to be looked at. No window opens and the screen is never touched.

use std::path::PathBuf;

use iced::advanced::graphics::Viewport;
use iced::advanced::{mouse, renderer};
use iced::{Element, Pixels, Rectangle, Size};
use iced_runtime::user_interface::{Cache, UserInterface};

use crate::action::Action;
use crate::window::{Message, PaneEvent};
use crate::{app::App, desk, events, look, store::Store};

/// The program with the demo scanner; `group`: one full scan of the bed is there already.
pub fn app(group: bool) -> App {
    let mut app = App::new(true, Store::in_memory());
    if group {
        desk::demo_group(&mut app.window, &app.state);
    }
    app
}

/// Does `messages` one after the other.
pub fn tell(app: &mut App, messages: impl IntoIterator<Item = Message>) {
    for message in messages {
        events::handle(&mut app.window, &app.state, message);
    }
}

/// Draws the whole window into `<temp>/scanplus-pictures/<name>.png` (`SCANPLUS_PICTURES`
/// overrides the folder). What the widgets say of their size is told to the window first.
pub fn shoot(app: &mut App, name: &str) -> PathBuf {
    shoot_scaled(app, name, 1.0)
}

/// [`shoot`] as a screen scaled by `scale` (1.25 is Windows' 125 %) shows it.
pub fn shoot_scaled(app: &mut App, name: &str, scale: f32) -> PathBuf {
    app.window.scale_factor = scale;
    let size = Size::new(app.window.width, app.window.height);
    let told = draw(app.view(), size, scale, None);
    tell(app, told);
    let folder = std::env::var_os("SCANPLUS_PICTURES").map_or_else(
        || std::env::temp_dir().join("scanplus-pictures"),
        PathBuf::from,
    );
    std::fs::create_dir_all(&folder).expect("the folder of the pictures");
    let path = folder.join(format!("{name}.png"));
    draw(app.view(), size, scale, Some(&path));
    path
}

/// Gives the window these mouse events one after the other, each with the mouse at its place,
/// and does what the widgets answer: no real mouse is touched.
pub fn mouse_does(app: &mut App, steps: &[(iced::Point, mouse::Event)]) {
    let size = Size::new(app.window.width, app.window.height);
    let tiny = iced_tiny_skia::Renderer::new(look::FONT, Pixels(look::TEXT));
    let mut renderer: iced::Renderer = iced_renderer::fallback::Renderer::Secondary(tiny);
    let mut cache = Cache::new();
    for (at, event) in steps {
        let mut told = Vec::new();
        let mut interface = UserInterface::build(app.view(), size, cache, &mut renderer);
        let _ = interface.update(
            &[iced::Event::Mouse(*event)],
            mouse::Cursor::Available(*at),
            &mut renderer,
            &mut iced::advanced::clipboard::Null,
            &mut told,
        );
        cache = interface.into_cache();
        tell(app, told);
    }
}

fn draw(
    view: Element<'_, Message>,
    size: Size,
    scale: f32,
    path: Option<&PathBuf>,
) -> Vec<Message> {
    let theme = look::theme();
    let tiny = iced_tiny_skia::Renderer::new(look::FONT, Pixels(look::TEXT));
    let mut renderer: iced::Renderer = iced_renderer::fallback::Renderer::Secondary(tiny);
    let mut interface = UserInterface::build(view, size, Cache::new(), &mut renderer);
    // buttons learn their status from the first redraw; without it they look disabled
    let redraw = iced::Event::Window(iced::window::Event::RedrawRequested(
        iced::time::Instant::now(),
    ));
    let mut messages = Vec::new();
    let _ = interface.update(
        &[redraw],
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced::advanced::clipboard::Null,
        &mut messages,
    );
    let Some(path) = path else {
        return messages;
    };
    let style = renderer::Style {
        text_color: look::INK,
    };
    interface.draw(&mut renderer, &theme, &style, mouse::Cursor::Unavailable);
    let (w, h) = (
        (size.width * scale).round() as u32,
        (size.height * scale).round() as u32,
    );
    let viewport = Viewport::with_physical_size(Size::new(w, h), scale);
    let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("a picture of the window's size");
    let mut mask = tiny_skia::Mask::new(w, h).expect("a mask of the window's size");
    let iced_renderer::fallback::Renderer::Secondary(tiny) = &mut renderer else {
        panic!("the software renderer");
    };
    tiny.draw(
        &mut pixmap.as_mut(),
        &mut mask,
        &viewport,
        &[Rectangle::with_size(size)],
        look::WINDOW,
    );
    // the renderer writes blue first; the ground is opaque
    let mut rgba = pixmap.data().to_vec();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("a file to write"));
    let mut encoder = png::Encoder::new(file, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("the header");
    writer.write_image_data(&rgba).expect("the pixels");
    messages
}

#[test]
fn the_window_can_be_drawn() {
    shoot(&mut app(false), "window_empty");
    shoot(&mut app(true), "window_group");
}

/// The room a 1920 x 1080 screen leaves the window at 125 % and 150 %.
#[test]
fn the_window_can_be_drawn_on_scaled_screens() {
    for (percent, w, h) in [(125, 1300.0, 792.0), (150, 1264.0, 660.0)] {
        let scale = percent as f32 / 100.0;
        let mut a = app(true);
        tell(&mut a, [Message::Sized(w, h)]);
        shoot_scaled(&mut a, &format!("scaled_{percent}_group"), scale);
        let wheel = PaneEvent::Wheel(4.0, 300.0, 200.0);
        tell(&mut a, [Message::Pane(wheel)]);
        a.window.pane.show_rulers = true;
        tell(&mut a, [Message::BarPressed(0)]);
        shoot_scaled(&mut a, &format!("scaled_{percent}_menu"), scale);
        tell(&mut a, [Message::Command(Action::Print)]);
        shoot_scaled(&mut a, &format!("scaled_{percent}_print"), scale);
    }
}
