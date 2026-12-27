use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::refusal::Refusal;

const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(60 * 60);
/// How many counts are kept at most.
const MOST: usize = 50_000;

/// Whose mistakes are counted together. Browsers a person has signed in on
/// have a count of their own, so strangers only ever hold up each other.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Address(IpAddr),
    Strangers,
    Known(i64),
    /// The own password, asked for again.
    Person(i64),
    /// New passwords tried where another person has one, since the answer
    /// tells whether it is theirs.
    Choosing(i64),
    Code(i64),
    KnownCode(i64),
    Reset(IpAddr),
    /// Resets from behind a proxy that nobody has named.
    Resets,
    /// Secrets tried on a server whose key is locked.
    Start(IpAddr),
}

struct Rule {
    window: Duration,
    free: u32,
    /// Pauses that grow up to a minute instead of a wait for the window to end.
    pauses: bool,
}

impl Key {
    pub fn address(ip: IpAddr) -> Key {
        Key::Address(block(ip))
    }

    pub fn reset(origin: Option<IpAddr>) -> Key {
        origin.map_or(Key::Resets, |ip| Key::Reset(block(ip)))
    }

    /// Knows no browsers yet, so it takes a whole IPv6 site together, which has
    /// networks without end.
    pub fn start(ip: IpAddr) -> Key {
        Key::Start(match ip {
            IpAddr::V6(ip) => IpAddr::V6((ip.to_bits() >> 80 << 80).into()),
            v4 => v4,
        })
    }

    /// Somebody who has only the password must not use up the codes of its owner.
    pub fn code(person: i64, known: Option<i64>) -> Key {
        if known == Some(person) { Key::KnownCode(person) } else { Key::Code(person) }
    }

    fn rule(&self) -> Rule {
        let (window, free, pauses) = match self {
            Key::Address(_) => (15 * MINUTE, 10, false),
            Key::Strangers | Key::Known(_) | Key::Person(_) | Key::Start(_) => (HOUR, 5, true),
            Key::Choosing(_) => (HOUR, 5, false),
            Key::Code(_) | Key::KnownCode(_) => (15 * MINUTE, 5, false),
            Key::Reset(_) => (10 * MINUTE, 5, false),
            Key::Resets => (10 * MINUTE, 5, true),
        };
        Rule { window, free, pauses }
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

    fn wait(&self, keys: &[Key], now: Instant) -> Duration {
        let counts = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let wait = |key: &Key| {
            let (rule, count) = (key.rule(), counts.get(key)?);
            if count.n < rule.free {
                return None;
            }
            let end = count.first + rule.window;
            let until = if rule.pauses { end.min(count.last + MINUTE.min(Duration::from_secs(1 << (count.n - rule.free).min(6)))) } else { end };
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

    #[test]
    fn an_address_has_ten_tries_in_a_quarter_of_an_hour() {
        let (limits, start) = (Limits::default(), Instant::now());
        let key = [Key::address("203.0.113.9".parse().unwrap())];
        for n in 0..10 {
            assert_eq!(limits.wait(&key, start), Duration::ZERO, "{n}");
            limits.count_at(&key, start);
        }
        assert_eq!(limits.wait(&key, start + seconds(60)), 14 * MINUTE);
        assert_eq!(limits.wait(&[Key::address("203.0.113.10".parse().unwrap())], start), Duration::ZERO);
        assert_eq!(limits.wait(&key, start + 15 * MINUTE), Duration::ZERO);
        limits.count_at(&key, start + 15 * MINUTE);
        assert_eq!(limits.wait(&key, start + 15 * MINUTE), Duration::ZERO);
    }

    #[test]
    fn pauses_grow_and_stop_at_a_minute() {
        let (limits, start) = (Limits::default(), Instant::now());
        let key = [Key::Strangers];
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
        let key = |ip: &str| Key::address(ip.parse().unwrap());
        assert_eq!(key("2001:db8:1:2::1"), key("2001:db8:1:2:ffff::9"));
        assert_ne!(key("2001:db8:1:2::1"), key("2001:db8:1:3::1"));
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
