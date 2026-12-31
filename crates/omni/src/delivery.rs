//! Single-flight persistence. The ticket distinguishes retries of the same revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket {
    pub revision: u64,
    attempt: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Saved,
    Dirty,
    Saving,
    Failed,
    Conflict,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Receipt {
    Saved,
    Failed,
    Conflict,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delivery {
    current: u64,
    saved: u64,
    attempts: u64,
    active: Option<Ticket>,
    status: Status,
}
impl Delivery {
    pub fn loaded(revision: u64) -> Self {
        Self {
            current: revision,
            saved: revision,
            attempts: 0,
            active: None,
            status: Status::Saved,
        }
    }
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn revision(&self) -> u64 {
        self.current
    }
    pub fn durable(&self) -> u64 {
        self.saved
    }
    pub(crate) fn changed(&mut self) -> crate::Result<()> {
        self.current = self
            .current
            .checked_add(1)
            .ok_or("Revision limit reached")?;
        if self.status == Status::Saved {
            self.status = Status::Dirty
        }
        Ok(())
    }
    pub fn retry(&mut self) {
        if self.status == Status::Failed {
            self.status = Status::Dirty
        }
    }
    pub fn start(&mut self) -> Option<Ticket> {
        if self.status != Status::Dirty {
            return None;
        }
        self.attempts = self.attempts.checked_add(1)?;
        let ticket = Ticket {
            revision: self.current,
            attempt: self.attempts,
        };
        self.active = Some(ticket);
        self.status = Status::Saving;
        Some(ticket)
    }
    pub fn finish(&mut self, t: Ticket, receipt: Receipt) -> bool {
        if self.active != Some(t) {
            return false;
        }
        self.active = None;
        self.status = match receipt {
            Receipt::Saved => {
                self.saved = t.revision;
                if self.current == self.saved {
                    Status::Saved
                } else {
                    Status::Dirty
                }
            }
            Receipt::Failed => Status::Failed,
            Receipt::Conflict => Status::Conflict,
        };
        true
    }
}

#[cfg(test)]
mod proof {
    use super::*;
    // Exhaust the reachable transition graph of the production protocol up to
    // three edits and three sends, including all old responses in any order.
    #[test]
    fn bounded_delivery_safety() {
        let mut todo = vec![(Delivery::loaded(0), Vec::<Ticket>::new())];
        let mut seen = std::collections::BTreeSet::new();
        while let Some((d, issued)) = todo.pop() {
            let key = (
                d.current,
                d.saved,
                d.status as u8,
                issued.iter().map(|t| t.revision).collect::<Vec<_>>(),
            );
            if !seen.insert(key) {
                continue;
            }
            assert!(d.saved <= d.current);
            assert_eq!(d.saved == d.current, d.status == Status::Saved);
            assert_eq!(d.active.is_some(), d.status == Status::Saving);
            if let Some(t) = d.active {
                assert!(d.saved < t.revision && t.revision <= d.current);
                assert_eq!(Some(&t), issued.last())
            }
            if d.current < 3 {
                let mut n = d;
                n.changed().unwrap();
                assert_eq!(n.saved, d.saved);
                assert_eq!(n.current, d.current + 1);
                todo.push((n, issued.clone()));
            }
            let mut n = d;
            n.retry();
            if d.status != Status::Failed {
                assert_eq!(n, d)
            }
            todo.push((n, issued.clone()));
            if issued.len() < 3 {
                let mut n = d;
                if let Some(t) = n.start() {
                    assert_eq!(d.status, Status::Dirty);
                    assert!(!issued.contains(&t));
                    let mut sent = issued.clone();
                    sent.push(t);
                    todo.push((n, sent))
                } else {
                    assert_ne!(d.status, Status::Dirty);
                    assert_eq!(n, d)
                }
            }
            for &t in &issued {
                for ack in [Receipt::Failed, Receipt::Saved, Receipt::Conflict] {
                    let mut n = d;
                    assert_eq!(n.finish(t, ack), d.active == Some(t));
                    if d.active != Some(t) {
                        assert_eq!(d, n)
                    }
                    assert_eq!(
                        n.saved,
                        if Some(t) == d.active && ack == Receipt::Saved {
                            t.revision
                        } else {
                            d.saved
                        }
                    );
                    assert_eq!(n.current, d.current);
                    todo.push((n, issued.clone()));
                }
            }
        }
        assert!(seen.len() > 50);
    }
}
