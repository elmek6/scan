//! A drop-down list that Escape closes (iced's own closes only by a click).

use std::sync::atomic::{AtomicBool, Ordering};

use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Layout, Shell, layout, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, keyboard, mouse};

use crate::window::Message;

/// The Escape just pressed closed a list: the window must not take it as well.
static TAKEN: AtomicBool = AtomicBool::new(false);

/// Whether a list took the Escape just pressed (asked once per press).
pub fn taken() -> bool {
    TAKEN.swap(false, Ordering::Relaxed)
}

/// Around a drop-down list: Escape closes it while it is open.
pub struct Closable<'a>(pub Element<'a, Message>);

impl Widget<Message, Theme, Renderer> for Closable<'_> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.0)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.0));
    }

    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let Some(tree) = tree.children.first_mut() else {
            return layout::Node::new(limits.max());
        };
        self.0.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(tree) = tree.children.first_mut() {
            let list = self.0.as_widget_mut();
            list.operate(tree, layout, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let Some(tree) = tree.children.first_mut() else {
            return;
        };
        let list = self.0.as_widget_mut();
        list.update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        let escape = matches!(
            event,
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            })
        );
        if escape && !shell.is_event_captured() {
            // a press away from the list: an open one closes and captures it, a closed one
            // does nothing
            list.update(
                tree,
                &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                layout,
                mouse::Cursor::Unavailable,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if shell.is_event_captured() {
                TAKEN.store(true, Ordering::Relaxed);
                shell.request_redraw();
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let list = self.0.as_widget();
        tree.children.first().map_or_else(Default::default, |tree| {
            list.mouse_interaction(tree, layout, cursor, viewport, renderer)
        })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let Some(tree) = tree.children.first() {
            let list = self.0.as_widget();
            list.draw(tree, renderer, theme, style, layout, cursor, viewport);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let tree = tree.children.first_mut()?;
        let list = self.0.as_widget_mut();
        list.overlay(tree, layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use iced::advanced::clipboard;
    use iced::event::Status;
    use iced::{Pixels, Point};
    use iced_runtime::user_interface::{Cache, UserInterface};

    use super::*;
    use crate::{look, widgets};

    #[test]
    fn escape_closes_an_open_list_and_only_that() {
        let items = ["Color".to_owned(), "Gray".to_owned()];
        let view = widgets::combo(&items, 0, 100.0, true, Message::Mode);
        let tiny = iced_tiny_skia::Renderer::new(look::FONT, Pixels(look::TEXT));
        let mut renderer: Renderer = iced_renderer::fallback::Renderer::Secondary(tiny);
        let room = Size::new(200.0, 200.0);
        let mut ui = UserInterface::build(view, room, Cache::new(), &mut renderer);
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let key = keyboard::Key::Named(keyboard::key::Named::Escape);
        let escape = Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Escape),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::default(),
            text: None,
            repeat: false,
        });
        let mut send = |event: &Event| {
            let at = mouse::Cursor::Available(Point::new(20.0, 10.0));
            let mut told = Vec::new();
            let events = std::slice::from_ref(event);
            let (_, status) = ui.update(events, at, &mut renderer, &mut clipboard::Null, &mut told);
            assert!(told.is_empty());
            status[0] == Status::Captured
        };
        assert!(!send(&escape) && !taken());
        assert!(send(&press));
        assert!(send(&escape) && taken());
        // closed: the next Escape is the window's
        assert!(!send(&escape) && !taken());
    }
}
