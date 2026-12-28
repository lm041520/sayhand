//! What is kept about the user, as whoever is at work uses it: local preferences (injected at conversation start
//! and updated by a screen-blind request so web page text can never inject preferences) and 7-day local task history.
use super::*;
use crate::memory::{self, Change, Entry, MOST, Memory};
use chrono::{DateTime, Local, NaiveDate, TimeDelta};
use std::time::SystemTime;

const SETTLED: Duration = Duration::from_millis(1200);
const WORDS: usize = 600;
const WORDS_BEFORE: usize = 200;
const TASKS_BEFORE: usize = 2;
const NOTE: usize = 40;

pub(super) struct Kept {
    memory: Option<Memory>,
    preferences: Arc<str>,
    stamp: Option<(SystemTime, u64)>,
    cleared: u64,
    wish: Option<u64>,
    done: (u64, usize),
    busy: bool,
}

pub struct Wishes {
    ms: u64,
    again: bool,
    before: String,
    words: String,
    was: String,
    change: Result<Change, String>,
}

impl Kept {
    pub(super) fn new(memory: Option<Memory>) -> Self {
        let mut cleared = 0;
        if let Some(m) = &memory {
            m.drop_old(Local::now().date_naive());
            cleared = m.cleared();
        }
        Self { memory, preferences: "".into(), stamp: None, cleared, wish: None, done: (0, 0), busy: false }
    }

    pub(super) fn any(&self) -> bool {
        !self.preferences.is_empty()
    }

    fn list(&self) -> String {
        memory::lines(&self.preferences).map(|l| format!("- {l}\n")).collect()
    }
}

fn end(s: &str, n: usize) -> String {
    let more = s.chars().count().saturating_sub(n);
    if more == 0 { s.trim().into() } else { format!("…{}", s.chars().skip(more).collect::<String>().trim()) }
}

impl Agent {
    /// Before anything is asked: the user may have changed or cleared preferences/history on disk.
    pub(super) fn look_up_what_is_kept(&mut self) {
        let Some(m) = &self.kept.memory else { return };
        let stamp = m.stamp();
        if stamp != self.kept.stamp {
            self.kept.preferences = m.preferences().chars().take(MOST).collect::<String>().trim().into();
            self.kept.stamp = stamp;
        }
        let cleared = m.cleared();
        if cleared != self.kept.cleared {
            self.kept.cleared = cleared;
            self.past.clear();
            self.tails.clear();
            self.drop_flights(|_| true);
            self.begin_anew("the records were cleared");
        }
    }

    pub(super) fn preferences(&self) -> Arc<str> {
        self.kept.preferences.clone()
    }

    pub(super) fn preferences_text(&self) -> String {
        if !self.kept.any() {
            return String::new();
        }
        format!("The user's own preferences, for everything you do:\n{}", self.kept.list())
    }

    pub(super) fn preferences_news(&self, known: &str) -> String {
        match &*self.kept.preferences {
            p if p == known => String::new(),
            "" => "The user has no preferences of their own any more, those told before no longer count.\n".into(),
            _ => format!("The user's own preferences are different now, only these count:\n{}", self.kept.list()),
        }
    }

    pub(super) fn records_text(&self) -> String {
        let Some(m) = self.kept.memory.as_ref().filter(|_| self.vision.case.records) else { return String::new() };
        match m.days(Local::now().date_naive()).as_slice() {
            [] => String::new(),
            [one] => format!("\npast_days has records of {one}."),
            [first, .., last] => format!("\npast_days has records of {first} to {last}."),
        }
    }

