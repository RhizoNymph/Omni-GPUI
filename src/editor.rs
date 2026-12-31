//! One focused editor entity survives reflow. GPUI's host owns the IME.
//! Offsets are byte indices internally, UTF-16 only at the platform boundary.
use gpui::{prelude::*, *};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

pub struct Editor {
    pub focus: FocusHandle,
    pub text: String,
    pub original: String,
    pub marked: Option<Range<usize>>,
    pub readonly: bool,
    pub numeric: bool,
    anchor: usize,
    head: usize,
    dragging: bool,
    layout: Option<TextLayout>,
}
fn byte(s: &str, offset: usize) -> Option<usize> {
    let mut at = 0;
    for (i, c) in s.char_indices() {
        if offset == at {
            return Some(i);
        }
        at += c.len_utf16();
        if offset < at {
            return None;
        }
    }
    (offset == at).then_some(s.len())
}
fn bytes(s: &str, r: Range<usize>) -> Option<Range<usize>> {
    if r.start > r.end {
        return None;
    }
    Some(byte(s, r.start)?..byte(s, r.end)?)
}
impl Editor {
    pub fn new(
        text: String,
        numeric: bool,
        readonly: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        if !readonly {
            window.request_virtual_keyboard()
        }
        let head = text.len();
        Self {
            focus,
            original: text.clone(),
            text,
            readonly,
            numeric,
            marked: None,
            head,
            anchor: if numeric { 0 } else { head },
            dragging: false,
            layout: None,
        }
    }
    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.head.max(self.anchor)
    }
    fn utf16(&self, r: Range<usize>) -> Range<usize> {
        self.text[..r.start].encode_utf16().count()..self.text[..r.end].encode_utf16().count()
    }
    fn change(
        &mut self,
        range: Option<Range<usize>>,
        s: &str,
        mark: bool,
        new_selection: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.readonly {
            return;
        }
        let r = match range {
            Some(r) => {
                let Some(valid) = bytes(&self.text, r) else {
                    return;
                };
                valid
            }
            None => self.marked.clone().unwrap_or_else(|| self.selection()),
        };
        let caret = new_selection
            .and_then(|r| bytes(s, r))
            .unwrap_or(s.len()..s.len());
        self.text.replace_range(r.clone(), s);
        self.marked = (mark && !s.is_empty()).then_some(r.start..r.start + s.len());
        self.anchor = r.start + caret.start;
        self.head = r.start + caret.end;
        self.layout = None;
        w.notify_text_input_changed(&self.focus);
        cx.notify()
    }
    fn pos(&self, p: Point<Pixels>) -> Option<usize> {
        let i = self
            .layout
            .as_ref()?
            .index_for_position(p)
            .unwrap_or_else(|i| i);
        Some(self.text.floor_char_boundary(i.min(self.text.len())))
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.marked.is_some() {
            return;
        }
        let k = &e.keystroke;
        let cmd = k.modifiers.control || k.modifiers.platform;
        let prev = || {
            self.text[..self.head]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i)
        };
        let next = || {
            self.text[self.head..]
                .graphemes(true)
                .next()
                .map_or(self.text.len(), |s| self.head + s.len())
        };
        let sel = self.selection();
        match (cmd, k.key.as_str()) {
            (true, "a") => {
                self.anchor = 0;
                self.head = self.text.len()
            }
            (true, "c" | "x") if !sel.is_empty() => {
                cx.write_to_clipboard(ClipboardItem::new_string(self.text[sel].into()));
                if k.key == "x" {
                    self.change(None, "", false, None, w, cx)
                }
            }
            (true, "v") => {
                if let Some(s) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.change(None, &s, false, None, w, cx)
                }
            }
            (false, "enter") if !self.numeric => self.change(None, "\n", false, None, w, cx),
            (false, "backspace" | "delete") if !self.readonly => {
                if sel.is_empty() {
                    self.anchor = if k.key == "backspace" { prev() } else { next() }
                }
                self.change(None, "", false, None, w, cx)
            }
            (false, "left" | "right" | "home" | "end") => {
                self.head = match k.key.as_str() {
                    "home" => 0,
                    "end" => self.text.len(),
                    "left" if !sel.is_empty() && !k.modifiers.shift => sel.start,
                    "right" if !sel.is_empty() && !k.modifiers.shift => sel.end,
                    "left" => prev(),
                    _ => next(),
                };
                if !k.modifiers.shift {
                    self.anchor = self.head
                }
            }
            _ => return,
        }
        w.notify_text_selection_changed(&self.focus);
        cx.stop_propagation();
        cx.notify();
    }
}
impl EntityInputHandler for Editor {
    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        !self.readonly
    }
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = bytes(&self.text, r.clone())?;
        *actual = Some(r);
        Some(self.text[range].into())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.utf16(self.selection()),
            reversed: self.head < self.anchor,
        })
    }
    fn set_selected_text_range(&mut self, r: Range<usize>, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(r) = bytes(&self.text, r) {
            self.anchor = r.start;
            self.head = r.end;
            w.notify_text_selection_changed(&self.focus);
            cx.notify()
        }
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|r| self.utf16(r))
    }
    fn unmark_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        w.notify_text_input_changed(&self.focus);
        cx.notify()
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        text: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change(r, text, false, None, w, cx)
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        text: &str,
        sel: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change(r, text, true, sel, w, cx)
    }
    fn bounds_for_range(
        &mut self,
        r: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.layout.as_ref()?;
        let r = bytes(&self.text, r)?;
        let start = layout.position_for_index(r.start)?;
        let end = layout.position_for_index(r.end)?;
        Some(Bounds::new(
            start,
            size(
                (end.x - start.x).max(px(1.)),
                end.y - start.y + layout.line_height(),
            ),
        ))
    }
    fn character_index_for_point(
        &mut self,
        p: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.text[..self.pos(p)?].encode_utf16().count())
    }
}
impl Render for Editor {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sel = self.selection();
        let highlight = self.marked.clone().unwrap_or(sel);
        let style = HighlightStyle {
            background_color: Some(rgb(0x354f78).into()),
            ..Default::default()
        };
        // A sentinel makes the caret after a trailing newline measurable.
        let text = StyledText::new(format!("{} ", self.text))
            .with_highlights((!highlight.is_empty()).then_some((highlight, style)));
        let layout = text.layout().clone();
        let handle = self.focus.clone();
        let input = cx.entity();
        let head = self.head;
        let focused = handle.is_focused(w);
        div()
            .id("editor")
            .track_focus(&self.focus)
            .role(Role::TextInput)
            .aria_label(if self.readonly {
                "Source"
            } else {
                "Edit value"
            })
            .relative()
            .flex()
            .flex_col()
            .p_3()
            .w_full()
            .min_h(px(62.))
            .bg(rgb(0x11151d))
            .rounded_md()
            .cursor_text()
            .border_1()
            .border_color(rgb(if focused { 0x91b8ff } else { 0x343945 }))
            .text_size(px(16.))
            .line_height(px(23.))
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, w, cx| {
                    w.focus(&s.focus, cx);
                    if !s.readonly {
                        w.request_virtual_keyboard()
                    }
                    if let Some(i) = s.pos(e.position) {
                        s.head = i;
                        if !e.modifiers.shift {
                            s.anchor = i
                        }
                        s.dragging = true;
                        w.notify_text_selection_changed(&s.focus);
                        cx.notify()
                    }
                }),
            )
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, w, cx| {
                if s.dragging
                    && e.pressed_button == Some(MouseButton::Left)
                    && let Some(i) = s.pos(e.position)
                {
                    s.head = i;
                    w.notify_text_selection_changed(&s.focus);
                    cx.notify()
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.dragging = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.dragging = false),
            )
            .child(text)
            .when(!self.numeric && !self.readonly, |d| {
                d.child(
                    div()
                        .mt_2()
                        .text_size(px(13.))
                        .text_color(rgb(0xa5afbf))
                        .child(format!("{} characters", self.text.graphemes(true).count())),
                )
            })
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        if focused && let Some(p) = layout.position_for_index(head) {
                            window.paint_quad(fill(
                                Bounds::new(p, size(px(1.5), layout.line_height())),
                                rgb(0xaac9ff),
                            ));
                        }
                        input.update(cx, |s, _| s.layout = Some(layout));
                        window.handle_input(&handle, ElementInputHandler::new(bounds, input), cx);
                    },
                )
                .absolute()
                .inset_0(),
            )
    }
}
#[cfg(test)]
mod tests {
    use super::{Editor, bytes};
    use gpui::{EntityInputHandler, TestAppContext, px, size};
    #[test]
    fn unicode_ranges() {
        let s = "A😀B\ne\u{301}";
        assert_eq!(&s[bytes(s, 1..3).unwrap()], "😀");
        assert!(bytes(s, 2..3).is_none());
        assert!(bytes(s, 4..9).is_none());
        assert_eq!(&s[bytes(s, 5..7).unwrap()], "e\u{301}");
    }

    #[gpui::test]
    fn composition_replaces_only_marked_text(cx: &mut TestAppContext) {
        let (ed, cx) = cx.add_window_view(|w, cx| Editor::new("A😀B".into(), false, false, w, cx));
        cx.update(|w, cx| {
            ed.update(cx, |s, cx| {
                s.set_selected_text_range(1..3, w, cx);
                s.replace_and_mark_text_in_range(None, "か", Some(1..1), w, cx);
                assert_eq!(s.marked_text_range(w, cx), Some(1..2));
                assert_eq!(s.text, "AかB");
            })
        });
        cx.simulate_resize(size(px(370.), px(400.)));
        cx.run_until_parked();
        cx.update(|w, cx| {
            ed.update(cx, |s, cx| {
                s.replace_and_mark_text_in_range(None, "かん", Some(2..2), w, cx);
                assert_eq!(s.marked_text_range(w, cx), Some(1..3));
                s.replace_text_in_range(None, "漢", w, cx);
                assert!(s.marked.is_none());
                assert_eq!(s.text, "A漢B");
                assert_eq!(s.selected_text_range(false, w, cx).unwrap().range, 2..2);
            })
        });
    }
}
