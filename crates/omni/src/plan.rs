use crate::{Key, Result};
use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashSet;

pub trait Record: Clone + Eq + Serialize + DeserializeOwned + 'static {
    fn id(&self) -> u64;
    fn label(&self) -> &str;
    fn validate(&self) -> Result<()> {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale {
    pub min: i32,
    pub max: i32,
    pub step: u32,
    pub unit: Key,
}
impl Scale {
    pub fn valid(self) -> bool {
        self.max > self.min
            && self.step != 0
            && self.max.abs_diff(self.min).is_multiple_of(self.step)
    }
    pub fn contains(self, x: i32) -> bool {
        self.valid()
            && (self.min..=self.max).contains(&x)
            && x.abs_diff(self.min).is_multiple_of(self.step)
    }
    /// Halfway values round upward. Intermediate products fit i64 for any i32 input.
    pub fn snap(self, x: i64) -> i32 {
        assert!(self.valid());
        let min = i64::from(self.min);
        let step = i64::from(self.step);
        let offset = x.clamp(min, self.max.into()) - min;
        (min + (offset + step / 2) / step * step) as i32
    }
    pub fn fraction(self, x: i32) -> f32 {
        self.snap(x.into()).abs_diff(self.min) as f32 / self.max.abs_diff(self.min) as f32
    }
    pub fn position(self, f: f32) -> i32 {
        self.snap(
            (f64::from(self.min)
                + f64::from(f.clamp(0., 1.)) * f64::from(self.max.abs_diff(self.min)))
            .round() as i64,
        )
    }
}

#[derive(Clone)]
pub struct Quantity<R> {
    pub key: Key,
    pub label: Key,
    pub scale: Scale,
    pub get: fn(&R) -> i32,
    pub set: Option<fn(&mut R, i32)>,
}
#[derive(Clone)]
pub struct Command<R> {
    pub key: Key,
    pub label: Key,
    pub available: fn(&R) -> Result<()>,
    pub apply: fn(&mut R) -> Result<()>,
}
#[derive(Clone)]
pub struct Prose<R> {
    pub key: Key,
    pub label: Key,
    pub get: fn(&R) -> &str,
    pub set: Option<fn(&mut R, String)>,
}
#[derive(Clone)]
pub enum Task<R> {
    Browse,
    Choose {
        field: Key,
        options: &'static [Key],
    },
    History {
        label: Key,
        events: fn(&R) -> &[crate::media::Event],
    },
    Sequence {
        key: Key,
        tempo: Key,
        get: fn(&R) -> &crate::media::Pattern,
        edit: fn(&mut R) -> &mut crate::media::Pattern,
    },
    Inspect(Key),
    Adjust(Key),
    /// Find one record by comparing several fields. Open its detail tab by ID.
    Lookup {
        fields: &'static [Key],
        open: Key,
    },
    Compare {
        field: Key,
        open: Key,
    },
    Trend {
        label: Key,
        unit: Key,
        samples: fn(&R) -> Vec<i32>,
    },
    Passage(Key),
    Compose(Key),
    Invoke(Key),
}
pub struct Group<R> {
    pub key: Key,
    pub label: Key,
    pub tasks: Vec<Task<R>>,
}
pub struct Tab<R> {
    pub key: Key,
    pub label: Key,
    pub groups: Vec<Group<R>>,
}
impl<R> Tab<R> {
    /// Only a dedicated collection group can move to the narrow rail.
    /// A mixed group stays intact in the main area at every width.
    pub fn layout(&self, env: Environment) -> Layout {
        env.layout(
            self.groups
                .iter()
                .any(|g| matches!(g.tasks.as_slice(), [Task::Browse])),
        )
    }
}
pub struct Spec<R> {
    pub key: Key,
    pub title: Key,
    pub version: u32,
    pub quantities: Vec<Quantity<R>>,
    pub prose: Vec<Prose<R>>,
    pub commands: Vec<Command<R>>,
    pub tabs: Vec<Tab<R>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub selection: bool,
    pub composition: bool,
}
impl Capabilities {
    pub const FULL: Self = Self {
        selection: true,
        composition: true,
    };
}
pub struct Checked<R>(Spec<R>, pub(crate) Vec<crate::Composition>);
impl<R> std::ops::Deref for Checked<R> {
    type Target = Spec<R>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
fn keys(iter: impl Iterator<Item = Key>, scope: &str) -> Result<()> {
    let mut used = HashSet::new();
    for key in iter {
        if key.trim().is_empty() || !used.insert(key) {
            return Err(format!("{scope}: blank or duplicate key {key:?}"));
        }
    }
    Ok(())
}

impl<R: Record> Spec<R> {
    pub fn check(self, caps: Capabilities) -> Result<Checked<R>> {
        if self.key.trim().is_empty() || self.tabs.is_empty() {
            return Err("Expected an app key and a tab".into());
        }
        keys(
            self.quantities
                .iter()
                .map(|q| q.key)
                .chain(self.prose.iter().map(|p| p.key))
                .chain(self.commands.iter().map(|a| a.key)),
            self.key,
        )?;
        keys(self.tabs.iter().map(|t| t.key), self.key)?;
        for q in &self.quantities {
            if !q.scale.valid() {
                return Err(format!("{}: invalid scale", q.key));
            }
        }
        let mut app = Checked(self, Vec::new());
        let mut sequences = HashSet::new();
        for tab in &app.tabs {
            keys(tab.groups.iter().map(|g| g.key), tab.key)?;
            let mut browse = false;
            if tab.groups.is_empty() {
                return Err(format!("{}: no groups", tab.key));
            }
            for g in &tab.groups {
                let path = format!("{}/{}", tab.key, g.key);
                if g.tasks.is_empty() {
                    return Err(format!("{path}: no tasks"));
                }
                let mut ids = HashSet::new();
                for t in &g.tasks {
                    let id = t.identity();
                    if !ids.insert(id) {
                        return Err(format!("{path}: duplicate task {id:?}"));
                    }
                    let result = match *t {
                        Task::Browse | Task::Lookup { .. } if browse => {
                            Err("multiple collections in one tab".into())
                        }
                        Task::Browse => {
                            browse = true;
                            Ok(())
                        }
                        Task::Lookup { fields, open } => {
                            browse = true;
                            if fields.is_empty() || !app.tabs.iter().any(|tab| tab.key == open) {
                                return Err(format!(
                                    "{path}: expected fields and a destination tab"
                                ));
                            }
                            keys(fields.iter().copied(), &path)?;
                            for &field in fields {
                                if app.quantity(field).is_err() && app.text(field).is_err() {
                                    return Err(format!("{path}: unknown column {field}"));
                                }
                            }
                            Ok(())
                        }
                        Task::Choose { field, options } => {
                            keys(options.iter().copied(), &path)?;
                            if options.is_empty() || app.text(field)?.set.is_none() {
                                return Err(format!(
                                    "{path}: expected a writable choice with options"
                                ));
                            }
                            Ok(())
                        }
                        Task::History { label, .. } => keys(std::iter::once(label), &path),
                        Task::Sequence { key, tempo, .. } => {
                            let range = app.quantity(tempo)?.scale;
                            if key.trim().is_empty()
                                || !sequences.insert(key)
                                || range.min < 30
                                || range.max > 300
                            {
                                return Err(format!(
                                    "{path}: expected a unique sequence and tempo between 30 and 300"
                                ));
                            }
                            Ok(())
                        }
                        Task::Adjust(key) => app
                            .quantity(key)
                            .and_then(|q| q.set.map(|_| ()).ok_or(format!("{key} is read only"))),
                        Task::Compare { open, .. } if !app.tabs.iter().any(|t| t.key == open) => {
                            Err(format!("missing destination {open}"))
                        }
                        Task::Inspect(key) | Task::Compare { field: key, .. } => {
                            app.quantity(key).map(|_| ())
                        }
                        Task::Trend { label: "", .. } => Err("missing trend label".into()),
                        Task::Trend { .. } => Ok(()),
                        Task::Invoke(key) => app.command(key).map(|_| ()),
                        Task::Passage(_) if !caps.selection => Err("selection unsupported".into()),
                        Task::Passage(key) => app.text(key).map(|_| ()),
                        Task::Compose(_) if !caps.composition => {
                            Err("composition unsupported".into())
                        }
                        Task::Compose(key) => app
                            .text(key)
                            .and_then(|p| p.set.map(|_| ()).ok_or(format!("{key} is read only"))),
                    };
                    result.map_err(|e: String| format!("{path}: {e}"))?;
                }
            }
        }
        app.1 = crate::composition::compile(&app.tabs);
        Ok(app)
    }
}
impl<R: Record> Checked<R> {
    pub fn quantity(&self, k: &str) -> Result<&Quantity<R>> {
        self.quantities
            .iter()
            .find(|x| x.key == k)
            .ok_or_else(|| format!("unknown quantity {k}"))
    }
    pub fn text(&self, k: &str) -> Result<&Prose<R>> {
        self.prose
            .iter()
            .find(|x| x.key == k)
            .ok_or_else(|| format!("unknown text {k}"))
    }
    pub fn command(&self, k: &str) -> Result<&Command<R>> {
        self.commands
            .iter()
            .find(|x| x.key == k)
            .ok_or_else(|| format!("unknown command {k}"))
    }
    pub fn tasks(&self) -> impl Iterator<Item = &Task<R>> {
        self.tabs
            .iter()
            .flat_map(|t| &t.groups)
            .flat_map(|g| &g.tasks)
    }
    pub fn validate(&self, row: &R) -> Result<()> {
        row.validate()?;
        for task in self.tasks() {
            match *task {
                Task::Choose { field, options }
                    if !options.contains(&(self.text(field)?.get)(row)) =>
                {
                    return Err(format!("Invalid option for {field}"));
                }
                Task::Sequence { get, .. } => get(row).validate()?,
                _ => {}
            }
        }
        for q in &self.quantities {
            if !q.scale.contains((q.get)(row)) {
                return Err(format!("{}: invalid {}", row.label(), q.label));
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Environment {
    /// Logical dimensions after insets and keyboard occlusion.
    pub width: u32,
    pub height: u32,
    pub touch: bool,
    pub keyboard: bool,
    pub text_percent: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub split: bool,
    pub compact: bool,
    pub touch: bool,
    pub shortcuts: bool,
    pub body_width: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Choices,
    Transcript,
    StepGrid(usize),
    Columns,
    Summaries,
    List,
    Picker,
    Value,
    Stepper,
    Scrub,
    Bars,
    Rows,
    Line,
    Sparkline,
    Selectable,
    Editor,
    Button,
}
impl Environment {
    pub fn layout(self, has_collection: bool) -> Layout {
        let width = self.width.saturating_mul(100) / u32::from(self.text_percent.max(100));
        let split = has_collection && width >= 640;
        let body_width = if split { width - 180 } else { width };
        Layout {
            split,
            body_width,
            compact: body_width < 420 || self.height < 360,
            touch: self.touch,
            shortcuts: self.keyboard,
        }
    }
}
impl<R> Task<R> {
    pub fn identity(&self) -> (Key, Key) {
        match *self {
            Self::Lookup { open, .. } => ("lookup", open),
            Self::Choose { field, .. } => ("choose", field),
            Self::History { label, .. } => ("history", label),
            Self::Sequence { key, .. } => ("sequence", key),
            Self::Browse => ("browse", ""),
            Self::Inspect(k) => ("inspect", k),
            Self::Adjust(k) => ("adjust", k),
            Self::Trend { label, .. } => ("trend", label),
            Self::Compare { field, .. } => ("compare", field),
            Self::Passage(k) => ("passage", k),
            Self::Compose(k) => ("compose", k),
            Self::Invoke(k) => ("invoke", k),
        }
    }
    pub fn resolve(&self, layout: Layout) -> View {
        use View::*;
        match self {
            Self::Lookup { fields, .. }
                if !layout.compact
                    && fields.len().saturating_add(1).saturating_mul(128)
                        <= layout.body_width as usize =>
            {
                Columns
            }
            Self::Lookup { .. } => Summaries,
            Self::Choose { .. } => Choices,
            Self::History { .. } => Transcript,
            Self::Sequence { .. } => {
                // Allow for panel padding, four-unit gutters and the pointer mixer strip.
                // Touch uses a separate mixer row even at full width.
                let cell = if layout.touch { 44 } else { 32 };
                let fits =
                    |n: u32, strip: u32| layout.body_width >= 72 + strip + n * cell + (n - 1) * 4;
                StepGrid(if fits(16, if layout.touch { 0 } else { 252 }) {
                    16
                } else if fits(8, 0) {
                    8
                } else {
                    4
                })
            }
            Self::Browse if layout.split => List,
            Self::Browse => Picker,
            Self::Inspect(_) => Value,
            Self::Adjust(_) if layout.touch => Stepper,
            Self::Adjust(_) => Scrub,
            Self::Compare { .. } if layout.compact => Rows,
            Self::Compare { .. } => Bars,
            Self::Trend { .. } if layout.compact => Sparkline,
            Self::Trend { .. } => Line,
            Self::Passage(_) => Selectable,
            Self::Compose(_) => Editor,
            Self::Invoke(_) => Button,
        }
    }
}