    pub(super) fn a_wish(&mut self) -> &'static str {
        if self.kept.memory.is_none() {
            return "failed: nothing can be kept here";
        }
        self.kept.wish = Some(self.task.id);
        "ok, the program keeps it in the user's words and shows it to them"
    }

    pub(super) fn work_in(&mut self) {
        let Some(id) = self.kept.wish.filter(|_| !self.kept.busy) else { return };
        let quiet = self.task.last_heard.elapsed();
        if id == self.task.id && (quiet < SETTLED || self.listening()) {
            return;
        }
        self.kept.wish = None;
        let said: Vec<(u64, &str)> = self.past.iter().map(|p| &p.task).chain([&self.task]).map(|t| (t.id, t.heard.as_str())).collect();
        let Some(at) = said.iter().position(|s| s.0 == id) else { return };
        let heard = said[at].1;
        let from = if self.kept.done.0 == id { heard.floor_char_boundary(self.kept.done.1) } else { 0 };
        let (old, new) = heard.split_at(from);
        if new.trim().is_empty() {
            return;
        }
        let before = said[at.saturating_sub(TASKS_BEFORE)..at]
            .iter()
            .map(|s| s.1)
            .chain([old])
            .filter(|s| !s.trim().is_empty())
            .map(|s| end(s, WORDS_BEFORE))
            .collect::<Vec<_>>()
            .join("\n");
        let (words, len) = (end(new, WORDS), heard.len());
        self.kept.done = (id, len);
        self.ask_wishes(before, words, false);
    }

    fn ask_wishes(&mut self, before: String, words: String, again: bool) {
        let Some(m) = &self.kept.memory else { return };
        let Some(hold) = self.ledger.hold(&self.cfg.provider.model, &self.cfg.provider.tier, 0) else { return };
        self.kept.busy = true;
        let (vision, tx, was, t0) = (self.vision.clone(), self.tx.clone(), m.preferences(), Instant::now());
        tokio::spawn(async move {
            let change = vision.wishes(&was, &before, &words, hold).await;
            let _ = tx.send(Ev::Wishes(Wishes { ms: t0.elapsed().as_millis() as u64, again, before, words, was, change }));
        });
    }

    pub(super) fn on_wishes(&mut self, w: Wishes) {
        self.kept.busy = false;
        let Some(m) = &self.kept.memory else { return };
        let now = m.preferences();
        let mut out = json!({"ms": w.ms, "again": w.again});
        let change = w.change.and_then(|c| if now == w.was { Ok(c) } else { Err("偏好刚被改过".into()) });
        let done = change.and_then(|c| {
            let (text, new, gone) = memory::changed(&now, &c);
            (out["added"], out["removed"]) = (self.log.private(&new.join("\n")), self.log.private(&gone.join("\n")));
            if !(new.is_empty() && gone.is_empty()) {
                m.set_preferences(&text).map_err(|e| format!("{e:#}"))?;
            }
            Ok((new, gone))
        });
        if let Err(e) = &done {
            out["error"] = json!(e);
        }
        self.log.ev("wishes", out);
        let note = match done {
            Ok((new, gone)) if new.is_empty() && gone.is_empty() && memory::hide(&w.words) != w.words => "密码和 key 不会记下".to_string(),
            Ok((new, gone)) if new.is_empty() && gone.is_empty() => "偏好没有变化".to_string(),
            Ok((new, gone)) if new.is_empty() => format!("已去掉偏好：{}", clip(&gone.join("；"), NOTE)),
            Ok((new, _)) => format!("已记住偏好：{}", clip(&new.join("；"), NOTE)),
            Err(_) if !w.again => return self.ask_wishes(w.before, w.words, true),
            Err(e) => {
                say!("！{e}");
                "偏好没有记下".into()
            }
        };
        say!("◆ {note}");
        self.emit_progress("acting", &note, false, 0);
    }

    pub(super) fn put_on_record(&self, t: &Task, ending: &'static str) {
        let Some(m) = self.kept.memory.as_ref().filter(|m| m.records() && !self.practice && !t.steps.is_empty()) else { return };
        let at = |i: Instant| Local::now() - TimeDelta::from_std(i.elapsed()).unwrap_or_default();
        let to: DateTime<Local> = at(t.touched);
        let from = t.begun.map_or(to, |b| at(b.0).min(to));
        let acts: Vec<&Action> = t.steps.iter().filter(|s| !s.mark && s.result.starts_with(DONE)).flat_map(|s| &s.acts).collect();
        let mut opened: Vec<String> = vec![];
        for a in &acts {
            if let Action::OpenApp { name } = a && !opened.contains(name) {
                opened.push(name.clone());
            }
        }
        let words = |kind: &str| t.steps.iter().filter(|s| s.text.starts_with(kind)).filter_map(|s| s.words.clone()).collect();
        let e = Entry { said: t.heard.clone(), name: t.called.clone(), opened, steps: acts.len(), notes: words("take_note("), answers: words("reply("), ending };
        if let Err(e) = m.record(from, to, &e) {
            say!("！使用记录未写入：{e:#}");
            self.log.ev("record_failed", json!({"error": format!("{e:#}")}));
        }
    }

    pub(super) fn past_days(&mut self, flight: u64, call: String, from: String, to: String) {
        self.counter += 1;
        let (id, today) = (self.counter as usize, Local::now().date_naive());
        let day = |s: &str| s.trim().parse::<NaiveDate>().ok();
        let result = match (day(&from), day(&to), &self.kept.memory) {
            (_, _, None) => "failed: nothing is recorded here".into(),
            (Some(a), Some(b), Some(m)) => m.told(a, b, today),
            _ => "failed: write the days like 2026-12-26".into(),
        };
        self.log.ev("past_days", json!({"from": from, "to": to, "chars": result.chars().count()}));
        let a = Action::PastDays { from, to };
        say!("→ {}", a.label());
        self.task.steps.push(Step { flight, call, private: true, mark: true, ..Step::plain(id, &a.describe(), &a.label(), &result) });
        (self.task.engaged, self.task.touched) = (true, Instant::now());
        self.ask("looked back");
    }
}
