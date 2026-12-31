use super::*;
use crate::audio;
use omni::media::{Change, Event, Pattern, Speaker};

const GOLD: u32 = 0xffbd70;
const TRACKS: [u32; 4] = [0xff956e, 0xc2a0ff, 0x6eddbd, 0xe8cb72];

impl<R: Record> Workspace<R> {
    pub(super) fn samples(&self, at: Address) -> omni::Result<Vec<f32>> {
        let app = self.session.app();
        let record = self.session.row(at.row)?;
        let (pattern, bpm) = app
            .tasks()
            .find_map(|task| match *task {
                Task::Sequence {
                    key, get, tempo, ..
                } if key == at.field => Some((get(record), tempo)),
                _ => None,
            })
            .ok_or("Missing sequence")?;
        Ok(audio::mix(pattern, (app.quantity(bpm)?.get)(record)))
    }
    pub(super) fn play(&mut self, at: Address, phase: f64) -> omni::Result<()> {
        let samples = self.samples(at)?;
        self.transport = None;
        self.transport = Some(audio::Transport::start(
            at,
            self.session.delivery().revision(),
            samples,
            phase,
        )?);
        Ok(())
    }
    pub(super) fn history(&self, row: u64, events: &[Event], max_height: u32) -> AnyElement {
        let mut log = column()
            .id(format!("activity-{row}-{}", events.len()))
            .max_h(px(max_height as f32))
            .overflow_y_scroll()
            .gap_3()
            .p_3()
            .bg(rgb(0x11141a))
            .rounded_md();
        if events.is_empty() {
            log = log.child(label("No activity yet"))
        }
        for event in events.iter().rev() {
            let color = match event.speaker {
                Speaker::Person => BLUE,
                Speaker::Assistant => SIGNAL,
                Speaker::Tool => GOLD,
            };
            log = log.child(
                column()
                    .gap_1()
                    .flex_shrink_0()
                    .border_l_2()
                    .border_color(rgb(color))
                    .pl_3()
                    .child(heading(event.author.clone()).text_color(rgb(color)))
                    .child(
                        div()
                            .whitespace_normal()
                            .text_size(px(14.))
                            .child(event.body.clone()),
                    ),
            );
        }
        log.into_any_element()
    }
    pub(super) fn sequence(
        &self,
        at: Address,
        pattern: &Pattern,
        steps: usize,
        touch: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pos = self
            .transport
            .as_ref()
            .filter(|t| t.target == at)
            .map(|t| (t.phase() * 16.) as usize);
        let start = (self.first_step / steps) * steps;
        let mut transport = row()
            .flex_wrap()
            .gap_2()
            .child(
                self.button(
                    if pos.is_some() { "Stop" } else { "Play loop" },
                    Intent::Play(at),
                    false,
                    true,
                    touch,
                    cx,
                )
                .bg(rgb(if pos.is_some() { ERROR } else { GOLD }))
                .text_color(rgb(BG))
                .font_weight(FontWeight::SEMIBOLD)
                .px_4(),
            )
            .child(
                self.button("Export WAV", Intent::Export(at), false, true, touch, cx)
                    .border_color(rgb(EDGE)),
            )
            .child(self.button(
                "Clear",
                Intent::Pattern(at, Change::Clear),
                false,
                pattern.tracks.iter().any(|t| t.steps.contains(&true)),
                touch,
                cx,
            ))
            .child(
                label(pos.map_or_else(
                    || "16 steps".to_owned(),
                    |n| format!("Step {:02} / 16", n + 1),
                ))
                .text_color(rgb(GOLD)),
            );
        if steps < 16 {
            for beat in (0..16).step_by(steps) {
                transport = transport.child(self.button(
                    format!("{}–{}", beat + 1, beat + steps),
                    Intent::Beat(beat),
                    beat == start,
                    true,
                    touch,
                    cx,
                ));
            }
        }
        // Touch mixer buttons need more room than the inline 248-unit strip.
        let inline = steps == 16 && !touch;
        let mut ruler = row().gap_1().when(inline, |r| r.child(div().w(px(248.))));
        for n in start..start + steps {
            ruler = ruler.child(
                label(format!("{:02}", n + 1))
                    .flex_1()
                    .text_center()
                    .when(n % 4 == 0, |b| b.text_color(rgb(GOLD)))
                    .when(pos == Some(n), |b| b.bg(rgb(GOLD)).text_color(rgb(BG))),
            )
        }
        let mut body = column()
            .gap_2()
            .p_3()
            .bg(rgb(0x101217))
            .rounded_lg()
            .child(transport)
            .child(ruler);
        for (i, track) in pattern.tracks.iter().enumerate() {
            let color = TRACKS[i % TRACKS.len()];
            let mut strip = row().gap_1().flex_wrap().child(
                heading(track.name.clone())
                    .text_color(rgb(color))
                    .flex_1()
                    .min_w(px(52.)),
            );
            for (label, description, change, selected, enabled) in [
                ("M", "Mute", Change::Mute(i), track.mute, true),
                ("S", "Solo", Change::Solo(i), track.solo, true),
                ("−", "Lower", Change::Level(i, -5), false, track.level > 0),
                ("+", "Raise", Change::Level(i, 5), false, track.level < 100),
            ] {
                if label == "+" {
                    strip = strip.child(
                        div()
                            .w(px(39.))
                            .text_size(px(13.))
                            .text_center()
                            .child(format!("{}%", track.level)),
                    )
                }
                strip = strip.child(
                    self.button(
                        label,
                        Intent::Pattern(at, change),
                        selected,
                        enabled,
                        touch,
                        cx,
                    )
                    .aria_label(format!("{description} {}", track.name))
                    .when(selected, |b| b.bg(rgb(color)).text_color(rgb(BG))),
                );
            }
            let mut line = if inline {
                row().gap_1().child(strip.w(px(248.)))
            } else {
                column().gap_2().child(strip)
            };
            let mut cells = row().gap_1().when(inline, |b| b.flex_1().min_w_0());
            for n in start..start + steps {
                let on = track.steps[n];
                let cell = self
                    .button(
                        "",
                        Intent::Pattern(at, Change::Hit(i, n)),
                        false,
                        true,
                        touch,
                        cx,
                    )
                    .aria_label(format!("{} step {}", track.name, n + 1))
                    .aria_selected(on)
                    .min_w_0()
                    .px_0()
                    .flex_1()
                    .h(px(if touch { 46. } else { 42. }))
                    .rounded_sm()
                    .bg(rgb(if on {
                        color
                    } else if (n / 4) % 2 == 0 {
                        0x303542
                    } else {
                        0x242934
                    }))
                    .when(pos == Some(n), |b| b.border_2().border_color(rgb(0xffffff)))
                    .when(on, |b| {
                        b.child(div().w(px(5.)).h(px(5.)).rounded_full().bg(rgb(0x342932)))
                    });
                cells = cells.child(cell)
            }
            line = line.child(cells);
            body = body.child(line.py_1().border_t_1().border_color(rgb(EDGE)));
        }
        body = body.child(label(
            "M  Mute     S  Solo     − / +  Track level     •  Active step",
        ));
        if let Some(note) = &self.notice {
            body = body.child(label(note.clone()).text_color(rgb(SIGNAL)))
        }
        body.into_any_element()
    }
}
