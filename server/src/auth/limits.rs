use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::refusal::Refusal;

const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(60 * 60);
/// Mistakes in one window after which every pause is a minute. One address
/// alone does not get that far.
const CROWD: u32 = 100;
/// Mistakes from which an address counts as one that guesses.
const GUESSING: u32 = 3;
/// How long the mistakes of others hold up a sign-in.
const SHORT: Duration = Duration::from_secs(10);
/// How many counts are kept at most.
const MOST: usize = 50_000;

/// Whose mistakes are counted together. Browsers a person has signed in on
/// have a count of their own, so strangers only ever hold up each other.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Address(IpAddr),
    /// Everybody behind a proxy that nobody has named.
    Unnamed,
    Strangers,
    Known(i64),
    /// The own password, asked for again.
    Person(i64),
    /// New passwords tried where another person has one, since the answer
    /// tells whether it is theirs.
    Choosing(i64),
    /// The same for somebody with a code from the console or an invitation, whom
    /// a session of that person must not hold up.
    ChoosingByCode(i64),
    Code(i64),
    KnownCode(i64),
    Reset(IpAddr),
    /// Resets from behind a proxy that nobody has named.
    Resets,
    /// Secrets tried on a server whose key is locked.
    Start(IpAddr),
    /// The same from behind a proxy that nobody has named.
    Starts,
}

struct Rule {
    window: Duration,
    free: u32,
    /// How long the growing pauses get. Without them the wait lasts until the
    /// window ends.
    longest: Option<Duration>,
}

impl Key {
    pub fn address(origin: Option<IpAddr>) -> Key {
        origin.map_or(Key::Unnamed, |ip| Key::Address(block(ip)))
    }

    pub fn reset(origin: Option<IpAddr>) -> Key {
        origin.map_or(Key::Resets, |ip| Key::Reset(block(ip)))
    }

    /// Knows no browsers yet, so it takes a whole IPv6 site together, which has
    /// networks without end.
    pub fn start(origin: Option<IpAddr>) -> Key {
        origin.map_or(Key::Starts, |ip| {
            Key::Start(match ip {
                IpAddr::V6(ip) => IpAddr::V6((ip.to_bits() >> 80 << 80).into()),
                v4 => v4,
            })
        })
    }

    /// Somebody who has only the password must not use up the codes of its owner.
    pub fn code(person: i64, known: Option<i64>) -> Key {
        if known == Some(person) { Key::KnownCode(person) } else { Key::Code(person) }
    }

    fn rule(&self) -> Rule {
        let (window, free, longest) = match self {
            Key::Address(_) | Key::Unnamed => (HOUR, 10, Some(MINUTE)),
            // Short, since the one who guesses holds up everybody else here.
            Key::Strangers | Key::Starts => (HOUR, 5, Some(SHORT)),
            Key::Known(_) | Key::Person(_) | Key::Start(_) => (HOUR, 5, Some(MINUTE)),
            Key::Choosing(_) | Key::ChoosingByCode(_) => (HOUR, 5, None),
            Key::Code(_) | Key::KnownCode(_) => (15 * MINUTE, 5, None),
            Key::Reset(_) | Key::Resets => (10 * MINUTE, 5, Some(Duration::from_secs(8))),
        };
        Rule { window, free, longest }
    }
}

/// What one connection holds, which for IPv6 is usually a whole /64.
pub fn block(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(ip) => IpAddr::V6((ip.to_bits() >> 64 << 64).into()),
        v4 => v4,
    }
}

struct Count {
    n: u32,
    first: Instant,
    last: Instant,
}

#[derive(Default)]
pub struct Limits(Mutex<HashMap<Key, Count>>);

impl Limits {
    /// Turns down a try while one of the keys has to wait.
    pub fn check(&self, keys: &[Key]) -> Result<(), Refusal> {
        let wait = self.wait(keys, Instant::now());
        if wait.is_zero() { Ok(()) } else { Err(Refusal::Throttled(wait)) }
    }

    /// Counts a mistake.
    pub fn count(&self, keys: &[Key]) {
        self.count_at(keys, Instant::now());
    }

    /// How long to wait for a short pause that only others have caused. Whoever
    /// waits for its end comes before the one who asks again and again.
    pub fn pause_of_others(&self, keys: &[Key]) -> Duration {
        self.pause_of_others_at(keys, Instant::now())
    }

    fn pause_of_others_at(&self, keys: &[Key], now: Instant) -> Duration {
        let [own @ Key::Address(_), Key::Strangers] = keys else { return Duration::ZERO };
        let guesses = {
            let counts = self.0.lock().unwrap_or_else(|e| e.into_inner());
            counts.get(own).is_some_and(|c| c.n >= GUESSING && now < c.first + own.rule().window)
        };
        let wait = self.wait(keys, now);
        if guesses || wait > SHORT { Duration::ZERO } else { wait }
    }

    fn wait(&self, keys: &[Key], now: Instant) -> Duration {
        let counts = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let wait = |key: &Key| {
            let (rule, count) = (key.rule(), counts.get(key)?);
            if count.n < rule.free {
                return None;
            }
            let end = count.first + rule.window;
            let until = rule.longest.map_or(end, |longest| {
                let longest = if count.n < CROWD { longest } else { MINUTE };
                end.min(count.last + longest.min(Duration::from_secs(1 << (count.n - rule.free).min(6))))
            });
            Some(until.saturating_duration_since(now))
        };
        keys.iter().filter_map(wait).max().unwrap_or_default()
    }

