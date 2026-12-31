mod adaptive;
mod lookup;
mod media;
use crate::editor::Editor;
use gpui::{prelude::*, *};
use omni::Composition;
use omni::{
    Address, Connector, Edit, Environment, Key, Layout, Record, Session, Task, View,
    delivery::Status,
};

const BG: u32 = 0x15181e;
const PANEL: u32 = 0x1d212a;
const EDGE: u32 = 0x343b48;
const TEXT: u32 = 0xe1e6ee;
const SUB: u32 = 0xa5afbf;
const BLUE: u32 = 0x99bcff;
const SELECT: u32 = 0x293957;
const SIGNAL: u32 = 0x66d6ba;
const ERROR: u32 = 0xffaea4;

#[derive(Clone, Copy, Debug)]
enum Intent {
    Select(u64, Option<Key>),
    Tab(Key),
    Sort(Option<Key>),
    Page(Key, usize),
    Undo,
    Retry,
    Pair,
    Touch,
    Classic,
    Choose(Address, Key),
    Pattern(Address, omni::media::Change),
    Play(Address),
    Export(Address),
    Beat(usize),
    Step(Address, i64),
    Invoke(u64, Key),
    Open(Address, bool, bool),
    Done,
    Cancel,
    Copy,
}
struct Drag {
    edit: Edit,
    origin: Point<Pixels>,
    initial: i32,
    scale: omni::Scale,
}
#[derive(Clone, Copy)]
struct Contact {
    target: Address,
    surface: u64,
    offset: Point<Pixels>,
    scrolling: bool,
}
struct Entry {
    address: Address,
    label: String,
    editor: Entity<Editor>,
    previous: Option<FocusHandle>,
}
pub struct Workspace<R> {
    session: Session<R>,
    connector: Box<dyn Connector<R>>,
    current: Key,
    orders: std::collections::HashMap<Key, lookup::Order>,
    focus: FocusHandle,
    paired: bool,
    classic: bool,
    transport: Option<crate::audio::Transport>,
    first_step: usize,
    notice: Option<String>,
    touch: bool,
    drag: Option<Drag>,
    scroll: [ScrollHandle; 2],
    contact: Option<Contact>,
    entry: Option<Entry>,
    error: Option<String>,
}
fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn column() -> Div {
    div().flex().flex_col()
}
fn label(s: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(SUB))
        .child(s.into())
}
fn heading(s: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(s.into())
}

