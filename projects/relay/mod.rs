//! A project-scoped agent workbench. Providers are offline simulations.
//! Proposals only update this document, never a checkout or a remote service.
use omni::{
    Command, Group, Prose, Record, Spec, Tab,
    Task::*,
    media::{Event, Speaker},
};
use serde::{Deserialize, Serialize};

const PROVIDERS: &[&str] = &["Atlas", "Beacon", "Scout"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    id: u64,
    name: String,
    brief: String,
    provider: String,
    draft: String,
    events: Vec<Event>,
    pending: Option<(String, String)>,
    backlog: Vec<Event>,
}
impl Record for Project {
    fn id(&self) -> u64 {
        self.id
    }
    fn label(&self) -> &str {
        &self.name
    }
    fn validate(&self) -> omni::Result<()> {
        if self.pending.as_ref().is_some_and(|(provider, task)| {
            !PROVIDERS.contains(&provider.as_str()) || task.trim().is_empty()
        }) {
            return Err("Invalid proposal".into());
        }
        Ok(())
    }
}
impl Project {
    fn log(&mut self, speaker: Speaker, author: &str, body: String) {
        self.events.push(Event {
            speaker,
            author: author.into(),
            body,
        })
    }
    fn run(&mut self) -> omni::Result<()> {
        let text = std::mem::take(&mut self.draft);
        let prompt = text.trim();
        let author = self.provider.clone();
        let job = match author.as_str() {
            "Atlas" => format!(
                "Write an implementation plan for {prompt}. Include milestones and a rollback point."
            ),
            "Beacon" => format!(
                "Test {prompt} in a clean {} workspace. Record the first failing case and a regression test.",
                self.name
            ),
            "Scout" => format!(
                "Compare two approaches to {prompt}. Note trade-offs against this brief — {}",
                self.brief
            ),
            _ => return Err("Unknown provider".into()),
        };
        self.log(Speaker::Person, "You", prompt.into());
        self.log(Speaker::Assistant, &author, job.clone());
        self.pending = Some((author, job));
        Ok(())
    }
    fn decide(&mut self, approved: bool) -> omni::Result<()> {
        let (author, task) = self.pending.take().ok_or("No proposal")?;
        let message = if approved {
            self.backlog.push(Event {
                speaker: Speaker::Tool,
                author: format!("{} · {author}", self.name),
                body: task,
            });
            format!(
                "{author} · Added task {} to {}.",
                self.backlog.len(),
                self.name
            )
        } else {
            format!("{author} · Proposal dismissed. No task added.")
        };
        self.log(Speaker::Tool, "Local backlog", message);
        Ok(())
    }
}
fn pending(p: &Project) -> omni::Result<()> {
    if p.pending.is_some() {
        Ok(())
    } else {
        Err("No proposal".into())
    }
}
pub fn seed() -> Vec<Project> {
    [
        (
            "Trailhead",
            "Keep the route planner usable on an offline phone.",
            "Map downloads on interrupted connections",
        ),
        (
            "Typecase",
            "Make long-form captions readable with large text.",
            "Caption reflow in the two-column proof",
        ),
        (
            "Night train",
            "Avoid duplicate reminders when a trip crosses time zones.",
            "Overnight service at the date boundary",
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (name, brief, draft))| {
        let provider = PROVIDERS[i].to_string();
        Project {
            id: i as u64 + 1,
            name: name.into(),
            brief: brief.into(),
            draft: draft.into(),
            events: vec![
                Event {
                    speaker: Speaker::Tool,
                    author: "Workspace".into(),
                    body: format!("Opened {name}. All proposals stay on this device."),
                },
                Event {
                    speaker: Speaker::Assistant,
                    author: provider.clone(),
                    body: "Send a request to propose a project task. You decide whether to add it."
                        .into(),
                },
            ],
            provider,
            pending: None,
            backlog: vec![],
        }
    })
    .collect()
}
pub fn spec() -> Spec<Project> {
    Spec {
        key: "relay",
        title: "Relay",
        version: 1,
        quantities: vec![],
        prose: vec![
            Prose {
                key: "provider",
                label: "Provider · simulated",
                get: |p| &p.provider,
                set: Some(|p, v| p.provider = v),
            },
            Prose {
                key: "mode",
                label: "Specialty",
                get: |p| match p.provider.as_str() {
                    "Atlas" => "Implementation planning",
                    "Beacon" => "Regression testing",
                    _ => "Alternative designs",
                },
                set: None,
            },
            Prose {
                key: "brief",
                label: "Project brief",
                get: |p| &p.brief,
                set: Some(|p, v| p.brief = v),
            },
            Prose {
                key: "request",
                label: "Request",
                get: |p| &p.draft,
                set: Some(|p, v| p.draft = v),
            },
            Prose {
                key: "proposal",
                label: "Proposed task",
                get: |p| {
                    p.pending
                        .as_ref()
                        .map_or("No pending task", |(_, text)| text.as_str())
                },
                set: None,
            },
        ],
        commands: vec![
            Command {
                key: "run",
                label: "Run agent",
                available: |p| {
                    if p.pending.is_some() {
                        Err("Resolve the pending task first".into())
                    } else if p.draft.trim().is_empty() {
                        Err("Write a request".into())
                    } else {
                        Ok(())
                    }
                },
                apply: Project::run,
            },
            Command {
                key: "approve",
                label: "Add to backlog",
                available: pending,
                apply: |p| p.decide(true),
            },
            Command {
                key: "deny",
                label: "Dismiss",
                available: pending,
                apply: |p| p.decide(false),
            },
        ],
        tabs: vec![
            Tab {
                key: "work",
                label: "Workspace",
                groups: vec![
                    Group {
                        key: "projects",
                        label: "Projects",
                        tasks: vec![Browse],
                    },
                    Group {
                        key: "agent",
                        label: "Agent",
                        tasks: vec![
                            Choose {
                                field: "provider",
                                options: PROVIDERS,
                            },
                            Passage("mode"),
                            Compose("brief"),
                        ],
                    },
                    Group {
                        key: "thread",
                        label: "Conversation",
                        tasks: vec![
                            History {
                                label: "Activity",
                                events: |p| &p.events,
                            },
                            Compose("request"),
                            Invoke("run"),
                        ],
                    },
                    Group {
                        key: "review",
                        label: "Approval",
                        tasks: vec![Passage("proposal"), Invoke("approve"), Invoke("deny")],
                    },
                ],
            },
            Tab {
                key: "backlog",
                label: "Backlog",
                groups: vec![
                    Group {
                        key: "projects",
                        label: "Projects",
                        tasks: vec![Browse],
                    },
                    Group {
                        key: "approved",
                        label: "Approved tasks",
                        tasks: vec![History {
                            label: "Backlog",
                            events: |p| &p.backlog,
                        }],
                    },
                ],
            },
        ],
    }
}
