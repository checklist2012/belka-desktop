//! Normalize command shortcuts by physical key, not by the active layout.
//! Ordinary text, IME input and AltGr are passed through unchanged.
use iced::{
    advanced::{layout::{self, Layout}, mouse, overlay, renderer,
        widget::{self, Tree}, Clipboard, Shell, Widget},
    event::{self, Event}, keyboard::{self, key::{Code, Physical}, Key, Modifiers},
    Element, Length, Rectangle, Renderer, Size, Theme, Vector,
};
use crate::state::Ui;

pub fn wrap(content: Element<'_, Ui>) -> Element<'_, Ui> {
    Element::new(Shortcuts { content })
}

struct Shortcuts<'a> { content: Element<'a, Ui> }

#[derive(Default)]
struct State { pressed: Vec<(Key, Key)> }

fn shortcut(physical: Physical, modifiers: Modifiers) -> Option<Key> {
    if modifiers.alt() || !(modifiers.command() || (cfg!(target_os = "macos") && modifiers.control())) {
        return None;
    }
    let letter = match physical {
        Physical::Code(Code::KeyA) => "a",
        Physical::Code(Code::KeyC) => "c",
        Physical::Code(Code::KeyV) => "v",
        Physical::Code(Code::KeyX) => "x",
        Physical::Code(Code::KeyZ) => "z",
        Physical::Code(Code::KeyY) => "y",
        _ => return None,
    };
    Some(Key::Character(letter.into()))
}

impl Widget<Ui, Theme, Renderer> for Shortcuts<'_> {
    fn tag(&self) -> widget::tree::Tag { widget::tree::Tag::of::<State>() }
    fn state(&self) -> widget::tree::State { widget::tree::State::new(State::default()) }
    fn children(&self) -> Vec<Tree> { vec![Tree::new(&self.content)] }
    fn diff(&self, tree: &mut Tree) { tree.diff_children(&[self.content.as_widget()]); }
    fn size(&self) -> Size<Length> { self.content.as_widget().size() }
    fn size_hint(&self) -> Size<Length> { self.content.as_widget().size_hint() }
    fn layout(&self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget().layout(&mut tree.children[0], renderer, limits)
    }
    fn operate(&self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn widget::Operation) {
        self.content.as_widget().operate(&mut tree.children[0], layout, renderer, operation);
    }
    fn on_event(&mut self, tree: &mut Tree, mut event: Event, layout: Layout<'_>, cursor: mouse::Cursor,
        renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Ui>, viewport: &Rectangle) -> event::Status {
        let state = tree.state.downcast_mut::<State>();
        let mut synthetic_modifiers = None;
        match &mut event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, modified_key, physical_key, modifiers, text, .. }) => {
                if let Some(normalized) = shortcut(*physical_key, *modifiers) {
                    if !state.pressed.iter().any(|(old, _)| old == &*key) {
                        state.pressed.push((key.clone(), normalized.clone()));
                    }
                    *key = normalized.clone();
                    *modified_key = normalized;
                    *text = None;
                    if cfg!(target_os = "macos") && !modifiers.command() {
                        synthetic_modifiers = Some(*modifiers);
                        modifiers.insert(Modifiers::LOGO);
                    }
                }
            }
            Event::Keyboard(keyboard::Event::KeyReleased { key, .. }) => {
                if let Some(index) = state.pressed.iter().position(|(old, _)| old == &*key) {
                    *key = state.pressed.remove(index).1;
                }
            }
            Event::Window(iced::window::Event::Unfocused) => state.pressed.clear(),
            _ => {}
        }
        let child = self.content.as_widget_mut();
        let child_state = &mut tree.children[0];
        if let Some(original) = synthetic_modifiers {
            let _ = child.on_event(child_state, Event::Keyboard(keyboard::Event::ModifiersChanged(original | Modifiers::LOGO)),
                layout, cursor, renderer, clipboard, shell, viewport);
        }
        let result = child.on_event(child_state, event, layout, cursor, renderer, clipboard, shell, viewport);
        if let Some(original) = synthetic_modifiers {
            let _ = child.on_event(child_state, Event::Keyboard(keyboard::Event::ModifiersChanged(original)),
                layout, cursor, renderer, clipboard, shell, viewport);
        }
        result
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style,
        layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'_>, renderer: &Renderer,
        translation: Vector) -> Option<overlay::Element<'b, Ui, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physical_shortcuts_ignore_layout_but_not_altgr() {
        for (code, letter) in [(Code::KeyC, "c"), (Code::KeyV, "v"), (Code::KeyX, "x"), (Code::KeyA, "a")] {
            assert_eq!(shortcut(Physical::Code(code), Modifiers::COMMAND), Some(Key::Character(letter.into())));
            assert_eq!(shortcut(Physical::Code(code), Modifiers::empty()), None);
            assert_eq!(shortcut(Physical::Code(code), Modifiers::CTRL | Modifiers::ALT), None);
        }
    }
}
