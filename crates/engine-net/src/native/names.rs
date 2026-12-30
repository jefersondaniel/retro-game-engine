//! Looks up the names of the servers. The system's way to do that can take many
//! seconds and cannot be stopped, so a few threads do it for all links together.

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use engine_core::host::threads;

use super::addresses::address_towards;
use super::servers::Place;
use super::sockets::Waker;
use crate::server::Address;

/// Names that are looked up at once, however many links ask. The Vita's C library keeps
/// the result in one place for all threads, so a second lookup would change the first's.
const MOST_AT_ONCE: usize = if cfg!(target_os = "vita") { 1 } else { 8 };

/// A server's place in the list and its addresses, or none.
type Answer = (usize, Vec<Place>);

/// What a link asked for. Dropping it takes back what was not started yet.
pub(super) struct Answers {
    answers: Receiver<Answer>,
    _wanted: Arc<()>,
}

impl Answers {
    pub(super) fn next(&self) -> Option<Answer> {
        self.answers.try_recv().ok()
    }
}

/// Wakes the network thread with each answer.
pub(super) fn look_up<'a>(
    servers: impl Iterator<Item = (usize, &'a Address)>,
    waker: impl Fn() -> Waker,
) -> Answers {
    SYSTEM.look_up(servers, waker)
}

static SYSTEM: Lookups = Lookups::new(|host, port| {
    let found = (host, port).to_socket_addrs();
    if found.is_err() {
        log::warn!("rge-net: the name of a server was not found");
    }
    found.map(places).unwrap_or_default()
});

struct Lookups {
    names: Mutex<Names>,
    resolve: fn(&str, u16) -> Vec<Place>,
}

struct Names {
    /// Those that wait or are being looked up, each once.
    all: Vec<Name>,
    threads: usize,
}

struct Name {
    host: String,
    port: u16,
    started: bool,
    asking: Vec<Asking>,
}

struct Asking {
    index: usize,
    tell: Sender<Answer>,
    wanted: Weak<()>,
    waker: Waker,
}

impl Lookups {
    const fn new(resolve: fn(&str, u16) -> Vec<Place>) -> Self {
        let names = Names {
            all: Vec::new(),
            threads: 0,
        };
        Self {
            names: Mutex::new(names),
            resolve,
        }
    }

    fn look_up<'a>(
        &'static self,
        servers: impl Iterator<Item = (usize, &'a Address)>,
        waker: impl Fn() -> Waker,
    ) -> Answers {
        let (tell, answers) = channel();
        let wanted = Arc::new(());
        let mut names = self.names();
        for (index, Address { host, port, .. }) in servers {
            if let Ok(ip) = host.parse::<IpAddr>() {
                let _ = tell.send((index, places([(ip, *port).into()])));
                continue;
            }
            let asking = Asking {
                index,
                tell: tell.clone(),
                wanted: Arc::downgrade(&wanted),
                waker: waker(),
            };
            let same = |name: &&mut Name| (&name.host, name.port) == (host, *port);
            match names.all.iter_mut().find(same) {
                Some(name) => name.asking.push(asking),
                None => names.all.push(Name {
                    host: host.clone(),
                    port: *port,
                    started: false,
                    asking: vec![asking],
                }),
            }
        }
        names.forget_abandoned();
        let waiting = names.all.iter().filter(|name| !name.started).count();
        for _ in 0..waiting.min(MOST_AT_ONCE - names.threads) {
            if threads::spawn("rge-net names", move || self.work()).is_err() {
                break;
            }
            names.threads += 1;
        }
        if names.threads == 0 {
            // No thread will ever answer.
            for asking in names.all.drain(..).flat_map(|name| name.asking) {
                asking.answer(Vec::new());
            }
        }
        Answers {
            answers,
            _wanted: wanted,
        }
    }

