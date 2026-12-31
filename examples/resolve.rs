//! Standalone policy sketch. Run with rustc --edition=2024 examples/resolve.rs -o /tmp/omni-plan.
//! No GPUI dependency. The app supplies tasks, the host supplies capabilities.
use std::fmt::Debug;

#[derive(Debug, PartialEq, Copy, Clone)]
enum Task<Field, Command> {
    Browse(Field),
    Trend(Field),
    Compare(Field),
    Adjust(Field, Command),
    SelectText(Field),
    Compose(Field, Command),
    Invoke(Command),
}

struct Group<F: 'static, C: 'static> {
    tab: &'static str,
    label: &'static str,
    tasks: &'static [Task<F, C>],
}

// App declarations. Enum values stand in for typed connector handles.
#[derive(Debug, PartialEq, Copy, Clone)]
enum Signal {
    Tracks,
    EffectiveCutoffSeries,
    Wavetable,
    Cutoff,
    Gain,
}
#[derive(Debug, PartialEq, Copy, Clone)]
enum Edit {
    Wavetable,
    Cutoff,
    Gain,
}

use Signal::*;
use Task::*;
const STUDIO: &[Group<Signal, Edit>] = &[
    Group {
        tab: "Sound",
        label: "Tracks",
        tasks: &[Browse(Tracks)],
    },
    Group {
        tab: "Sound",
        label: "Filter",
        tasks: &[Trend(EffectiveCutoffSeries), Adjust(Cutoff, Edit::Cutoff)],
    },
    Group {
        tab: "Sound",
        label: "Tone",
        tasks: &[Adjust(Wavetable, Edit::Wavetable), Adjust(Gain, Edit::Gain)],
    },
    Group {
        tab: "Compare",
        label: "By track",
        tasks: &[Compare(Cutoff)],
    },
];

#[derive(Debug, PartialEq, Copy, Clone)]
enum Message {
    Sections,
    Incoming,
    Draft,
}
#[derive(Debug, PartialEq, Copy, Clone)]
enum Reply {
    Paste,
    EditDraft,
    MarkReady,
}

use Message::*;
use Reply::*;
const INBOX: &[Group<Message, Reply>] = &[
    Group {
        tab: "Replies",
        label: "Messages",
        tasks: &[Browse(Sections), Invoke(Paste)],
    },
    Group {
        tab: "Replies",
        label: "Source",
        tasks: &[SelectText(Incoming)],
    },
    Group {
        tab: "Replies",
        label: "Reply",
        tasks: &[Compose(Draft, EditDraft), Invoke(MarkReady)],
    },
];

// Host-independent choices. A host advertises only text paths that pass the contract.
#[derive(Debug, PartialEq, Copy, Clone)]
enum Text {
    Dom,
    Platform,
}
#[derive(Clone, Copy)]
struct Environment {
    available: u32, // logical width after insets
    touch: bool,
    keyboard: bool,
    text: Option<Text>,
}

#[derive(Debug, PartialEq)]
enum Presentation {
    List,
    Picker,
    LineAndValues,
    SparklineAndValues,
    BarsAndValues,
    ValueRows,
    ScrubAndType,
    StepAndType,
    Passage(Text),
    Editor(Text),
    Action,
}

#[derive(Debug, PartialEq)]
struct Plan<F, C> {
    binding: Task<F, C>,
    view: Presentation,
    shortcuts: bool,
}

fn resolve<F, C>(binding: Task<F, C>, env: Environment) -> Result<Plan<F, C>, &'static str> {
    use Presentation::*;
    // Illustrative measurements only. The real planner measures each candidate.
    let split = env.available >= 640;
    let body = if split {
        env.available - 180
    } else {
        env.available
    };
    let view = match &binding {
        Browse(_) if split => List,
        Browse(_) => Picker,
        Trend(_) if body >= 420 => LineAndValues,
        Trend(_) => SparklineAndValues,
        Compare(_) if body >= 420 => BarsAndValues,
        Compare(_) => ValueRows,
        Adjust(..) if env.touch => StepAndType,
        Adjust(..) => ScrubAndType,
        SelectText(_) => Passage(env.text.ok_or("selection unavailable")?),
        Compose(..) => Editor(env.text.ok_or("composition unavailable")?),
        Invoke(_) => Action,
    };
    Ok(Plan {
        binding,
        view,
        shortcuts: env.keyboard,
    })
}

fn explain<F: Debug + Copy, C: Debug + Copy>(app: &[Group<F, C>], env: Environment) {
    for group in app {
        for &task in group.tasks {
            print!("  {} / {} / {task:?} → ", group.tab, group.label);
            match resolve(task, env) {
                Ok(p) => println!("{:?}{}", p.view, if p.shortcuts { " + keys" } else { "" }),
                Err(reason) => println!("unsupported ({reason})"),
            }
        }
    }
}

const DESKTOP: Environment = Environment {
    available: 960,
    touch: false,
    keyboard: true,
    text: Some(Text::Platform),
};
const WEB: Environment = Environment {
    available: 380,
    text: Some(Text::Dom),
    ..DESKTOP
};
const PHONE: Environment = Environment {
    available: 380,
    touch: true,
    keyboard: false,
    text: None,
};

fn main() {
    for (name, env) in [
        ("Wide desktop", DESKTOP),
        ("Narrow browser", WEB),
        ("Phone with unverified long text support", PHONE),
    ] {
        println!("{name}");
        explain(STUDIO, env);
        explain(INBOX, env);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Presentation::*;
    #[test]
    fn reflow_preserves_binding_and_shortcuts() {
        let task = Adjust(Cutoff, Edit::Cutoff);
        for width in [350, 419, 420, 639, 640, 1000] {
            for touch in [true, false] {
                let env = Environment {
                    available: width,
                    touch,
                    ..DESKTOP
                };
                let p = resolve(task, env).unwrap();
                assert_eq!(p.binding, task);
                assert_eq!(p.view, if touch { StepAndType } else { ScrubAndType });
                assert!(p.shortcuts);
                assert_eq!(
                    resolve(Browse::<_, Edit>(Tracks), env).unwrap().view,
                    if width >= 640 { List } else { Picker }
                );
            }
        }
    }
    #[test]
    fn task_and_region_determine_chart() {
        let trend = Trend::<_, Edit>(EffectiveCutoffSeries);
        let compare = Compare::<_, Edit>(Cutoff);
        assert_eq!(resolve(trend, DESKTOP).unwrap().view, LineAndValues);
        assert_eq!(resolve(trend, PHONE).unwrap().view, SparklineAndValues);
        assert_eq!(resolve(compare, DESKTOP).unwrap().view, BarsAndValues);
        assert_eq!(resolve(compare, PHONE).unwrap().view, ValueRows);
    }
    #[test]
    fn text_requires_a_capable_adapter() {
        let draft = Compose(Draft, EditDraft);
        assert_eq!(resolve(draft, WEB).unwrap().view, Editor(Text::Dom));
        assert_eq!(
            resolve(draft, PHONE).unwrap_err(),
            "composition unavailable"
        );
        assert_eq!(
            resolve(SelectText::<_, Reply>(Incoming), PHONE).unwrap_err(),
            "selection unavailable"
        );
    }
}
