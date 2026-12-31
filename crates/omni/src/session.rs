use crate::{Checked, Key, Record, Result, delivery::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document<R> {
    pub app: String,
    pub version: u32,
    pub revision: u64,
    pub rows: Vec<R>,
}
impl<R: Record> Document<R> {
    pub fn encode(&self) -> Result<String> {
        serde_json::to_string(self).map_err(|e| e.to_string())
    }
    pub fn decode(json: &str) -> Result<Self> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }
}
pub struct Write<R> {
    pub ticket: Ticket,
    pub expected: u64,
    pub document: Document<R>,
}
pub trait Connector<R: Record> {
    fn load(&self) -> Result<Option<Document<R>>>;
    fn store(&mut self, write: &Write<R>) -> Receipt;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Address {
    pub row: u64,
    pub field: Key,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edit(u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    pub edit: Edit,
    pub target: Address,
    pub surface: u64,
    pub value: i32,
}

pub struct Session<R> {
    app: Checked<R>,
    rows: Vec<R>,
    selected: Option<u64>,
    active: Vec<Preview>,
    next: u64,
    history: Vec<R>,
    delivery: Delivery,
}
impl<R: Record> Session<R> {
    pub fn connect(app: Checked<R>, seed: Vec<R>, source: &dyn Connector<R>) -> Result<Self> {
        let (rows, revision) = match source.load()? {
            Some(doc) if doc.app == app.key && doc.version == app.version => {
                (doc.rows, doc.revision)
            }
            Some(_) => return Err("Incompatible document. Original retained.".into()),
            None => (seed, 0),
        };
        let mut ids = BTreeSet::new();
        for row in &rows {
            if !ids.insert(row.id()) {
                return Err("Duplicate record ID".into());
            }
            app.validate(row)?;
        }
        Ok(Self {
            app,
            selected: rows.first().map(Record::id),
            rows,
            active: vec![],
            next: 0,
            history: vec![],
            delivery: Delivery::loaded(revision),
        })
    }
    pub fn app(&self) -> &Checked<R> {
        &self.app
    }
    pub fn rows(&self) -> &[R] {
        &self.rows
    }
    pub fn row(&self, id: u64) -> Result<&R> {
        self.rows
            .iter()
            .find(|r| r.id() == id)
            .ok_or_else(|| format!("Missing record {id}"))
    }
    pub fn selected(&self) -> Option<u64> {
        self.selected
    }
    pub fn delivery(&self) -> Delivery {
        self.delivery
    }
    pub fn history(&self) -> usize {
        self.history.len()
    }
    pub fn active(&self) -> &[Preview] {
        &self.active
    }
    pub fn select(&mut self, id: u64) -> Result<()> {
        self.row(id)?;
        if self.selected != Some(id) {
            self.active.clear();
            self.selected = Some(id)
        }
        Ok(())
    }
    pub fn effective(&self, id: u64) -> Result<R> {
        let mut row = self.row(id)?.clone();
        for p in self.active.iter().filter(|p| p.target.row == id) {
            let q = self.app.quantity(p.target.field)?;
            q.set.ok_or("Read only")?(&mut row, p.value)
        }
        Ok(row)
    }
    pub fn begin(&mut self, target: Address, surface: u64) -> Result<Edit> {
        if self.active.iter().any(|p| p.target == target) {
            return Err("Already being edited".into());
        }
        let q = self.app.quantity(target.field)?;
        q.set.ok_or("Read only")?;
        let value = (q.get)(self.row(target.row)?);
        self.next = self.next.checked_add(1).ok_or("Edit limit reached")?;
        let edit = Edit(self.next);
        self.active.push(Preview {
            edit,
            target,
            surface,
            value,
        });
        Ok(edit)
    }
    fn index(&self, edit: Edit) -> Result<usize> {
        self.active
            .iter()
            .position(|p| p.edit == edit)
            .ok_or("Expired gesture".into())
    }
    pub fn preview(&mut self, edit: Edit, value: i32) -> Result<()> {
        let index = self.index(edit)?;
        let target = self.active[index].target;
        let mut row = self.effective(target.row)?;
        self.apply_number(&mut row, target, value)?;
        self.active[index].value = value;
        Ok(())
    }
    pub fn cancel(&mut self, edit: Edit) -> Result<()> {
        let i = self.index(edit)?;
        self.active.remove(i);
        Ok(())
    }
    pub fn interrupt(&mut self, surface: u64) {
        self.active.retain(|p| p.surface != surface)
    }
    fn apply_number(&self, row: &mut R, target: Address, value: i32) -> Result<()> {
        let q = self.app.quantity(target.field)?;
        if !q.scale.contains(value) {
            return Err(format!(
                "Expected {}–{} {}, step {}",
                q.scale.min, q.scale.max, q.scale.unit, q.scale.step
            ));
        }
        q.set.ok_or("Read only")?(row, value);
        if row.id() != target.row || (q.get)(row) != value {
            return Err("Invalid field mapping".into());
        }
        self.app.validate(row)
    }
    pub fn commit(&mut self, edit: Edit) -> Result<()> {
        let i = self.index(edit)?;
        let p = self.active[i];
        let mut row = self.row(p.target.row)?.clone();
        self.apply_number(&mut row, p.target, p.value)?;
        self.publish(p.target.row, row)?;
        self.active.remove(i);
        Ok(())
    }
    pub fn set(&mut self, target: Address, value: i32) -> Result<()> {
        self.idle(target.row)?;
        let mut row = self.row(target.row)?.clone();
        self.apply_number(&mut row, target, value)?;
        self.publish(target.row, row)
    }
    fn idle(&self, id: u64) -> Result<()> {
        if self.active.iter().any(|p| p.target.row == id) {
            Err("Finish the active edit first".into())
        } else {
            Ok(())
        }
    }
    pub fn compose(&mut self, target: Address, original: &str, text: String) -> Result<()> {
        self.idle(target.row)?;
        let mut row = self.row(target.row)?.clone();
        let p = self.app.text(target.field)?;
        if (p.get)(&row) != original {
            return Err("Draft changed elsewhere".into());
        }
        p.set.ok_or("Read only")?(&mut row, text);
        self.publish(target.row, row)
    }
    pub fn change_pattern(&mut self, target: Address, change: crate::media::Change) -> Result<()> {
        self.idle(target.row)?;
        let mut row = self.row(target.row)?.clone();
        let (get, edit) = self
            .app
            .tasks()
            .find_map(|t| match *t {
                crate::Task::Sequence { key, get, edit, .. } if key == target.field => {
                    Some((get, edit))
                }
                _ => None,
            })
            .ok_or("Unknown sequence")?;
        let mut expected = get(&row).clone();
        expected.change(change)?;
        *edit(&mut row) = expected.clone();
        if get(&row) != &expected {
            return Err("Invalid pattern mapping".into());
        }
        self.publish(target.row, row)
    }
    pub fn invoke(&mut self, id: u64, key: Key) -> Result<()> {
        self.idle(id)?;
        let mut row = self.row(id)?.clone();
        let cmd = self.app.command(key)?;
        (cmd.available)(&row)?;
        (cmd.apply)(&mut row)?;
        self.publish(id, row)
    }
    fn publish(&mut self, id: u64, row: R) -> Result<()> {
        if id != row.id() {
            return Err("Record identity changed".into());
        }
        self.app.validate(&row)?;
        let old = self
            .rows
            .iter_mut()
            .find(|r| r.id() == id)
            .ok_or("Missing record")?;
        if *old != row {
            self.delivery.changed()?;
            self.history.push(std::mem::replace(old, row));
        }
        Ok(())
    }
    pub fn undo(&mut self) -> Result<()> {
        if !self.active.is_empty() {
            return Err("Finish the active edit first".into());
        }
        let saved = self.history.last().ok_or("Nothing to undo")?;
        let dest = self
            .rows
            .iter_mut()
            .find(|r| r.id() == saved.id())
            .ok_or("Missing record")?;
        self.delivery.changed()?;
        *dest = self.history.pop().unwrap();
        Ok(())
    }
    pub fn snapshot(&self) -> Document<R> {
        Document {
            app: self.app.key.into(),
            version: self.app.version,
            revision: self.delivery.revision(),
            rows: self.rows.clone(),
        }
    }
    pub fn retry(&mut self) {
        self.delivery.retry()
    }
    pub fn next_write(&mut self) -> Option<Write<R>> {
        let ticket = self.delivery.start()?;
        Some(Write {
            ticket,
            expected: self.delivery.durable(),
            document: self.snapshot(),
        })
    }
    pub fn acknowledge(&mut self, ticket: Ticket, r: Receipt) -> bool {
        self.delivery.finish(ticket, r)
    }
    pub fn flush(&mut self, source: &mut dyn Connector<R>) {
        if let Some(write) = self.next_write() {
            self.acknowledge(write.ticket, source.store(&write));
        }
    }
}

#[derive(Default)]
pub struct Memory<R>(pub Option<Document<R>>);
impl<R: Record> Connector<R> for Memory<R> {
    fn load(&self) -> Result<Option<Document<R>>> {
        Ok(self.0.clone())
    }
    fn store(&mut self, w: &Write<R>) -> Receipt {
        if self.0.as_ref().map_or(0, |d| d.revision) != w.expected {
            return Receipt::Conflict;
        }
        self.0 = Some(w.document.clone());
        Receipt::Saved
    }
}