    /// One thread's work: name after name until none waits.
    fn work(&self) {
        let mut names = self.names();
        loop {
            names.forget_abandoned();
            if threads::ending() {
                names.all.retain(|name| name.started);
            }
            let Some(name) = names.all.iter_mut().find(|name| !name.started) else {
                names.threads -= 1;
                return;
            };
            name.started = true;
            let (host, port) = (name.host.clone(), name.port);
            drop(names);
            // Whatever happens in there, or a logger does: the names and the count of threads
            // have to stay right for the links to come.
            let resolve = AssertUnwindSafe(|| (self.resolve)(&host, port));
            let places = catch_unwind(resolve).unwrap_or_default();
            names = self.names();
            let done = |name: &Name| (&name.host, name.port) == (&host, port);
            if let Some(index) = names.all.iter().position(done) {
                for asking in names.all.remove(index).asking {
                    let _ = catch_unwind(AssertUnwindSafe(|| asking.answer(places.clone())));
                }
            }
        }
    }

    fn names(&self) -> MutexGuard<'_, Names> {
        self.names.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Names {
    /// Links that ended want nothing any more. What was started has to finish.
    fn forget_abandoned(&mut self) {
        for name in &mut self.all {
            name.asking
                .retain(|asking| asking.wanted.strong_count() > 0);
        }
        self.all
            .retain(|name| name.started || !name.asking.is_empty());
    }
}

impl Asking {
    fn answer(self, places: Vec<Place>) {
        let _ = self.tell.send((self.index, places));
        self.waker.wake();
    }
}

/// The first address of each kind.
fn places(all: impl IntoIterator<Item = SocketAddr>) -> Vec<Place> {
    let mut places: Vec<Place> = Vec::new();
    for at in all {
        if !places
            .iter()
            .any(|place| place.at.is_ipv4() == at.is_ipv4())
        {
            places.push(Place {
                at,
                from: address_towards(at),
            });
        }
    }
    places
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::Duration;

    use super::*;
    use crate::native::sockets::Sockets;

    static STARTED: AtomicUsize = AtomicUsize::new(0);
    /// Held while the names cannot be looked up.
    static OUTAGE: Mutex<()> = Mutex::new(());
    static SLOW: Lookups = Lookups::new(|_, port| {
        STARTED.fetch_add(1, Ordering::SeqCst);
        drop(OUTAGE.lock());
        places([([192, 0, 2, 1], port).into()])
    });

    fn ask(hosts: &[String]) -> Answers {
        let read = |host| Address::read(&format!("stun:{host}")).unwrap();
        let servers: Vec<_> = hosts.iter().map(read).collect();
        let sockets = Sockets::bind(&[]).unwrap();
        SLOW.look_up(servers.iter().enumerate(), || sockets.waker())
    }

    #[test]
    fn a_lookup_that_panics_holds_nothing_up() {
        static BROKEN: Lookups = Lookups::new(|_, _| panic!("this is part of the test"));
        for _ in 0..MOST_AT_ONCE + 1 {
            let server = Address::read("stun:a.example").unwrap();
            let sockets = Sockets::bind(&[]).unwrap();
            let answers = BROKEN.look_up([(3, &server)].into_iter(), || sockets.waker());
            let answer = answers
                .answers
                .recv_timeout(Duration::from_secs(5))
                .unwrap();
            assert_eq!((answer.0, answer.1.len()), (3, 0));
        }
        while BROKEN.names().threads > 0 {
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn links_that_come_and_go_do_not_pile_up_lookups() {
        let outage = OUTAGE.lock().unwrap();
        let same = ["a.example".to_owned()];
        for _ in 0..200 {
            ask(&same);
        }
        for n in 0..200 {
            ask(&[format!("other{n}.example")]);
        }
        let wanted = ask(&["a.example".to_owned(), "last.example".to_owned()]);
        assert!(SLOW.names().threads <= MOST_AT_ONCE);
        assert!(SLOW.names().all.len() <= MOST_AT_ONCE + 2);
        assert!(wanted.next().is_none());
        drop(outage);
        let mut answers = Vec::new();
        for _ in 0..1000 {
            answers.extend(wanted.next().map(|(index, places)| (index, places.len())));
            if answers.len() == 2 && SLOW.names().threads == 0 {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        answers.sort();
        assert_eq!(answers, [(0, 1), (1, 1)]);
        assert_eq!(SLOW.names().threads, 0);
        assert!(
            STARTED.load(Ordering::SeqCst) <= MOST_AT_ONCE + 2,
            "the abandoned ones never started"
        );
    }
}
