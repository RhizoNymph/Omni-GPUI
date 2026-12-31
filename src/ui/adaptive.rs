//! GPUI presentations for the semantic plans in omni::composition.
//! No application, route, label or field names participate in dispatch.
use super::*;
use omni::{Composition, Group, Presentation};

const INK: u32 = 0x292722;
const PAPER: u32 = 0xf5f0e4;
const RUST: u32 = 0x9b452c;
const LILAC: u32 = 0xc2b4ff;
const DIM: u32 = 0x69645b;

fn title(s: impl Into<SharedString>, sz: f32) -> Div {
    div()
        .text_size(px(sz))
        .line_height(px(sz * 1.25))
        .font_weight(FontWeight::SEMIBOLD)
        .child(s.into())
}
fn eyebrow(s: &str, color: u32) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(17.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(color))
        .child(s.to_uppercase())
}
fn serif(s: &str, sz: f32) -> Div {
    div()
        .font_family("IBM Plex Serif")
        .text_size(px(sz))
        .line_height(px(sz * 1.4))
        .whitespace_normal()
        .min_w_0()
        .w_full()
        .child(s.to_owned())
}
fn plot(data: Vec<i32>, height: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            if data.is_empty() {
                return;
            }
            let min = *data.iter().min().unwrap();
            let max = *data.iter().max().unwrap();
            let map = |v: i32| {
                if max == min {
                    0.5
                } else {
                    max.abs_diff(v) as f32 / max.abs_diff(min) as f32
                }
            };
            let h = b.size.height - px(16.);
            let y = |v: i32| b.top() + px(8.) + h * map(v);
            let x =
                |i: usize| b.left() + b.size.width * (i as f32 / (data.len() - 1).max(1) as f32);
            for i in 0..=4 {
                let f = i as f32 / 4.;
                w.paint_quad(fill(
                    Bounds::new(
                        point(b.left(), b.top() + px(8.) + h * f),
                        size(b.size.width, px(1.)),
                    ),
                    rgb(0x293743),
                ));
                w.paint_quad(fill(
                    Bounds::new(
                        point(b.left() + b.size.width * f, b.top()),
                        size(px(1.), b.size.height),
                    ),
                    rgb(0x23313b),
                ));
            }
            let baseline = y(0.clamp(min, max));
            if min < 0 && max > 0 {
                w.paint_quad(fill(
                    Bounds::new(point(b.left(), baseline), size(b.size.width, px(1.))),
                    rgb(0x77959d),
                ));
            }
            let mut stroke = PathBuilder::stroke(px(2.5));
            let mut area = PathBuilder::fill();
            area.move_to(point(x(0), baseline));
            for (i, &v) in data.iter().enumerate() {
                let p = point(x(i), y(v));
                area.line_to(p);
                if i == 0 {
                    stroke.move_to(p)
                } else {
                    stroke.line_to(p)
                }
            }
            area.line_to(point(b.right(), baseline));
            area.close();
            if let Ok(p) = area.build() {
                w.paint_path(p, rgba(0x58d9ba27));
            }
            if let Ok(p) = stroke.build() {
                w.paint_path(p, rgb(SIGNAL));
            }
            if data.len() <= 60 {
                for (i, &v) in data.iter().enumerate() {
                    w.paint_quad(fill(
                        Bounds::new(point(x(i) - px(2.), y(v) - px(2.)), size(px(4.), px(4.))),
                        rgb(0xc4ffec),
                    ));
                }
            }
        },
    )
    .w_full()
    .h(px(height))
}

