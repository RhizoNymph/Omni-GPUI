//! Compile task relationships once. Width is only applied when allocating a surface.
use crate::{Checked, Environment, Key, Layout, Tab, Task};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Composition {
    Flow,
    Conversation,
    Sequencer,
    Monitor { signal: Key },
    Worklist { list: Key, detail: Key },
    Manuscript { source: Key },
    Review { index: Key },
    Comparisons,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presentation {
    pub kind: Composition,
    /// The width of the second column in logical units, or zero for a single column.
    pub secondary: u32,
    pub layout: Layout,
    /// Small collections can preview the first declared series before selection.
    pub preview_capacity: usize,
}

impl Composition {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Conversation => "ordered events, a draft and actions",
            Self::Sequencer => "editable timing and transport",
            Self::Flow => "preserve declared groups",
            Self::Monitor { .. } => "trend and readouts with separate adjustments",
            Self::Worklist { .. } => "lookup links to an actionable record",
            Self::Manuscript { .. } => "source passage alongside a draft and its measurement",
            Self::Review { .. } => "lookup with an accompanying passage",
            Self::Comparisons => "independent comparison groups",
        }
    }
}

// Only promote whole groups. Every remaining task is rendered through the regular resolver.
pub(crate) fn compile<R>(tabs: &[Tab<R>]) -> Vec<Composition> {
    use Composition::*;
    use Task::*;
    let mut kinds = vec![Flow; tabs.len()];
    for (i, tab) in tabs.iter().enumerate() {
        let groups = &tab.groups;
        let has = |test: fn(&Task<R>) -> bool| groups.iter().flat_map(|g| &g.tasks).any(test);
        let signal = groups.iter().find(|g| {
            g.tasks.iter().any(|t| matches!(t, Trend { .. }))
                && g.tasks.iter().any(|t| matches!(t, Inspect(_)))
                && g.tasks
                    .iter()
                    .all(|t| matches!(t, Trend { .. } | Inspect(_)))
        });
        let source = groups
            .iter()
            .find(|g| g.tasks.iter().all(|t| matches!(t, Passage(_))));
        let index = groups
            .iter()
            .find(|g| matches!(g.tasks.as_slice(), [Lookup { .. }]));
        kinds[i] = if has(|t| matches!(t, Sequence { .. })) {
            Sequencer
        } else if has(|t| matches!(t, History { .. }))
            && has(|t| matches!(t, Compose(_)))
            && has(|t| matches!(t, Invoke(_)))
        {
            Conversation
        } else if let Some(g) = signal
            && has(|t| matches!(t, Adjust(_)))
        {
            Monitor { signal: g.key }
        } else if let Some(g) = source
            && !has(|t| matches!(t, Adjust(_)))
            && groups.iter().any(|d| {
                d.tasks.iter().any(|t| matches!(t, Compose(_)))
                    && d.tasks.iter().any(|t| matches!(t, Inspect(_)))
            })
        {
            Manuscript { source: g.key }
        } else if let Some(g) = index
            && has(|t| matches!(t, Passage(_)))
        {
            Review { index: g.key }
        } else if groups.len() > 1
            && groups
                .iter()
                .flat_map(|g| &g.tasks)
                .all(|t| matches!(t, Compare { .. }))
        {
            Comparisons
        } else {
            Flow
        };
    }
    // A unique lookup -> detail edge allows both routes to share one split view.
    // Ambiguous destinations keep their independent routes.
    for (i, tab) in tabs.iter().enumerate() {
        let [group] = tab.groups.as_slice() else {
            continue;
        };
        let [Lookup { open, .. }] = group.tasks.as_slice() else {
            continue;
        };
        let Some(j) = tabs.iter().position(|t| t.key == *open) else {
            continue;
        };
        let detail = &tabs[j];
        if i == j
            || kinds[j] != Flow
            || !detail
                .groups
                .iter()
                .flat_map(|g| &g.tasks)
                .any(|t| matches!(t, Invoke(_)))
            || detail
                .groups
                .iter()
                .flat_map(|g| &g.tasks)
                .any(|t| matches!(t, Browse | Lookup { .. }))
        {
            continue;
        }
        if tabs
            .iter()
            .flat_map(|t| &t.groups)
            .flat_map(|g| &g.tasks)
            .filter(|t| matches!(t,Lookup{open:k,..} if k==open))
            .count()
            != 1
        {
            continue;
        }
        let kind = Worklist {
            list: tab.key,
            detail: open,
        };
        kinds[i] = kind;
        kinds[j] = kind;
    }
    kinds
}

impl<R> Checked<R> {
    pub fn composition(&self, tab: Key) -> Option<Composition> {
        self.tabs
            .iter()
            .position(|t| t.key == tab)
            .map(|i| self.1[i])
    }
    pub fn presentation(&self, key: Key, env: Environment) -> Option<Presentation> {
        use Composition::*;
        let i = self.tabs.iter().position(|t| t.key == key)?;
        let kind = self.1[i];
        let mut layout = if kind == Flow {
            self.tabs[i].layout(env)
        } else {
            env.layout(false)
        };
        let width = layout.body_width;
        let right = match kind {
            Conversation if width >= 760 => (width / 3).clamp(256, 335),
            Monitor { .. } if width >= 800 => (width.saturating_mul(35) / 100).clamp(324, 450),
            Worklist { .. } if width >= 920 => (width.saturating_mul(36) / 100).clamp(350, 480),
            Manuscript { .. } if width >= 720 => width.saturating_mul(58) / 100,
            Review { .. } if width >= 920 => width.saturating_mul(38) / 100,
            Comparisons if width >= 920 => width / 2,
            _ => 0,
        };
        if right > 0 {
            layout.body_width = width.saturating_sub(right + 48);
            layout.compact = layout.body_width < 420 || env.height < 360;
        }
        Some(Presentation {
            kind,
            preview_capacity: if matches!(kind, Monitor { .. }) && env.height >= 560 {
                (width.saturating_sub(40) / 205).min(6) as usize
            } else {
                0
            },
            secondary: right.saturating_mul(u32::from(env.text_percent.max(100))) / 100,
            layout,
        })
    }
}
