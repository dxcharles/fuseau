//! Draws a grid of ray-traced watches in a few shared layers.
//!
//! A ray-traced watch is three things in order: the shader's case and dial
//! ground, the canvas, and the shader's crystal. Stacked per watch, each
//! canvas and crystal is a layer of its own, and every layer with a canvas
//! costs the GPU renderer three render passes and a multisampled clear.
//!
//! [`grid`] instead draws its content once per pass, so that all grounds
//! share a layer, then all canvases, then all crystals. Whatever lies over
//! the watches is drawn last. [`face`] and [`only`] pick the pass each part
//! of the content belongs to. Outside a grid they draw as a stack would.

use std::cell::Cell;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget, mouse, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

/// Everything that is not part of a watch face, and each face's ground.
pub const GROUND: u8 = 0;
const CANVAS: u8 = 1;
const CRYSTAL: u8 = 2;
/// Controls that float over the watches.
pub const OVER: u8 = 3;

thread_local! {
    static PASS: Cell<Option<u8>> = const { Cell::new(None) };
    /// Lets a test draw each watch as a stack of its own, to compare.
    #[cfg(test)]
    pub static STACKED: Cell<bool> = const { Cell::new(false) };
}

/// Whether to draw what belongs to `pass` now. Always true outside a grid.
pub fn drawing(pass: u8) -> bool {
    PASS.get().is_none_or(|now| now == pass)
}

enum Role {
    /// Draws its child once per pass.
    Grid { layered: bool },
    /// Draws its child in one pass.
    Only(u8),
    /// Ground, canvas and crystal, one above the other.
    Face,
}

struct Passes<'a, Message> {
    role: Role,
    children: Vec<Element<'a, Message>>,
}

/// With `layered`, draws `content` in passes; otherwise leaves it alone.
pub fn grid<'a, Message: 'a>(
    layered: bool,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    #[cfg(test)]
    let layered = layered && !STACKED.get();
    Element::new(Passes {
        role: Role::Grid { layered },
        children: vec![content.into()],
    })
}

pub fn only<'a, Message: 'a>(
    pass: u8,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    Element::new(Passes {
        role: Role::Only(pass),
        children: vec![content.into()],
    })
}

/// A canvas with nothing beneath or above it.
pub fn canvas<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    only(CANVAS, content)
}

pub fn face<'a, Message: 'a>(
    ground: impl Into<Element<'a, Message>>,
    canvas: impl Into<Element<'a, Message>>,
    crystal: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    Element::new(Passes {
        role: Role::Face,
        children: vec![ground.into(), canvas.into(), crystal.into()],
    })
}

/// Restores the pass that was being drawn, also if a widget panics.
struct Restore(Option<u8>);

impl Drop for Restore {
    fn drop(&mut self) {
        PASS.set(self.0);
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Passes<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        self.children[0].as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.children[0].as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let nodes: Vec<_> = self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(child, tree)| child.as_widget_mut().layout(tree, renderer, limits))
            .collect();
        layout::Node::with_children(nodes[0].size(), nodes)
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
        let Some(bounds) = layout.bounds().intersection(viewport) else {
            return;
        };
        let mut parts = self
            .children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, tree), layout)| {
                move |renderer: &mut Renderer| {
                    child
                        .as_widget()
                        .draw(tree, renderer, theme, style, layout, cursor, viewport);
                }
            });
        match self.role {
            Role::Only(pass) => {
                if drawing(pass) {
                    parts.next().unwrap()(renderer);
                }
            }
            Role::Grid { layered } => {
                let content = parts.next().unwrap();
                if !layered || PASS.get().is_some() {
                    return content(renderer);
                }
                let _restore = Restore(None);
                PASS.set(Some(GROUND));
                content(renderer);
                for pass in [CANVAS, CRYSTAL] {
                    PASS.set(Some(pass));
                    renderer.with_layer(bounds, content);
                }
                PASS.set(Some(OVER));
                content(renderer);
            }
            Role::Face => match PASS.get() {
                Some(pass) => {
                    if let Some(part) = parts.nth(pass as usize) {
                        part(renderer);
                    }
                }
                None => {
                    parts.next().unwrap()(renderer);
                    for part in parts {
                        renderer.with_layer(bounds, part);
                    }
                }
            },
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((child, tree), layout) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child
                .as_widget_mut()
                .operate(tree, layout, renderer, operation);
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
        for ((child, tree), layout) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .rev()
        {
            child.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
            if shell.is_event_captured() {
                return;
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
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .rev()
            .map(|((child, tree), layout)| {
                child
                    .as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .find(|&interaction| interaction != mouse::Interaction::None)
            .unwrap_or_default()
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .rev()
            .find_map(|((child, tree), layout)| {
                child
                    .as_widget_mut()
                    .overlay(tree, layout, renderer, viewport, translation)
            })
    }
}