pub(super) struct Surface<'a, R> {
    pub ui: &'a Workspace<R>,
    pub record: &'a R,
    pub plan: Presentation,
    pub number: u64,
    pub env: Environment,
}
impl<R: Record> Surface<'_, R> {
    fn task(&self, t: &Task<R>, cx: &mut Context<Workspace<R>>) -> AnyElement {
        self.ui
            .render_task(t, self.record, self.plan.layout, self.number, cx)
    }
    fn action(&self, key: Key, accent: u32, cx: &mut Context<Workspace<R>>) -> Div {
        let command = self.ui.session.app().command(key).unwrap();
        let ready = (command.available)(self.record);
        let active = ready.is_ok();
        let b = self
            .ui
            .button(
                command.label,
                Intent::Invoke(self.record.id(), key),
                false,
                active,
                self.env.touch,
                cx,
            )
            .min_h(px(if self.env.touch { 44. } else { 38. }))
            .px_4()
            .when(active, |b| {
                b.bg(rgb(accent))
                    .text_color(rgb(BG))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(!active, |b| b.border_color(rgb(0x666b73)));
        row().flex_wrap().child(b).children(ready.err().map(label))
    }
    fn columns(&self, left: Div, right: Div) -> Div {
        let width = self.plan.secondary;
        if width == 0 {
            column().gap_3().child(left).child(right)
        } else {
            div()
                .flex()
                .gap_4()
                .child(left.flex_1().min_w_0())
                .child(right.w(px(width as f32)).flex_shrink_0())
        }
    }
    fn metrics(&self, g: &Group<R>, cx: &mut Context<Workspace<R>>) -> Div {
        let mut readings = row().flex_wrap().gap_4();
        for task in &g.tasks {
            if let Task::Inspect(key) = task {
                let q = self.ui.session.app().quantity(key).unwrap();
                let value = (q.get)(self.record);
                let color = if value < 0 { ERROR } else { SIGNAL };
                readings = readings.child(
                    column()
                        .flex_1()
                        .min_w(px(106.))
                        .gap_1()
                        .child(eyebrow(q.label, SUB))
                        .child(
                            row()
                                .items_baseline()
                                .child(
                                    title(
                                        value.to_string(),
                                        if self.env.width < 480 { 30. } else { 40. },
                                    )
                                    .text_color(rgb(color)),
                                )
                                .child(label(q.scale.unit)),
                        ),
                );
            }
        }
        let mut graph = column()
            .gap_4()
            .rounded_lg()
            .bg(rgb(0x101a22))
            .border_1()
            .border_color(rgb(0x2a3d46))
            .p_4()
            .child(heading(g.label))
            .child(readings);
        for t in &g.tasks {
            if let Task::Trend {
                label: name,
                unit,
                samples,
            } = t
            {
                let data = samples(self.record);
                if data.is_empty() {
                    graph = graph.child(self.task(t, cx));
                    continue;
                }
                let range = format!(
                    "{} to {} {unit}",
                    data.iter().min().unwrap(),
                    data.iter().max().unwrap()
                );
                let mut axis = row().justify_between();
                let count = data.len();
                if count >= 5 {
                    for tick in 0..=4 {
                        axis = axis.child(label(format!("{:02}", ((count - 1) * tick + 2) / 4)));
                    }
                }
                let height = if self.plan.secondary > 0 {
                    (self.env.height as f32 * 0.39).clamp(155., 340.)
                } else {
                    128.
                };
                graph = graph.child(
                    column()
                        .gap_2()
                        .child(
                            row()
                                .justify_between()
                                .flex_wrap()
                                .child(label(*name))
                                .child(label(range).text_color(rgb(SIGNAL))),
                        )
                        .child(plot(data, height))
                        .when(count >= 5, |b| b.child(axis)),
                );
            }
        }
        graph
    }
    fn controls(&self, g: &Group<R>, cx: &mut Context<Workspace<R>>) -> Div {
        let mut controls = column()
            .gap_3()
            .bg(rgb(PANEL))
            .rounded_lg()
            .p_4()
            .child(heading(g.label));
        for t in &g.tasks {
            let (kind, k) = t.identity();
            let block = div().id(format!("{kind}-{k}"));
            controls = controls.child(match t {
                Task::Invoke(key) => block.child(self.action(key, SIGNAL, cx)),
                Task::Adjust(_) => block
                    .border_b_1()
                    .border_color(rgb(EDGE))
                    .pb_2()
                    .child(self.task(t, cx)),
                _ => block.child(self.task(t, cx)),
            })
        }
        controls
    }
    fn monitor(&self, groups: &[Group<R>], signal: Key, cx: &mut Context<Workspace<R>>) -> Div {
        let mut page = column().gap_4();
        let mut graph = column();
        let mut controls = column().gap_3();
        for g in groups {
            if g.key == signal {
                graph = self.metrics(g, cx)
            } else if matches!(g.tasks.as_slice(), [Task::Browse]) {
                let series = groups
                    .iter()
                    .find(|item| item.key == signal)
                    .and_then(|item| {
                        item.tasks.iter().find_map(|t| {
                            if let Task::Trend { samples, .. } = t {
                                Some(*samples)
                            } else {
                                None
                            }
                        })
                    });
                let rows = self.ui.session.rows();
                if let Some(samples) = series
                    && rows.len() > 1
                    && rows.len() <= self.plan.preview_capacity
                {
                    let mut choices = row();
                    for rec in rows {
                        let selected = rec.id() == self.record.id();
                        let rec = if selected { self.record } else { rec };
                        let b = self
                            .ui
                            .button(
                                "",
                                Intent::Select(rec.id(), None),
                                selected,
                                true,
                                self.env.touch,
                                cx,
                            )
                            .aria_label(rec.label().to_owned())
                            .flex_1()
                            .min_w_0()
                            .h(px(64.))
                            .gap_3()
                            .px_3()
                            .when(selected, |b| b.border_color(rgb(SIGNAL)).bg(rgb(0x1d3538)))
                            .child(
                                heading(rec.label().to_owned())
                                    .truncate()
                                    .max_w(relative(0.54)),
                            )
                            .child(div().flex_1().min_w_0().child(plot(samples(rec), 38.)));
                        choices = choices.child(b);
                    }
                    page = page.child(choices);
                } else {
                    page = page.child(
                        row()
                            .flex_wrap()
                            .gap_3()
                            .child(eyebrow(g.label, SIGNAL))
                            .child(self.task(&g.tasks[0], cx)),
                    );
                }
            } else {
                controls = controls.child(div().id(g.key).child(self.controls(g, cx)))
            }
        }
        page.child(self.columns(graph, controls))
    }
    fn work_detail(&self, groups: &[Group<R>], cx: &mut Context<Workspace<R>>) -> Div {
        let mut panel = column()
            .bg(rgb(0x232532))
            .rounded_lg()
            .gap_3()
            .p_4()
            .child(title(self.record.label().to_owned(), 26.).text_color(rgb(LILAC)));
        for g in groups {
            let mut block = column()
                .gap_2()
                .border_t_1()
                .border_color(rgb(0x424557))
                .pt_3()
                .child(eyebrow(g.label, 0xc5c7d7));
            for task in &g.tasks {
                let (kind, key) = task.identity();
                let wrap = div().id(format!("{kind}-{key}"));
                block = block.child(match task {
                    Task::Passage(k) => {
                        let field = self.ui.session.app().text(k).unwrap();
                        let value = (field.get)(self.record);
                        wrap.child(
                            row().child(label(field.label).flex_1()).child(
                                self.ui
                                    .button(
                                        value.to_owned(),
                                        Intent::Open(
                                            Address {
                                                row: self.record.id(),
                                                field: k,
                                            },
                                            false,
                                            true,
                                        ),
                                        false,
                                        true,
                                        self.env.touch,
                                        cx,
                                    )
                                    .bg(rgb(0x303343)),
                            ),
                        )
                    }
                    Task::Invoke(k) => wrap.child(self.action(k, LILAC, cx)),
                    _ => wrap.child(self.task(task, cx)),
                });
            }
            panel = panel.child(div().id(g.key).child(block))
        }
        panel
    }
    fn index(&self, g: &Group<R>, cx: &mut Context<Workspace<R>>) -> Div {
        column()
            .gap_3()
            .child(
                row().child(title(g.label, 20.)).child(
                    label(self.ui.session.rows().len().to_string())
                        .bg(rgb(EDGE))
                        .px_2()
                        .rounded_md(),
                ),
            )
            .child(self.task(&g.tasks[0], cx))
    }
    fn worklist(&self, list: Key, detail: Key, cx: &mut Context<Workspace<R>>) -> Div {
        let app = self.ui.session.app();
        let index = &app.tabs.iter().find(|t| t.key == list).unwrap().groups[0];
        let record = &app.tabs.iter().find(|t| t.key == detail).unwrap().groups;
        if self.plan.secondary > 0 {
            self.columns(self.index(index, cx), self.work_detail(record, cx))
        } else if self.ui.current == list {
            self.index(index, cx)
        } else {
            self.work_detail(record, cx)
        }
    }
    fn paper(&self, g: &Group<R>, source: bool, cx: &mut Context<Workspace<R>>) -> Div {
        let mut page = column()
            .gap_3()
            .p_4()
            .rounded_sm()
            .when(!source, |b| b.bg(rgb(PAPER)).text_color(rgb(INK)))
            .when(source, |b| b.bg(rgb(0x262726)).text_color(rgb(0xe9e4d8)))
            .child(eyebrow(g.label, if source { 0xe0bb8c } else { RUST }));
        let mut first = true;
        for task in &g.tasks {
            let (kind, key) = task.identity();
            let block = div().id(format!("{kind}-{key}"));
            let item = match task {
                Task::Passage(k) | Task::Compose(k) => {
                    let field = self.ui.session.app().text(k).unwrap();
                    let text = (field.get)(self.record);
                    let readonly = matches!(task, Task::Passage(_));
                    let target = Address {
                        row: self.record.id(),
                        field: k,
                    };
                    let color = if source { 0xe9e4d8 } else { INK };
                    let sz = if source {
                        17.
                    } else if first && self.env.width >= 700 {
                        28.
                    } else if first {
                        22.
                    } else {
                        17.
                    };
                    first = false;
                    let display = if text.is_empty() {
                        if readonly { "—" } else { "Write here…" }
                    } else {
                        text
                    };
                    let b = self
                        .ui
                        .button(
                            "",
                            Intent::Open(target, false, readonly),
                            false,
                            true,
                            self.env.touch,
                            cx,
                        )
                        .aria_label(format!("{} · {display}", field.label))
                        .w_full()
                        .px_0()
                        .py_1()
                        .border_color(rgb(if source { 0x262726 } else { PAPER }))
                        .rounded_none()
                        .bg(rgb(if source { 0x262726 } else { PAPER }))
                        .text_color(rgb(color))
                        .child(serif(display, sz));
                    block.child(
                        column()
                            .gap_1()
                            .child(label(field.label).text_color(rgb(if source {
                                0xb4afa1
                            } else {
                                DIM
                            })))
                            .child(b),
                    )
                }
                Task::Inspect(k) => {
                    let q = self.ui.session.app().quantity(k).unwrap();
                    let v = (q.get)(self.record);
                    block.child(
                        row()
                            .justify_between()
                            .pt_2()
                            .border_t_1()
                            .border_color(rgb(0xd4c9b5))
                            .child(label(q.label).text_color(rgb(DIM)))
                            .child(
                                heading(format!("{v} {}", q.scale.unit))
                                    .text_color(rgb(if v < 0 { RUST } else { 0x246350 })),
                            ),
                    )
                }
                Task::Invoke(k) => {
                    let cmd = self.ui.session.app().command(k).unwrap();
                    let available = (cmd.available)(self.record);
                    block.child(
                        row()
                            .flex_wrap()
                            .child(
                                self.ui
                                    .button(
                                        cmd.label,
                                        Intent::Invoke(self.record.id(), k),
                                        false,
                                        available.is_ok(),
                                        self.env.touch,
                                        cx,
                                    )
                                    .bg(rgb(INK))
                                    .text_color(rgb(PAPER))
                                    .px_4()
                                    .rounded_sm()
                                    .min_h(px(40.)),
                            )
                            .children(available.err().map(|s| label(s).text_color(rgb(RUST)))),
                    )
                }
                _ => block
                    .p_2()
                    .bg(rgb(PANEL))
                    .text_color(rgb(TEXT))
                    .child(self.task(task, cx)),
            };
            page = page.child(item);
        }
        page
    }
    fn reading(
        &self,
        groups: &[Group<R>],
        lead: Key,
        review: bool,
        cx: &mut Context<Workspace<R>>,
    ) -> Div {
        let mut left = column().gap_3();
        let mut right = column().gap_3();
        for g in groups {
            let block = div().id(g.key);
            if g.key == lead {
                left = left.child(block.child(if review {
                    self.index(g, cx)
                } else {
                    self.paper(g, true, cx)
                }))
            } else if matches!(g.tasks.as_slice(), [Task::Browse]) {
                left = left.child(
                    block.child(
                        column()
                            .gap_2()
                            .child(eyebrow(g.label, 0xe0bb8c))
                            .child(self.task(&g.tasks[0], cx)),
                    ),
                )
            } else {
                right = right.child(block.child(self.paper(g, false, cx)))
            }
        }
        self.columns(left, right)
    }
    pub(super) fn render(&self, cx: &mut Context<Workspace<R>>) -> Div {
        use Composition::*;
        let w = self.ui;
        let app = w.session.app();
        let tab = app.tabs.iter().find(|t| t.key == w.current).unwrap();
        let reading = matches!(self.plan.kind, Manuscript { .. } | Review { .. });
        let mut nav = row().flex_wrap();
        let combined = matches!(self.plan.kind, Worklist { .. })
            && self.plan.secondary > 0
            && app.tabs.len() == 2;
        for t in &app.tabs {
            if combined {
                nav = nav.child(eyebrow(t.label, if t.key == tab.key { LILAC } else { SUB }));
                if t.key == app.tabs[0].key {
                    nav = nav.child(label("/"))
                }
                continue;
            }
            nav = nav.child(w.button(
                t.label,
                Intent::Tab(t.key),
                t.key == tab.key,
                true,
                self.env.touch,
                cx,
            ))
        }
        nav = nav.child(div().flex_1()).child(w.button(
            "Undo",
            Intent::Undo,
            false,
            w.session.history() > 0,
            self.env.touch,
            cx,
        ));
        let mut page = column().gap_4().child(nav);
        if reading {
            page = page.child(
                serif(
                    self.record.label(),
                    if self.env.width < 500 { 29. } else { 40. },
                )
                .text_color(rgb(PAPER))
                .border_b_1()
                .border_color(rgb(0x635e53))
                .pb_2(),
            );
        }
        page.child(match self.plan.kind {
            Conversation => {
                let mut thread = column().gap_3();
                let mut context = column().gap_3();
                for g in &tab.groups {
                    let mut block = column()
                        .id(g.key)
                        .p_3()
                        .gap_2()
                        .bg(rgb(PANEL))
                        .rounded_lg()
                        .child(eyebrow(g.label, SIGNAL));
                    // Keep consecutive decisions side by side, while preserving declaration order.
                    let command = |t: &Task<R>| matches!(t, Task::Invoke(_));
                    for chunk in g.tasks.chunk_by(|a, b| command(a) && command(b)) {
                        if command(&chunk[0]) {
                            let mut actions = row().flex_wrap();
                            for t in chunk {
                                if let Task::Invoke(k) = t {
                                    actions = actions.child(self.action(k, SIGNAL, cx));
                                }
                            }
                            block = block.child(actions);
                            continue;
                        }
                        let task = &chunk[0];
                        let (kind, key) = task.identity();
                        let wrap = div().id(format!("{kind}-{key}"));
                        block = block.child(match task {
                            Task::History { events, .. } => {
                                // Reserve room for the composer and review actions when the log grows.
                                let height = self.env.height.saturating_sub(492).clamp(156, 420);
                                wrap.child(label("Latest first")).child(w.history(
                                    self.record.id(),
                                    events(self.record),
                                    height,
                                ))
                            }
                            _ => wrap.child(self.task(task, cx)),
                        });
                    }
                    if g.tasks
                        .iter()
                        .any(|t| matches!(t, Task::History { .. } | Task::Invoke(_)))
                    {
                        thread = thread.child(block)
                    } else {
                        context = context.child(block)
                    }
                }
                if self.plan.secondary > 0 {
                    self.columns(thread, context)
                } else {
                    column().gap_3().child(context).child(thread)
                }
            }
            Sequencer => {
                let mut main = column().gap_3();
                let mut tools = row().flex_wrap().gap_4();
                for g in &tab.groups {
                    let mut group = column().id(g.key).gap_2().child(eyebrow(g.label, 0xffbd70));
                    for t in &g.tasks {
                        let (k, f) = t.identity();
                        group = group.child(div().id(format!("{k}-{f}")).child(self.task(t, cx)))
                    }
                    if g.tasks.iter().any(|t| matches!(t, Task::Sequence { .. })) {
                        main = main.child(group)
                    } else {
                        tools = tools.child(group.flex_1().min_w(px(260.)))
                    }
                }
                column().gap_4().child(tools).child(main)
            }
            Monitor { signal } => self.monitor(&tab.groups, signal, cx),
            Worklist { list, detail } => self.worklist(list, detail, cx),
            Manuscript { source } => self.reading(&tab.groups, source, false, cx),
            Review { index } => self.reading(&tab.groups, index, true, cx),
            Comparisons => {
                let mut left = column().gap_3();
                let mut right = column().gap_3();
                for (i, g) in tab.groups.iter().enumerate() {
                    let block = div().id(g.key).child(self.controls(g, cx));
                    if i % 2 == 0 || self.plan.secondary == 0 {
                        left = left.child(block)
                    } else {
                        right = right.child(block)
                    }
                }
                self.columns(left, right)
            }
            Flow => unreachable!(),
        })
    }
}