    fn count_at(&self, keys: &[Key], now: Instant) {
        let mut counts = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for key in keys {
            if counts.len() >= MOST {
                counts.retain(|key, count| now < count.first + key.rule().window);
            }
            if counts.len() >= MOST {
                // A flood of addresses costs their counts and nobody else's.
                counts.retain(|key, _| !matches!(key, Key::Address(_) | Key::Reset(_) | Key::Start(_)));
            }
            let count = counts.entry(key.clone()).or_insert(Count { n: 0, first: now, last: now });
            if now >= count.first + key.rule().window {
                *count = Count { n: 0, first: now, last: now };
            }
            count.n += 1;
            count.last = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn at(ip: &str) -> Key {
        Key::address(Some(ip.parse().unwrap()))
    }

    /// Guesses as soon as it is allowed to for an hour, each time as `keys` says.
    fn guesses_in_an_hour(limits: &Limits, start: Instant, keys: impl Fn(u32) -> [Key; 2]) -> u32 {
        let (mut now, mut n) = (start, 0);
        while now < start + HOUR {
            let wait = limits.wait(&keys(n), now);
            if wait.is_zero() {
                limits.count_at(&keys(n), now);
                n += 1;
            }
            now += wait;
        }
        n
    }

    #[test]
    fn whoever_guesses_from_one_address_holds_up_the_others_for_ten_seconds_at_most() {
        let (limits, start) = (Limits::default(), Instant::now());
        let guesses = guesses_in_an_hour(&limits, start, |_| [at("203.0.113.9"), Key::Strangers]);
        assert_eq!(guesses, 74);
        let last = start + HOUR - seconds(1);
        limits.count_at(&[at("203.0.113.9"), Key::Strangers], last);
        assert!(limits.wait(&[at("203.0.113.9"), Key::Strangers], last) <= MINUTE);
        assert!(limits.wait(&[at("203.0.113.10"), Key::Strangers], last) <= seconds(10));
    }

    #[test]
    fn many_addresses_together_are_slowed_down_to_a_guess_a_minute() {
        let (limits, start) = (Limits::default(), Instant::now());
        let guesses = guesses_in_an_hour(&limits, start, |n| [Key::Address(IpAddr::V4(n.into())), Key::Strangers]);
        assert_eq!(guesses, 144);
    }

    #[test]
    fn only_an_address_that_hardly_made_a_mistake_waits_for_the_others() {
        let (limits, start) = (Limits::default(), Instant::now());
        let (guesser, other) = ([at("203.0.113.9"), Key::Strangers], [at("203.0.113.10"), Key::Strangers]);
        for _ in 0..6 {
            limits.count_at(&guesser, start);
        }
        assert_eq!(limits.pause_of_others_at(&guesser, start), Duration::ZERO);
        assert_eq!(limits.pause_of_others_at(&other, start), seconds(2));
        assert_eq!(limits.pause_of_others_at(&[Key::Unnamed, Key::Strangers], start), Duration::ZERO);
        for _ in 0..CROWD {
            limits.count_at(&[Key::Strangers], start);
        }
        assert_eq!(limits.pause_of_others_at(&other, start), Duration::ZERO);
    }

    #[test]
    fn wrong_reset_codes_cause_short_pauses() {
        let (limits, start) = (Limits::default(), Instant::now());
        for key in [[Key::reset(None)], [Key::reset(Some("203.0.113.9".parse().unwrap()))]] {
            for _ in 0..50 {
                limits.count_at(&key, start);
            }
            assert_eq!(limits.wait(&key, start), seconds(8));
        }
    }

    #[test]
    fn pauses_grow_and_stop_at_a_minute() {
        let (limits, start) = (Limits::default(), Instant::now());
        let key = [Key::Known(1)];
        let mut waits = vec![];
        for _ in 0..13 {
            limits.count_at(&key, start);
            waits.push(limits.wait(&key, start).as_secs());
        }
        assert_eq!(waits, [0, 0, 0, 0, 1, 2, 4, 8, 16, 32, 60, 60, 60]);
        assert_eq!(limits.wait(&key, start + HOUR), Duration::ZERO);
    }

    #[test]
    fn the_longest_wait_counts() {
        let (limits, start) = (Limits::default(), Instant::now());
        for _ in 0..5 {
            limits.count_at(&[Key::Code(1), Key::Person(1)], start);
        }
        assert_eq!(limits.wait(&[Key::Person(1), Key::Code(1), Key::Code(2)], start), 15 * MINUTE);
    }

    #[test]
    fn neighbours_in_one_network_share_a_count() {
        assert_eq!(at("2001:db8:1:2::1"), at("2001:db8:1:2:ffff::9"));
        assert_ne!(at("2001:db8:1:2::1"), at("2001:db8:1:3::1"));
    }

    #[test]
    fn a_flood_of_addresses_does_not_wipe_the_count_of_a_person() {
        let (limits, start) = (Limits::default(), Instant::now());
        for _ in 0..5 {
            limits.count_at(&[Key::Code(1)], start);
        }
        for n in 0..MOST as u32 + 10 {
            limits.count_at(&[Key::Address(IpAddr::V4(n.into()))], start);
        }
        assert!(!limits.wait(&[Key::Code(1)], start).is_zero());
        assert!(limits.0.lock().unwrap().len() <= MOST);
    }
}
