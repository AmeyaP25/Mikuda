//! Tab while a question waits for it: which press answers, and which belong
//! to the app in front. The same on every system; each watcher asks here.

#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]

use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};

/// A key that is held comes again at least this often. Tab later than this is
/// a new press, whose letting go was missed.
const REPEATS: Duration = Duration::from_millis(1500);

/// What to do with a Tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tabbed {
    /// A key like all others.
    Pass,
    /// It answers the question. The app never gets it.
    Counts,
    /// The rest of that press: held down, or let go. The app gets nothing.
    Swallow,
}

/// Tab while a question waits for it. The app in front must not get that one
/// press, from going down to coming up, and must get every other.
pub struct Tab {
    pub when: Option<(Duration, Duration)>,
    /// When the press that counted was last seen down.
    held: Option<Duration>,
}

impl Tab {
    /// `alone` looks whether nothing else is held, and is asked only when it
    /// matters.
    pub fn key(
        &mut self,
        down: bool,
        real: bool,
        alone: impl Fn() -> bool,
        now: Duration,
    ) -> Tabbed {
        if !real {
            return Tabbed::Pass;
        }
        if !down {
            return match self.held.take() {
                Some(_) => Tabbed::Swallow,
                None => Tabbed::Pass,
            };
        }
        if let Some(last) = self.held
            && now.saturating_sub(last) < REPEATS
        {
            self.held = Some(now);
            return Tabbed::Swallow;
        }
        self.held = None;
        let open = self
            .when
            .is_some_and(|(from, until)| now >= from && now < until);
        if open && alone() {
            self.when = None;
            self.held = Some(now);
            return Tabbed::Counts;
        }
        Tabbed::Pass
    }
}

static TAB: Mutex<Tab> = Mutex::new(Tab {
    when: None,
    held: None,
});

pub fn tab() -> MutexGuard<'static, Tab> {
    TAB.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(time: u64) -> Duration {
        Duration::from_millis(time)
    }

    fn waiting() -> Tab {
        Tab {
            when: Some((ms(1000), ms(5000))),
            held: None,
        }
    }

    #[test]
    fn one_tab_counts_and_the_app_gets_none_of_it() {
        let mut tab = waiting();
        assert_eq!(tab.key(true, true, || true, ms(2000)), Tabbed::Counts);
        // Held down: still that press.
        assert_eq!(tab.key(true, true, || true, ms(2500)), Tabbed::Swallow);
        assert_eq!(tab.key(true, true, || true, ms(2530)), Tabbed::Swallow);
        assert_eq!(tab.key(false, true, || true, ms(2600)), Tabbed::Swallow);
        // The next one is the app's.
        assert_eq!(tab.key(true, true, || true, ms(2700)), Tabbed::Pass);
        assert_eq!(tab.key(false, true, || true, ms(2800)), Tabbed::Pass);
    }

    #[test]
    fn every_other_tab_goes_to_the_app() {
        // A program's, with another key or already held, too early, too late.
        for (real, alone, at) in [
            (false, true, 2000),
            (true, false, 2000),
            (true, true, 999),
            (true, true, 5000),
        ] {
            let mut tab = waiting();
            let seen = tab.key(true, real, || alone, ms(at));
            assert_eq!(seen, Tabbed::Pass, "{real} {alone} {at}");
            assert_eq!(tab.key(false, real, || alone, ms(at)), Tabbed::Pass);
        }
        let mut none = Tab {
            when: None,
            held: None,
        };
        assert_eq!(none.key(true, true, || true, ms(2000)), Tabbed::Pass);
        // Letting go was missed: a later press is a new one.
        let mut lost = waiting();
        lost.key(true, true, || true, ms(2000));
        assert_eq!(lost.key(true, true, || true, ms(4000)), Tabbed::Pass);
    }
}
