//! The iced program: one window that draws [`MainWindow`], feeds what the person does to
//! `events`, and listens for keys, the mouse and work done beside it (`later`).

use iced::widget::{Space, column, container, mouse_area, row, scrollable, stack};
use iced::{Element, Length, Size, Subscription, Task, event, keyboard, mouse};

use crate::desk::{self, SharedState};
use crate::events::{self, SPLITTER};
use crate::store::Store;
use crate::window::{MainWindow, Message, PaneEvent, Splitter};
use crate::{
    cardview, escape, icons, later, look, paneview, popups, printview, saveview, sideview,
};

/// The box of the number question.
pub const NUMBER_ID: iced::widget::Id = iced::widget::Id::new("number");
/// The list of cards.
pub const CARDS_ID: iced::widget::Id = iced::widget::Id::new("cards");

/// The window and its session.
pub struct App {
    /// What is shown.
    pub window: MainWindow,
    /// What it is about.
    pub state: SharedState,
}

impl App {
    /// The program as it starts.
    pub fn new(demo_only: bool, store: Store) -> Self {
        let (window, state) = desk::open(demo_only, store);
        Self { window, state }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        events::handle(&mut self.window, &self.state, message);
        if self.window.quit {
            return iced::exit();
        }
        if std::mem::take(&mut self.window.focus_number) {
            return Task::batch([
                iced::widget::operation::focus(NUMBER_ID),
                iced::widget::operation::select_all(NUMBER_ID),
            ]);
        }
        let by = std::mem::take(&mut self.window.cards_scroll_by);
        if by != 0.0 {
            let by = scrollable::AbsoluteOffset { x: 0.0, y: by };
            return iced::widget::operation::scroll_by(CARDS_ID, by);
        }
        Task::none()
    }

    /// Everything the window shows.
    pub fn view(&self) -> Element<'_, Message> {
        let window = &self.window;
        let columns = row![
            container(sideview::view(window)).width(window.left_width),
            splitter(Splitter::Left),
            container(paneview::view(window)).width(Length::Fill),
            splitter(Splitter::Right),
            container(cardview::view(window)).width(window.right_width),
        ];
        let page = column![
            popups::bar(window),
            container(columns).height(Length::Fill),
            popups::status(window),
        ];
        let mut layers = stack![container(page).style(look::ground(look::WINDOW))];
        if window.print_visible {
            layers = layers.push(printview::view(window));
        }
        if window.printing {
            layers = layers.push(popups::printing(window));
        }
        if window.settings_visible {
            layers = layers.push(saveview::settings(window));
        }
        if window.number_visible {
            layers = layers.push(saveview::number(window));
        }
        if let Some(menu) = popups::layer(window) {
            layers = layers.push(menu);
        }
        layers.into()
    }

    fn subscription(&self) -> Subscription<Message> {
        let window = &self.window;
        let mut all = vec![
            event::listen_with(|event, status, _| match event {
                iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    events::note_mouse(position.x, position.y);
                    None
                }
                iced::Event::Keyboard(keyboard::Event::ModifiersChanged(held)) => {
                    Some(Message::Modifiers(held))
                }
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::Escape),
                    ..
                }) if escape::taken() => None,
                iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                    if status == event::Status::Ignored
                        || key == keyboard::Key::Named(keyboard::key::Named::Escape) =>
                {
                    Some(Message::Key(key, modifiers))
                }
                _ => None,
            }),
            iced::window::resize_events().map(|(_, size)| Message::Sized(size.width, size.height)),
            iced::window::events().filter_map(|(_, event)| match event {
                iced::window::Event::Rescaled(factor) => Some(Message::Rescaled(factor)),
                _ => None,
            }),
            iced::window::close_requests().map(|_| Message::CloseRequested),
            Subscription::run(later::bell).map(|()| Message::Wake),
        ];
        if window.drag.is_some() {
            all.push(event::listen_with(|event, _, _| match event {
                iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    Some(Message::MouseMoved(position.x, position.y))
                }
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::MouseReleased)
                }
                _ => None,
            }));
        }
        if window.has_image && window.show_crop && !window.save_visible && !window.covered() {
            all.push(Subscription::run(later::ticks).map(|()| Message::Ants));
        }
        Subscription::batch(all)
    }
}

/// The bar between two columns.
fn splitter<'a>(which: Splitter) -> Element<'a, Message> {
    mouse_area(container(Space::new()).width(SPLITTER).height(Length::Fill))
        .interaction(mouse::Interaction::ResizingHorizontally)
        .on_press(Message::SplitterPressed(which))
        .into()
}

/// Opens the main window and runs until it is closed. `demo_only` is `--demo` on the command
/// line.
///
/// # Errors
/// When the window cannot be made.
pub fn run(demo_only: bool) -> iced::Result {
    desk::log_line(&format!("Scan+ baslatiliyor (--demo: {demo_only})"));
    let start = move || {
        let app = App::new(demo_only, Store::open());
        let latest = iced::window::latest;
        let opened = latest()
            .and_then(iced::window::scale_factor)
            .map(Message::Opened);
        let size = latest()
            .and_then(iced::window::size)
            .map(|size| Message::Sized(size.width, size.height));
        (app, Task::batch([opened, size]))
    };
    iced::application(start, App::update, App::view)
        .title(|_: &App| desk::WINDOW_TITLE.to_owned())
        .theme(|_: &App| look::theme())
        .subscription(App::subscription)
        .settings(iced::Settings {
            default_font: look::FONT,
            default_text_size: look::TEXT.into(),
            // the arrow heads and slanted lines of the drawings
            antialiasing: true,
            ..iced::Settings::default()
        })
        .window(iced::window::Settings {
            size: Size::new(1300.0, 820.0),
            min_size: Some(Size::new(900.0, 560.0)),
            icon: icons::program(),
            // closing asks about scans that are not saved first
            exit_on_close_request: false,
            ..iced::window::Settings::default()
        })
        .run()
}

/// The size the middle view reports, as a message.
pub fn pane_size(size: Size) -> Message {
    Message::Pane(PaneEvent::Resized(size.width, size.height))
}
