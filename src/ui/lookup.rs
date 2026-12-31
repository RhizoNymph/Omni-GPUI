use super::*;

const PAGE: usize = 12;

#[derive(Default, Clone, Copy)]
pub(super) struct Order {
    pub(super) page: usize,
    pub(super) field: Option<Key>,
    pub(super) descending: bool,
}

impl Order {
    pub(super) fn sort(&mut self, field: Option<Key>) {
        self.descending = self.field == field && !self.descending;
        self.field = field;
        self.page = 0;
    }
    pub(super) fn follow_selection<R: Record>(&mut self, session: &Session<R>) {
        if let Some(index) = self
            .records(session)
            .iter()
            .position(|row| Some(row.id()) == session.selected())
        {
            self.page = index / PAGE;
        }
    }
    fn records<'a, R: Record>(&self, session: &'a Session<R>) -> Vec<&'a R> {
        let mut rows: Vec<_> = session.rows().iter().collect();
        let app = session.app();
        let qty = self.field.and_then(|key| app.quantity(key).ok());
        let text = self.field.and_then(|key| app.text(key).ok());
        rows.sort_by(|a, b| {
            let order = if let Some(q) = qty {
                (q.get)(a).cmp(&(q.get)(b))
            } else if let Some(p) = text {
                (p.get)(a).cmp((p.get)(b))
            } else {
                a.label().cmp(b.label())
            };
            (if self.descending {
                order.reverse()
            } else {
                order
            })
            .then_with(|| a.id().cmp(&b.id()))
        });
        rows
    }
}
impl<R: Record> Workspace<R> {
    pub(super) fn lookup(
        &self,
        fields: &'static [Key],
        open: Key,
        view: View,
        touch: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = self
            .orders
            .get(self.order_key())
            .copied()
            .unwrap_or_default();
        let rows = state.records(&self.session);
        let app = self.session.app();
        let columns = view == View::Columns;
        let last = rows.len().saturating_sub(1) / PAGE;
        let page = state.page.min(last);
        let start = page * PAGE;
        let end = (start + PAGE).min(rows.len());
        let mut list = column().gap_1();
        if last > 0 {
            let mut nav = row().flex_wrap().justify_between();
            for (title, index, enabled) in [
                ("First", 0, page > 0),
                ("Prev", page.saturating_sub(1), page > 0),
                ("Next", page + 1, page < last),
                ("Last", last, page < last),
            ] {
                if title == "Next" {
                    nav = nav.child(label(format!("{}–{} / {}", start + 1, end, rows.len())))
                }
                nav = nav.child(
                    self.button(title, Intent::Page(title, index), false, enabled, touch, cx)
                        .bg(rgb(BG)),
                );
            }
            list = list.child(nav);
        }
        let caption = |k: Key| {
            app.quantity(k)
                .map(|q| q.label)
                .unwrap_or_else(|_| app.text(k).unwrap().label)
        };
        let mut headings = row().flex_wrap().gap_1();
        for field in std::iter::once(None).chain(fields.iter().copied().map(Some)) {
            let active = state.field == field;
            let arrow = if !active {
                ""
            } else if state.descending {
                " ↓"
            } else {
                " ↑"
            };
            let name = format!("{}{arrow}", field.map(caption).unwrap_or("Name"));
            headings = headings.child(
                self.button(name, Intent::Sort(field), active, true, touch, cx)
                    .when(columns, |b| b.flex_1().min_w_0().justify_start())
                    .when(!columns, |b| b.px_1()),
            );
        }
        list = list.child(headings);
        for rec in &rows[start..end] {
            let selected = self.session.selected() == Some(rec.id());
            let mut description = rec.label().to_string();
            let mut cells = row().flex_1().min_w_0().gap_1().child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(rgb(BLUE))
                    .child(rec.label().to_owned()),
            );
            let mut summary = Vec::new();
            for &field in fields {
                let value = if let Ok(q) = app.quantity(field) {
                    format!("{} {}", (q.get)(rec), q.scale.unit)
                } else {
                    (app.text(field).unwrap().get)(rec).to_string()
                };
                let value = if value.is_empty() {
                    "—".to_owned()
                } else {
                    value
                };
                let text = format!("{} · {value}", caption(field));
                description.push_str(&format!(", {text}"));
                summary.push(text);
                cells = cells.child(div().flex_1().min_w_0().truncate().child(value));
            }
            let content = if columns {
                cells
            } else {
                column()
                    .flex_1()
                    .min_w_0()
                    .child(heading(rec.label().to_owned()).text_color(rgb(BLUE)))
                    .child(label(summary.join("    ")))
            };
            let b = self
                .button(
                    "",
                    Intent::Select(rec.id(), Some(open)),
                    selected,
                    true,
                    touch,
                    cx,
                )
                .aria_label(description)
                .w_full()
                .justify_start()
                .gap_0()
                .py_1()
                .when(!selected, |b| b.bg(rgb(BG)))
                .child(content);
            list = list.child(b)
        }
        list.into_any_element()
    }
}
