//! A second AI, when the user has chosen one. It goes on where the first can't: its service is down, the account is
//! empty, the key no longer good. And when the first gets nowhere, it is asked what it would do: another mind sees
//! what one that went in circles doesn't.
//!
//! Nothing is asked of it, and nothing goes to it, before one of these happens.

use chuck_core::Models;
use chuck_model::{ChatModel, ModelError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// It answers, and with these models.
pub struct Ready {
    pub model: Arc<dyn ChatModel>,
    pub models: Models,
    /// How long a conversation with it may be, in letters.
    pub chars: usize,
}

pub type Open = Box<dyn Fn() -> Result<Ready, String> + Send + Sync>;

/// What was found when it was asked for: it, or why not (and when that is worth another look; never, when waiting
/// doesn't help).
type Found = Option<Result<Arc<Ready>, (String, Option<Instant>)>>;

#[derive(Default)]
struct Away {
    /// The first isn't asked again before this.
    until: Option<Instant>,
    /// How often in a row it was found away.
    times: u32,
    /// Why waiting won't help it ("" while it may).
    hard: String,
}

pub struct Second {
    /// Whose AI the first is, and whose this one: "SiliconFlow", "OpenRouter".
    pub first: String,
    pub name: String,
    /// The address it is asked at.
    pub base: String,
    pub goes_on: bool,
    pub advises: bool,
    open: Open,
    ready: Mutex<Found>,
    away: Mutex<Away>,
}

/// Waiting doesn't help against these: the account's owner has to do something.
pub(crate) fn hard(e: &ModelError) -> bool {
    matches!(e, ModelError::NoCredit(_) | ModelError::FreeUsedUp | ModelError::Unauthorized | ModelError::Forbidden(_) | ModelError::Http { status: 404 | 410, .. })
}

/// How long the first is left alone after the first time, and at most.
const REST: Duration = Duration::from_secs(120);
const LONGEST: Duration = Duration::from_secs(30 * 60);
/// One that couldn't be had is looked for again after this.
const LOOK_AGAIN: Duration = Duration::from_secs(60);

impl Second {
    pub fn new(first: &str, name: &str, base: &str, open: Open) -> Second {
        Second { first: first.into(), name: name.into(), base: base.into(), goes_on: true, advises: true, open, ready: Mutex::default(), away: Mutex::default() }
    }

    /// Ready to be asked (found out once). Err: why it can't be.
    pub fn ready(&self) -> Result<Arc<Ready>, String> {
        let mut r = self.ready.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(&*r, Some(Err((_, Some(t)))) if *t <= Instant::now()) {
            *r = None;
        }
        let r = r.get_or_insert_with(|| (self.open)().map(Arc::new).map_err(|e| (e, Some(Instant::now() + LOOK_AGAIN))));
        r.as_ref().map(Arc::clone).map_err(|e| e.0.clone())
    }

    /// The one that answers in place of the first just now.
    pub fn now(&self) -> Option<Arc<Ready>> {
        let there = self.away.lock().unwrap_or_else(|e| e.into_inner()).until.is_some_and(|t| t > Instant::now());
        if there { self.ready().ok() } else { None }
    }

    /// The first failed with this: does the second go on? What the user hears then.
    pub fn take_over(&self, e: &ModelError) -> Option<String> {
        let hard = hard(e);
        if !self.goes_on || !hard && !e.transient() {
            return None;
        }
        let ready = self.ready().ok()?;
        let mut a = self.away.lock().unwrap_or_else(|e| e.into_inner());
        let again = a.times > 0;
        a.until = Some(Instant::now() + if hard { LONGEST } else { (REST * 2u32.pow(a.times.min(4))).min(LONGEST) });
        a.times += 1;
        a.hard = if hard { e.why() } else { String::new() };
        let who = format!("{} at {} goes on", ready.models.main.rsplit('/').next().unwrap_or_default(), self.name);
        Some(match e {
            ModelError::FreeUsedUp => format!("Today's free requests at {} are used up: {who}", self.first),
            ModelError::NoCredit(_) => format!("The account at {} is out of credit: {who}. Top it up when you can", self.first),
            ModelError::Unauthorized => format!("{} no longer takes the key: {who}. A new key goes into Settings › AI", self.first),
            _ if hard => format!("{} doesn't let this account use its model: {who}", self.first),
            _ if again => format!("{} still isn't answering: {who}", self.first),
            _ => format!("{} isn't answering ({}): {who} until it does", self.first, chuck_core::evidence::clip(&e.why(), 100)),
        })
    }

    /// The second failed as well: with this. True: the first is worth another try.
    pub fn failed(&self, e: &ModelError) -> bool {
        let mut a = self.away.lock().unwrap_or_else(|e| e.into_inner());
        if !e.transient() {
            *self.ready.lock().unwrap_or_else(|e| e.into_inner()) = Some(Err((e.why(), None)));
        }
        if a.hard.is_empty() || !e.transient() {
            a.until = None;
            return true;
        }
        false
    }

    /// Why it was of no use, when it was asked and wasn't.
    pub fn no_use(&self) -> Option<String> {
        let r = self.ready.lock().unwrap_or_else(|e| e.into_inner());
        r.as_ref().and_then(|r| r.as_ref().err()).map(|e| format!("{} couldn't go on for it: {}", self.name, e.0))
    }

    /// The first has answered. What the user hears, when it had been away.
    pub fn back(&self) -> Option<String> {
        let mut a = self.away.lock().unwrap_or_else(|e| e.into_inner());
        (std::mem::take(&mut *a).times > 0).then(|| format!("{} answers again and goes on itself", self.first))
    }

    /// Which of its models does what `model` does for the first.
    pub fn instead(ready: &Ready, first: &Models, model: &str) -> String {
        if model == first.vision && model != first.main && !ready.models.vision.is_empty() { ready.models.vision.clone() } else { ready.models.main.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn second() -> Second {
        Second::new("One", "Two", "", Box::new(|| Ok(Ready { model: Arc::new(chuck_model::Scripted::new()), models: Models { main: "a/two".into(), vision: "a/eyes".into() }, chars: 1000 })))
    }

    #[test]
    fn it_goes_on_only_where_the_first_cant() {
        let s = second();
        assert!(s.now().is_none() && s.back().is_none());
        for e in [ModelError::Declined("no".into()), ModelError::TooLong("x".into()), ModelError::Http { status: 400, message: "x".into() }, ModelError::Stopped] {
            assert_eq!(s.take_over(&e), None, "{e}");
        }
        let told = s.take_over(&ModelError::Timeout).unwrap();
        assert!(told.contains("One isn't answering") && told.contains("two at Two goes on"), "{told}");
        assert!(s.now().is_some() && s.back().is_some() && s.now().is_none() && s.back().is_none());
        // both are away: the first is tried again; when waiting doesn't help the first, the second is waited for
        assert!(s.take_over(&ModelError::Timeout).is_some() && s.failed(&ModelError::Timeout) && s.now().is_none());
        assert!(s.take_over(&ModelError::NoCredit("0".into())).unwrap().contains("out of credit") && !s.failed(&ModelError::Timeout) && s.now().is_some());
        // one that can't answer at all isn't asked again
        assert!(s.failed(&ModelError::Unauthorized) && s.now().is_none() && s.take_over(&ModelError::Timeout).is_none());
        let off = Second { goes_on: false, ..second() };
        assert!(off.take_over(&ModelError::Timeout).is_none());
    }

    #[test]
    fn eyes_stand_in_for_eyes() {
        let r = second().ready().unwrap();
        let first = Models { main: "m".into(), vision: "v".into() };
        assert_eq!((Second::instead(&r, &first, "m").as_str(), Second::instead(&r, &first, "v").as_str()), ("a/two", "a/eyes"));
    }
}