impl<R: Record> Workspace<R> {
    pub fn new(
        session: Session<R>,
        connector: Box<dyn Connector<R>>,
        touch: bool,
        paired: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        cx.observe_window_activation(w, |s, w, cx| {
            if !w.is_window_active() {
                s.abort();
                s.transport = None;
                cx.notify()
            }
        })
        .detach();
        let paired = paired
            && session.app().composition(session.app().tabs[0].key) == Some(Composition::Flow);
        Self {
            transport: None,
            first_step: 0,
            notice: None,
            classic: false,
            current: session.app().tabs[0].key,
            orders: Default::default(),
            session,
            connector,
            touch,
            paired,
            focus,
            drag: None,
            scroll: Default::default(),
            contact: None,
            entry: None,
            error: None,
        }
    }
    fn abort(&mut self) {
        self.contact = None;
        if let Some(d) = self.drag.take() {
            let _ = self.session.cancel(d.edit);
        }
    }
    fn order_key(&self) -> Key {
        match self.session.app().composition(self.current) {
            Some(Composition::Worklist { list, .. }) => list,
            _ => self.current,
        }
    }
    fn finish(&mut self, result: omni::Result<()>, cx: &mut Context<Self>) {
        self.error = result.err();
        if self.session.delivery().status() == Status::Dirty
            && let Some(Composition::Worklist { list, .. }) =
                self.session.app().composition(self.current)
        {
            self.orders
                .entry(list)
                .or_default()
                .follow_selection(&self.session)
        }
        if let Some(t) = &self.transport
            && t.revision != self.session.delivery().revision()
        {
            let (at, phase) = (t.target, t.phase());
            if let Err(err) = self.play(at, phase) {
                self.error = Some(err)
            }
        }
        self.session.flush(self.connector.as_mut());
        cx.notify()
    }
    fn dispatch(&mut self, intent: Intent, w: &mut Window, cx: &mut Context<Self>) {
        let result = self.apply(intent, w, cx);
        self.finish(result, cx)
    }
    fn apply(
        &mut self,
        intent: Intent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> omni::Result<()> {
        use Intent::*;
        if self.entry.is_some() && !matches!(intent, Done | Cancel | Copy) {
            return Err("Finish editing first".into());
        }
        self.abort();
        self.notice = None;
        match intent {
            Choose(at, choice) => {
                let field = self.session.app().text(at.field)?;
                let original = (field.get)(self.session.row(at.row)?).to_owned();
                self.session.compose(at, &original, choice.to_owned())?;
            }
            Pattern(at, edit) => self.session.change_pattern(at, edit)?,
            Beat(n) => self.first_step = n,
            Play(at) => {
                if self.transport.as_ref().is_some_and(|t| t.target == at) {
                    self.transport = None
                } else {
                    self.play(at, 0.)?
                }
            }
            Export(at) => self.notice = Some(crate::audio::export(&self.samples(at)?)?),
            Sort(field) => self.orders.entry(self.order_key()).or_default().sort(field),
            Page(_, page) => self.orders.entry(self.order_key()).or_default().page = page,
            Tab(key) => {
                self.transport = None;
                if self.current != key
                    && let Some(order) = self.orders.get_mut(key)
                {
                    order.follow_selection(&self.session);
                }
                self.current = key;
                self.scroll = Default::default()
            }
            Pair => self.paired = !self.paired,
            Classic => {
                self.classic = !self.classic;
                self.scroll = Default::default();
            }
            Touch => self.touch = !self.touch,
            Select(id, tab) => {
                self.transport = None;
                self.first_step = 0;
                self.session.select(id)?;
                if let Some(k) = tab {
                    self.current = k;
                    self.scroll = Default::default();
                }
            }
            Invoke(id, key) => self.session.invoke(id, key)?,
            Retry => self.session.retry(),
            Undo => {
                self.session.undo()?;
                if let Some(order) = self.orders.get_mut(self.current) {
                    order.follow_selection(&self.session);
                }
            }
            Step(addr, sign) => {
                let q = self.session.app().quantity(addr.field)?;
                let current = (q.get)(self.session.row(addr.row)?);
                let v = q
                    .scale
                    .snap(i64::from(current) + sign * i64::from(q.scale.step));
                self.session.set(addr, v)?
            }
            Open(a, numeric, readonly) => {
                let r = self.session.row(a.row)?;
                let (value, label) = if numeric {
                    let q = self.session.app().quantity(a.field)?;
                    (
                        (q.get)(r).to_string(),
                        format!(
                            "{} · {}–{} {}",
                            q.label, q.scale.min, q.scale.max, q.scale.unit
                        ),
                    )
                } else {
                    let t = self.session.app().text(a.field)?;
                    ((t.get)(r).to_owned(), t.label.to_owned())
                };
                let previous = w.focused(cx);
                let editor = cx.new(|cx| Editor::new(value, numeric, readonly, w, cx));
                self.entry = Some(Entry {
                    address: a,
                    label,
                    editor,
                    previous,
                });
            }
            Copy => {
                if let Some(entry) = &self.entry {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        entry.editor.read(cx).text.clone(),
                    ))
                }
            }
            Done | Cancel => {
                if let Some(entry) = &self.entry {
                    let ed = entry.editor.read(cx);
                    if ed.marked.is_some() {
                        return Err("Finish composing text first".into());
                    }
                    if matches!(intent, Done) && !ed.readonly && ed.original != ed.text {
                        if ed.numeric {
                            self.session.set(
                                entry.address,
                                ed.text.trim().parse().map_err(|_| "Enter a whole number")?,
                            )?;
                        } else {
                            self.session
                                .compose(entry.address, &ed.original, ed.text.clone())?
                        }
                    }
                    let prev = entry.previous.clone();
                    self.entry = None;
                    w.dismiss_virtual_keyboard();
                    w.focus(prev.as_ref().unwrap_or(&self.focus), cx);
                }
            }
        }
        Ok(())
    }
    fn button(
        &self,
        name: impl Into<SharedString>,
        intent: Intent,
        selected: bool,
        enabled: bool,
        touch: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let name = name.into();
        let aria = match intent {
            Intent::Page(title, _) => format!("{title} page"),
            Intent::Step(a, sign) => format!(
                "{} {}",
                if sign > 0 { "Increase" } else { "Decrease" },
                self.session.app().quantity(a.field).unwrap().label
            ),
            Intent::Open(a, true, _) => format!(
                "Edit {} · {name}",
                self.session.app().quantity(a.field).unwrap().label
            ),
            _ => name.to_string(),
        };
        let h = if touch { 44. } else { 32. };
        div()
            .id(format!("{intent:?}"))
            .debug_selector(|| format!("{intent:?}"))
            .role(Role::Button)
            .aria_label(aria)
            .when(
                matches!(
                    intent,
                    Intent::Tab(_)
                        | Intent::Select(..)
                        | Intent::Choose(..)
                        | Intent::Beat(_)
                        | Intent::Pattern(
                            _,
                            omni::media::Change::Mute(_) | omni::media::Change::Solo(_)
                        )
                ),
                |b| b.aria_selected(selected),
            )
            .flex()
            .items_center()
            .justify_center()
            .min_h(px(h))
            .min_w(px(h))
            .px_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(if selected { BLUE } else { PANEL }))
            .text_size(px(14.))
            .bg(rgb(if selected { SELECT } else { PANEL }))
            .text_color(rgb(if selected { BLUE } else { TEXT }))
            .when(enabled, |b| {
                b.focusable()
                    .tab_stop(true)
                    .focus_visible(|s| s.border_color(rgb(BLUE)))
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(BLUE)))
                    .on_click(cx.listener(move |s, _, w, cx| s.dispatch(intent, w, cx)))
            })
            .when(!enabled, |b| b.opacity(0.53))
            .when(!name.is_empty(), |b| b.child(name))
    }
    // GPUI offers a drag on contact. Capture only the label and arbitrate
    // direction after slop. Buttons and the rest of the panel keep native taps.
    fn touch_motion(&mut self, e: &TouchDragEvent, cx: &mut Context<Self>) {
        let Some(contact) = self.contact else { return };
        if e.phase == TouchPhase::Cancelled {
            self.abort();
            cx.notify();
            return;
        }
        let delta = e.position - e.start_position;
        let horizontal = delta.x.abs();
        let vertical = delta.y.abs();
        let end = e.phase == TouchPhase::Ended;
        if self.drag.is_none() && !contact.scrolling && horizontal.max(vertical) < px(7.) {
            if end {
                self.contact = None
            }
            return;
        }
        if contact.scrolling || (self.drag.is_none() && vertical >= horizontal) {
            let scroll = &self.scroll[contact.surface as usize];
            scroll.set_offset(point(
                px(0.),
                (contact.offset.y + delta.y).clamp(-scroll.max_offset().y, px(0.)),
            ));
            self.contact = (!end).then_some(Contact {
                scrolling: true,
                ..contact
            });
            cx.notify();
            return;
        }
        if self.drag.is_none() {
            let target = contact.target;
            match self.session.begin(target, contact.surface) {
                Ok(edit) => {
                    let q = self.session.app().quantity(target.field).unwrap();
                    let initial = (q.get)(self.session.row(target.row).unwrap());
                    self.error = None;
                    self.drag = Some(Drag {
                        edit,
                        origin: e.start_position,
                        initial,
                        scale: q.scale,
                    });
                }
                Err(err) => {
                    self.contact = None;
                    self.finish(Err(err), cx);
                    return;
                }
            }
        }
        let d = self.drag.as_ref().unwrap();
        let v = d
            .scale
            .position(d.scale.fraction(d.initial) + f32::from(delta.x) / 210.);
        if let Err(err) = self.session.preview(d.edit, v) {
            self.abort();
            self.finish(Err(err), cx);
            return;
        }
        if end {
            self.contact = None;
            self.release(cx)
        } else {
            cx.notify()
        }
    }
    fn move_drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.contact.is_some() {
            return;
        }
        let Some(d) = &self.drag else { return };
        if event.pressed_button != Some(MouseButton::Left) {
            self.abort();
            cx.notify();
            return;
        }
        let delta = event.position - d.origin;
        let shift = f32::from(delta.x) / if event.modifiers.shift { 1000. } else { 210. };
        let v = d.scale.position(d.scale.fraction(d.initial) + shift);
        self.error = self.session.preview(d.edit, v).err();
        cx.notify()
    }
    fn release(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.drag.take() {
            // An invalid pointer position must never silently commit the last valid preview.
            if self.error.is_some() {
                let _ = self.session.cancel(d.edit);
                cx.notify();
                return;
            }
            let result = self.session.commit(d.edit);
            if result.is_err() {
                let _ = self.session.cancel(d.edit);
            }
            self.finish(result, cx)
        }
    }
    fn render_task(
        &self,
        task: &Task<R>,
        r: &R,
        layout: Layout,
        surface: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = task.resolve(layout);
        let touch = layout.touch;
        let addr = |field| Address { row: r.id(), field };
        match *task {
            Task::Choose { field, options } => {
                let p = self.session.app().text(field).unwrap();
                let mut choices = row().flex_wrap();
                for &option in options {
                    choices = choices.child(self.button(
                        option,
                        Intent::Choose(addr(field), option),
                        (p.get)(r) == option,
                        true,
                        touch,
                        cx,
                    ))
                }
                column()
                    .gap_1()
                    .child(label(p.label))
                    .child(choices)
                    .into_any_element()
            }
            Task::History { events, .. } => self.history(r.id(), events(r), 310),
            Task::Sequence { key, get, .. } => {
                let View::StepGrid(steps) = view else {
                    unreachable!()
                };
                self.sequence(addr(key), get(r), steps, touch, cx)
            }
            Task::Lookup { fields, open } => self.lookup(fields, open, view, touch, cx),
            Task::Browse => {
                let mut items = if layout.split {
                    column().gap_1()
                } else {
                    row().flex_wrap()
                };
                for record in self.session.rows() {
                    let selected = record.id() == r.id();
                    items = items.child(self.button(
                        record.label().to_owned(),
                        Intent::Select(record.id(), None),
                        selected,
                        true,
                        touch,
                        cx,
                    ))
                }
                items.into_any_element()
            }
            Task::Inspect(key) | Task::Adjust(key) => {
                let q = self.session.app().quantity(key).unwrap();
                let target = addr(key);
                let value = (q.get)(r);
                let scale = q.scale;
                let formatted = format!("{value} {}", scale.unit);
                let owner = cx.weak_entity();
                let name = div().id("touch-label").flex_1().child(q.label).when(
                    view == View::Stepper,
                    |b| {
                        b.debug_selector(|| format!("touch-{surface}-{key}"))
                            .relative()
                            .min_h(px(44.))
                            .flex()
                            .items_center()
                            .child(
                                canvas(
                                    |_, _, _| (),
                                    move |bounds, _, window, _| {
                                        let clip = window.content_mask().bounds;
                                        window.on_mouse_event(
                                            move |e: &TouchDragEvent, phase, w, cx| {
                                                if phase != DispatchPhase::Bubble
                                                    || e.phase != TouchPhase::Started
                                                    || !bounds.contains(&e.start_position)
                                                    || !clip.contains(&e.start_position)
                                                {
                                                    return;
                                                }
                                                let _ = owner.update(cx, |s, _| {
                                                    if s.drag.is_none() && s.contact.is_none() {
                                                        s.contact = Some(Contact {
                                                            target,
                                                            surface,
                                                            offset: s.scroll[surface as usize]
                                                                .offset(),
                                                            scrolling: false,
                                                        });
                                                        w.prevent_default();
                                                    }
                                                });
                                            },
                                        )
                                    },
                                )
                                .absolute()
                                .inset_0(),
                            )
                    },
                );
                let mut control = row().w_full().min_h(px(42.)).child(name);
                if view == View::Value {
                    return control.child(formatted).into_any_element();
                }
                let value_button = self
                    .button(
                        formatted.clone(),
                        Intent::Open(target, true, false),
                        false,
                        true,
                        touch,
                        cx,
                    )
                    .min_w(px(72.))
                    .bg(rgb(BG))
                    .text_color(rgb(BLUE));
                if view == View::Scrub {
                    let expanded = !self.classic
                        && matches!(
                            self.session.app().composition(self.current),
                            Some(Composition::Monitor { .. })
                        )
                        && layout.body_width >= 420;
                    let bar = div()
                        .id("scrub")
                        .debug_selector(|| format!("scrub-{}-{key}", surface))
                        .role(Role::Slider)
                        .aria_label(q.label)
                        .aria_numeric_value(value.into())
                        .aria_min_numeric_value(scale.min.into())
                        .aria_max_numeric_value(scale.max.into())
                        .aria_numeric_value_step(scale.step.into())
                        .aria_value(formatted)
                        .focusable()
                        .tab_stop(true)
                        .cursor_ew_resize()
                        .flex()
                        .items_center()
                        .flex_1()
                        .h(px(32.))
                        .min_w(px(46.))
                        .border_1()
                        .border_color(rgb(PANEL))
                        .focus_visible(|s| s.border_color(rgb(BLUE)))
                        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                            let sign = match e.keystroke.key.as_str() {
                                "left" | "down" => -1,
                                "right" | "up" => 1,
                                _ => return,
                            };
                            s.dispatch(Intent::Step(target, sign), w, cx);
                            cx.stop_propagation();
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                                if s.drag.is_some() {
                                    return;
                                }
                                match s.session.begin(target, surface) {
                                    Ok(edit) => {
                                        s.drag = Some(Drag {
                                            edit,
                                            initial: value,
                                            scale,
                                            origin: e.position,
                                        });
                                        s.error = None
                                    }
                                    Err(err) => s.error = Some(err),
                                }
                                cx.notify()
                            }),
                        )
                        .child(
                            div().w_full().h(px(6.)).bg(rgb(EDGE)).rounded_full().child(
                                div()
                                    .h_full()
                                    .w(relative(scale.fraction(value)))
                                    .bg(rgb(if expanded { SIGNAL } else { BLUE }))
                                    .rounded_full(),
                            ),
                        );
                    if expanded {
                        return column()
                            .gap_1()
                            .child(control.child(value_button.text_color(rgb(SIGNAL))))
                            .child(row().child(bar))
                            .child(
                                row()
                                    .justify_between()
                                    .child(label(format!("{} {}", scale.min, scale.unit)))
                                    .child(label(format!("{} {}", scale.max, scale.unit))),
                            )
                            .into_any_element();
                    }
                    control = control.child(bar);
                } else {
                    control = control.child(self.button(
                        "−",
                        Intent::Step(target, -1),
                        false,
                        value > scale.min,
                        touch,
                        cx,
                    ));
                }
                control = control.child(value_button);
                if touch {
                    control = control.child(self.button(
                        "+",
                        Intent::Step(target, 1),
                        false,
                        value < scale.max,
                        touch,
                        cx,
                    ))
                }
                control.into_any_element()
            }
            Task::Trend {
                label: title,
                unit,
                samples,
            } => {
                let data = samples(r);
                let Some(&min) = data.iter().min() else {
                    return label("No samples").into_any_element();
                };
                let max = *data.iter().max().unwrap();
                let chart = canvas(
                    |_, _, _| (),
                    move |b, _, w, _| {
                        if min < 0 && max > 0 {
                            let y = b.top()
                                + px(5.)
                                + (b.size.height - px(10.))
                                    * (max as f32 / max.abs_diff(min) as f32);
                            w.paint_quad(fill(
                                Bounds::new(point(b.left(), y), size(b.size.width, px(1.))),
                                rgb(EDGE),
                            ));
                        }
                        let mut path = PathBuilder::stroke(px(2.));
                        for (i, &v) in data.iter().enumerate() {
                            let x = i as f32 / (data.len() - 1).max(1) as f32;
                            let y = if max == min {
                                0.5
                            } else {
                                max.abs_diff(v) as f32 / max.abs_diff(min) as f32
                            };
                            let p = point(
                                b.left() + b.size.width * x,
                                b.top() + px(5.) + (b.size.height - px(10.)) * y,
                            );
                            if i == 0 {
                                path.move_to(p)
                            } else {
                                path.line_to(p)
                            }
                        }
                        if let Ok(p) = path.build() {
                            w.paint_path(p, rgb(SIGNAL))
                        }
                    },
                )
                .w_full()
                .h(px(if view == View::Sparkline { 48. } else { 88. }));
                column()
                    .gap_2()
                    .p_3()
                    .bg(rgb(BG))
                    .rounded_md()
                    .child(
                        row()
                            .flex_wrap()
                            .justify_between()
                            .child(label(title))
                            .child(div().text_color(rgb(SIGNAL)).child(format!(
                                "{min}{}{} {unit}",
                                if min < 0 { " to " } else { "–" },
                                max
                            ))),
                    )
                    .child(chart)
                    .into_any_element()
            }
            Task::Compare { field, open } => {
                let q = self.session.app().quantity(field).unwrap();
                let mut list = column().gap_2();
                for rec in self.session.rows() {
                    let value = (q.get)(rec);
                    let name = format!("{} · {value} {}", rec.label(), q.scale.unit);
                    let b = self.button(
                        name,
                        Intent::Select(rec.id(), Some(open)),
                        r.id() == rec.id(),
                        true,
                        touch,
                        cx,
                    );
                    let mut line = row().child(b.min_w(px(128.)));
                    if view == View::Bars {
                        let zero = q.scale.fraction(0);
                        let end = q.scale.fraction(value);
                        line = line.child(
                            div()
                                .flex_1()
                                .relative()
                                .bg(rgb(EDGE))
                                .h(px(10.))
                                .rounded_sm()
                                .child(
                                    div()
                                        .absolute()
                                        .left(relative(zero.min(end)))
                                        .w(relative((end - zero).abs()))
                                        .h_full()
                                        .rounded_sm()
                                        .bg(rgb(if value < 0 { ERROR } else { BLUE })),
                                )
                                .when(q.scale.min < 0 && q.scale.max > 0, |b| {
                                    b.child(
                                        div()
                                            .absolute()
                                            .left(relative(zero))
                                            .w(px(1.))
                                            .h_full()
                                            .bg(rgb(TEXT)),
                                    )
                                }),
                        )
                    }
                    list = list.child(line)
                }
                list.into_any_element()
            }
            Task::Passage(field) | Task::Compose(field) => {
                let p = self.session.app().text(field).unwrap();
                let text = (p.get)(r);
                let read = view == View::Selectable;
                let display = match (text, read) {
                    ("", true) => "—",
                    ("", false) => "Enter text…",
                    _ => text,
                }
                .to_owned();
                column()
                    .gap_1()
                    .min_w_0()
                    .child(label(p.label))
                    .child(
                        self.button(
                            "",
                            Intent::Open(addr(field), false, read),
                            false,
                            true,
                            touch,
                            cx,
                        )
                        .aria_label(display.clone())
                        .justify_start()
                        .w_full()
                        .min_w_0()
                        .py_2()
                        .bg(rgb(BG))
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .whitespace_normal()
                                .overflow_hidden()
                                .child(display),
                        ),
                    )
                    .into_any_element()
            }
            Task::Invoke(key) => {
                let cmd = self.session.app().command(key).unwrap();
                let available = (cmd.available)(r);
                let button = self.button(
                    cmd.label,
                    Intent::Invoke(r.id(), key),
                    false,
                    available.is_ok(),
                    touch,
                    cx,
                );
                row()
                    .flex_wrap()
                    .child(button.border_color(rgb(EDGE)))
                    .children(available.err().map(label))
                    .into_any_element()
            }
        }
    }
    fn panel(&self, env: Environment, surface: u64, cx: &mut Context<Self>) -> AnyElement {
        let Some(id) = self.session.selected() else {
            return label("No records").into_any_element();
        };
        let r = match self.session.effective(id) {
            Ok(r) => r,
            Err(err) => return label(err).into_any_element(),
        };
        let app = self.session.app();
        let tab = app.tabs.iter().find(|t| t.key == self.current).unwrap();
        let layout = tab.layout(env);
        let mut body = column().flex_1().min_w_0().gap_3();
        let mut pane = column()
            .id(("surface", surface))
            .track_scroll(&self.scroll[surface as usize])
            .gap_3()
            .h_full()
            .overflow_y_scroll()
            .p_3()
            .bg(rgb(BG));
        let plan = app.presentation(tab.key, env).unwrap();
        if !self.classic && plan.kind != Composition::Flow {
            let surface = adaptive::Surface {
                ui: self,
                record: &r,
                number: surface,
                env,
                plan,
            };
            return pane
                .when(env.width > 700, |pane| pane.p_5())
                .when(
                    matches!(
                        plan.kind,
                        Composition::Manuscript { .. } | Composition::Review { .. }
                    ),
                    |pane| pane.bg(rgb(0x1c1d1d)),
                )
                .child(surface.render(cx))
                .into_any_element();
        }
        let mut nav = row()
            .flex_wrap()
            .child(heading(r.label().to_owned()).flex_1());
        for tab in &app.tabs {
            nav = nav.child(self.button(
                tab.label,
                Intent::Tab(tab.key),
                tab.key == self.current,
                true,
                env.touch,
                cx,
            ))
        }
        nav = nav.child(self.button(
            "Undo",
            Intent::Undo,
            false,
            self.session.history() > 0,
            env.touch,
            cx,
        ));
        pane = pane.child(nav);
        let mut content = div().flex().gap_3();
        for g in &tab.groups {
            let mut block = column()
                .id(g.key)
                .p_3()
                .gap_2()
                .rounded_lg()
                .bg(rgb(PANEL))
                .child(heading(g.label));
            for task in &g.tasks {
                let (kind, k) = task.identity();
                block = block.child(
                    div()
                        .id(format!("{}:{id}:{kind}:{k}", tab.key))
                        .child(self.render_task(task, &r, layout, surface, cx)),
                )
            }
            if layout.split && g.tasks.iter().any(|t| matches!(t, Task::Browse)) {
                content = content.child(block.w(px(144.)).flex_shrink_0());
            } else {
                body = body.child(block)
            }
        }
        pane.child(content.items_start().child(body))
            .into_any_element()
    }
    fn back(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let action = if self.entry.is_some() || self.drag.is_some() {
            Intent::Cancel
        } else {
            Intent::Tab(self.session.app().tabs[0].key)
        };
        self.dispatch(action, w, cx)
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if self
            .entry
            .as_ref()
            .is_some_and(|entry| entry.editor.read(cx).marked.is_some())
        {
            return;
        }
        match k.key.as_str() {
            "escape" | "back" => self.back(w, cx),
            "enter"
                if self
                    .entry
                    .as_ref()
                    .is_some_and(|entry| entry.editor.read(cx).numeric) =>
            {
                self.dispatch(Intent::Done, w, cx)
            }
            "z" if (k.modifiers.control || k.modifiers.platform)
                && !k.modifiers.shift
                && self.entry.is_none() =>
            {
                self.dispatch(Intent::Undo, w, cx)
            }
            "tab" if k.modifiers.shift => w.focus_prev(cx),
            "tab" => w.focus_next(cx),
            _ => return,
        }
        cx.stop_propagation()
    }
}
impl<R: Record> Render for Workspace<R> {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.transport.as_mut().is_some_and(|t| t.failed()) {
            self.transport = None;
            self.error = Some("Audio device unavailable".into())
        }
        if self.transport.is_some() {
            w.request_animation_frame();
        }
        let edges = w.insets().effective();
        let width = f32::from(w.viewport_size().width - edges.left - edges.right) as u32;
        let height = f32::from(w.viewport_size().height - edges.top - edges.bottom) as u32;
        let mut root = column()
            .id("workspace")
            .role(Role::Application)
            .aria_label(self.session.app().title)
            .size_full()
            .font_family("IBM Plex Sans")
            .text_size(px(15.))
            .line_height(px(21.))
            .pt(edges.top)
            .pb(edges.bottom)
            .pl(edges.left)
            .pr(edges.right)
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(|s, e, _, cx| s.move_drag(e, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, cx| s.release(cx)))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.abort();
                    cx.notify()
                }),
            );
        if self.entry.is_some()
            || self.drag.is_some()
            || self.current != self.session.app().tabs[0].key
        {
            root = root.on_back_gesture(cx.listener(|s, e: &BackGestureEvent, w, cx| {
                if e.phase == BackGesturePhase::Committed {
                    s.back(w, cx)
                }
            }));
        }
        if let Some(err) = &self.error {
            root = root.child(label(err.clone()).p_2().text_color(rgb(ERROR)))
        }
        if let Some(entry) = &self.entry {
            let readonly = entry.editor.read(cx).readonly;
            let actions = row()
                .flex_wrap()
                .p_3()
                .child(heading(entry.label.clone()).flex_1())
                .when(!readonly, |b| {
                    b.child(self.button("Cancel", Intent::Cancel, false, true, true, cx))
                })
                .when(readonly, |b| {
                    b.child(self.button("Copy", Intent::Copy, false, true, true, cx))
                })
                .child(self.button("Done", Intent::Done, true, true, true, cx));
            let mut area = div().flex().flex_1().min_h_0();
            let app = self.session.app();
            let env = Environment {
                width,
                height,
                touch: self.touch,
                keyboard: true,
                text_percent: 100,
            };
            let plan = app.presentation(self.current, env).unwrap();
            if !self.classic
                && !readonly
                && plan.secondary > 0
                && let Composition::Manuscript { source } = plan.kind
            {
                let g = app
                    .tabs
                    .iter()
                    .find(|t| t.key == self.current)
                    .unwrap()
                    .groups
                    .iter()
                    .find(|g| g.key == source)
                    .unwrap();
                let mut notes = column()
                    .id("reference")
                    .overflow_y_scroll()
                    .p_5()
                    .gap_3()
                    .w(px((width - plan.secondary) as f32))
                    .bg(rgb(0x262726))
                    .child(heading(g.label));
                let record = self.session.row(entry.address.row).unwrap();
                for task in &g.tasks {
                    if let Task::Passage(k) = task {
                        let field = app.text(k).unwrap();
                        notes = notes.child(label(field.label)).child(
                            div()
                                .font_family("IBM Plex Serif")
                                .text_size(px(18.))
                                .line_height(px(26.))
                                .text_color(rgb(0xf5f0e4))
                                .child((field.get)(record).to_owned()),
                        )
                    }
                }
                area = area.child(notes);
            }
            return root.child(actions).child(
                area.child(
                    div()
                        .id("field")
                        .overflow_y_scroll()
                        .min_w_0()
                        .flex_1()
                        .p_3()
                        .child(entry.editor.clone()),
                ),
            );
        }
        let pair = self.paired && width >= 960;
        let status = self.session.delivery().status();
        let state = match status {
            Status::Conflict => "Conflict · original retained",
            Status::Failed => "Save failed",
            Status::Dirty => "Unsaved",
            Status::Saving => "Saving",
            Status::Saved => "Saved locally",
        };
        let mut bar = row()
            .flex_wrap()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(EDGE))
            .bg(rgb(PANEL))
            .child(heading(self.session.app().title).text_color(rgb(BLUE)))
            .child(
                label(state)
                    .flex_1()
                    .when(matches!(status, Status::Failed | Status::Conflict), |l| {
                        l.text_color(rgb(ERROR))
                    }),
            );
        if status == Status::Failed {
            bar = bar.child(self.button("Retry", Intent::Retry, false, true, self.touch, cx))
        }
        if self
            .session
            .app()
            .tabs
            .iter()
            .any(|t| self.session.app().composition(t.key) != Some(Composition::Flow))
        {
            bar = bar.child(self.button(
                if self.classic { "Adaptive" } else { "Classic" },
                Intent::Classic,
                false,
                true,
                self.touch,
                cx,
            ));
        }
        if width >= 960 {
            bar = bar.child(self.button("Pair views", Intent::Pair, pair, true, self.touch, cx))
        }
        bar = bar.child(self.button("Touch", Intent::Touch, self.touch, true, self.touch, cx));
        let env = Environment {
            width: if pair { width - 364 } else { width },
            height: height.saturating_sub(96),
            touch: self.touch,
            keyboard: true,
            text_percent: 100,
        };
        let mut panels = div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(div().flex_1().min_w_0().child(self.panel(env, 0, cx)));
        if pair {
            panels = panels.child(
                div()
                    .w(px(364.))
                    .border_l_1()
                    .border_color(rgb(EDGE))
                    .child(self.panel(
                        Environment {
                            width: 363,
                            touch: true,
                            ..env
                        },
                        1,
                        cx,
                    )),
            )
        }
        let footer = format!(
            "{}   ·   {} undo steps   ·   revision {}",
            if self.drag.is_some() {
                "Preview"
            } else {
                "Ready"
            },
            self.session.history(),
            self.session.delivery().revision()
        );
        let owner = cx.weak_entity();
        root.child(
            canvas(
                |_, _, _| (),
                move |_, _, w, _| {
                    w.on_mouse_event(move |e: &TouchDragEvent, phase, _, cx| {
                        if phase == DispatchPhase::Bubble && e.phase != TouchPhase::Started {
                            let _ = owner.update(cx, |s, cx| s.touch_motion(e, cx));
                        }
                    })
                },
            )
            .absolute()
            .size_0(),
        )
        .child(bar)
        .child(panels)
        .child(
            label(footer)
                .px_3()
                .py_2()
                .border_t_1()
                .border_color(rgb(EDGE)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Intent, Workspace};
    use crate::apps::*;
    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size};
    use omni::{Address, Capabilities, Memory, Session, delivery::Status};

    fn click(cx: &mut VisualTestContext, id: &'static str) {
        cx.run_until_parked();
        let pos = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("missing {id}"))
            .center();
        cx.simulate_click(pos, Modifiers::default());
        cx.run_until_parked();
    }
    #[gpui::test]
    fn paired_inspector(cx: &mut TestAppContext) {
        let store = Memory(None);
        let session = Session::connect(
            studio().check(Capabilities::FULL).unwrap(),
            tracks(),
            &store,
        )
        .unwrap();
        let (app, cx) = cx
            .add_window_view(|w, cx| Workspace::new(session, Box::new(store), false, true, w, cx));
        cx.simulate_resize(size(px(1120.), px(760.)));
        cx.run_until_parked();
        let at = cx.debug_bounds("scrub-0-cutoff").unwrap().center();
        let dest = at + point(px(42.), px(0.));
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(dest, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| {
            let s = &app.read(cx).session;
            assert_eq!(s.effective(1).unwrap().cutoff, 82);
            assert_eq!(s.snapshot().rows[0].cutoff, 62);
            assert_eq!(s.history(), 0)
        });
        cx.simulate_mouse_up(dest, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| {
            let s = &app.read(cx).session;
            assert_eq!(s.history(), 1);
            assert_eq!(s.delivery().durable(), 1);
        });
        cx.simulate_resize(size(px(390.), px(770.)));
        click(cx, "Touch");
        assert!(cx.debug_bounds("scrub-0-cutoff").is_none());
        click(cx, "Undo");
        cx.update(|_, cx| {
            let s = &app.read(cx).session;
            assert_eq!(s.history(), 0);
            assert_eq!(s.delivery().status(), Status::Saved);
            assert_eq!(s.row(1).unwrap().cutoff, 62);
        });
    }
    #[gpui::test]
    fn touch_direction_and_cancellation(cx: &mut TestAppContext) {
        use gpui::{TouchEvent, TouchId, TouchPhase::*};
        let store = Memory(None);
        let session = Session::connect(
            studio().check(Capabilities::FULL).unwrap(),
            tracks(),
            &store,
        )
        .unwrap();
        let (app, cx) = cx
            .add_window_view(|w, cx| Workspace::new(session, Box::new(store), true, false, w, cx));
        cx.simulate_resize(size(px(390.), px(560.)));
        cx.run_until_parked();
        let at = cx.debug_bounds("touch-0-cutoff").unwrap().center();
        let touch = |cx: &mut VisualTestContext, id, phase, x, y| {
            cx.simulate_event(TouchEvent {
                id: TouchId(id),
                phase,
                position: at + point(px(x), px(y)),
                ..Default::default()
            });
            cx.run_until_parked();
        };
        for (id, phase) in [(1, Cancelled), (2, Ended)] {
            touch(cx, id, Started, 0., 0.);
            touch(cx, id, Moved, 42., 1.);
            cx.update(|_, cx| {
                let s = &app.read(cx).session;
                assert_eq!(s.effective(1).unwrap().cutoff, 82);
                assert_eq!(s.snapshot().rows[0].cutoff, 62);
            });
            touch(cx, id, phase, 42., 1.);
            cx.update(|_, cx| {
                let s = &app.read(cx).session;
                assert!(s.active().is_empty());
                assert_eq!(s.history(), (id - 1) as usize);
            });
        }
        touch(cx, 3, Started, 0., 0.);
        touch(cx, 3, Moved, 1., -60.);
        touch(cx, 3, Ended, 80., -60.);
        cx.update(|_, cx| {
            let w = app.read(cx);
            assert!(w.scroll[0].offset().y < px(0.));
            assert_eq!(w.session.history(), 1);
            assert_eq!(w.session.row(1).unwrap().cutoff, 82);
        });
    }
    #[gpui::test]
    fn reply_editor_survives_reflow(cx: &mut TestAppContext) {
        let store = Memory(None);
        let session = Session::connect(
            inbox().check(Capabilities::FULL).unwrap(),
            messages(),
            &store,
        )
        .unwrap();
        let (app, cx) = cx
            .add_window_view(|w, cx| Workspace::new(session, Box::new(store), false, false, w, cx));
        cx.update(|w, cx| {
            app.update(cx, |s, cx| {
                s.dispatch(
                    Intent::Open(
                        Address {
                            row: 1,
                            field: "reply",
                        },
                        false,
                        false,
                    ),
                    w,
                    cx,
                )
            })
        });
        cx.run_until_parked();
        cx.simulate_input("Hello 😀");
        cx.simulate_resize(size(px(390.), px(440.)));
        cx.run_until_parked();
        cx.simulate_input("!");
        click(cx, "Done");
        cx.update(|_, cx| {
            let s = &app.read(cx).session;
            assert_eq!(s.row(1).unwrap().reply, "Hello 😀!");
            assert_eq!(s.delivery().durable(), 1)
        });
        cx.simulate_resize(size(px(390.), px(780.)));
        click(cx, "Invoke(1, \"mark\")");
        cx.update(|_, cx| assert!(app.read(cx).session.row(1).unwrap().ready));
    }

    #[gpui::test]
    fn compare_opens_the_same_record(cx: &mut TestAppContext) {
        let store = Memory(None);
        let session = Session::connect(
            studio().check(omni::Capabilities::FULL).unwrap(),
            tracks(),
            &store,
        )
        .unwrap();
        let (app, cx) = cx
            .add_window_view(|w, cx| Workspace::new(session, Box::new(store), false, false, w, cx));
        cx.simulate_resize(size(px(1120.), px(760.)));
        for (id, width) in [
            (r#"Tab("compare")"#, 1120.),
            (r#"Select(3, Some("sound"))"#, 390.),
        ] {
            cx.simulate_resize(size(px(width), px(760.)));
            cx.run_until_parked();
            let p = cx.debug_bounds(id).unwrap().center();
            cx.simulate_click(p, Modifiers::default());
        }
        cx.update(|_, cx| {
            let s = app.read(cx);
            assert_eq!(s.current, "sound");
            assert_eq!(s.session.selected(), Some(3));
            assert_eq!(s.session.history(), 0);
        })
    }

    #[gpui::test]
    fn adaptive_worklist_keeps_state_across_classic_and_phone(cx: &mut TestAppContext) {
        let store = Memory(None);
        let session = Session::connect(
            parcel::spec().check(Capabilities::FULL).unwrap(),
            parcel::seed(),
            &store,
        )
        .unwrap();
        let (app, cx) = cx
            .add_window_view(|w, cx| Workspace::new(session, Box::new(store), false, true, w, cx));
        cx.simulate_resize(size(px(1120.), px(800.)));
        click(cx, r#"Sort(Some("left"))"#);
        click(cx, r#"Sort(Some("left"))"#);
        click(cx, r#"Select(512, Some("pack"))"#);
        click(cx, r#"Invoke(512, "fill")"#);
        click(cx, r#"Invoke(512, "seal")"#);
        cx.run_until_parked();
        assert!(cx.debug_bounds(r#"Select(512, Some("pack"))"#).is_some());
        click(cx, "Classic");
        assert!(cx.debug_bounds(r#"Select(512, Some("pack"))"#).is_none());
        click(cx, "Classic");
        cx.simulate_resize(size(px(390.), px(800.)));
        cx.run_until_parked();
        assert!(cx.debug_bounds(r#"Select(512, Some("pack"))"#).is_none());
        click(cx, r#"Tab("queue")"#);
        assert!(cx.debug_bounds(r#"Select(512, Some("pack"))"#).is_some());
        cx.update(|_, cx| {
            let state = app.read(cx);
            assert_eq!(state.session.selected(), Some(512));
            assert_eq!(state.session.history(), 2);
            assert_eq!(state.orders["queue"].page, 42);
        });
    }
}
