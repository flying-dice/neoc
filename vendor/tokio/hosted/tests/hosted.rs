//! A runtime with no threads, whose host is another runtime of the same process.
use std::os::fd::BorrowedFd;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use neocs::io::{Interest, unix::AsyncFd};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::runtime::hosted::{Host, Ready};
use tokio::runtime::{Builder, Handle, Runtime};

struct On(neocs::runtime::Handle, Arc<OnceLock<Handle>>, Arc<AtomicUsize>);
impl Host for On {
    fn ready(&self, task: Ready, yields: bool) {
        let own = self.1.clone();
        self.0.spawn(async move {
            if yields {
                neocs::task::yield_now().await;
            }
            task.run(own.get().unwrap());
        });
    }
    fn block(&self, f: &mut dyn FnMut()) {
        self.2.fetch_add(1, SeqCst);
        neocs::task::block_in_place(f);
    }
}

fn both(threads: usize) -> (neocs::runtime::Runtime, Runtime, Arc<AtomicUsize>) {
    let host = neocs::runtime::Builder::new_multi_thread().worker_threads(threads).thread_name("host").enable_all().build().unwrap();
    let (own, blocked) = (Arc::new(OnceLock::new()), Arc::new(AtomicUsize::new(0)));
    let on = On(host.handle().clone(), own.clone(), blocked.clone());
    let (runtime, mut turns) = Builder::new_multi_thread().thread_name("its own").enable_all().build_hosted(Box::new(on)).unwrap();
    own.set(runtime.handle().clone()).unwrap();
    host.spawn(async move {
        let fd = unsafe { AsyncFd::register_with_interest(BorrowedFd::borrow_raw(turns.event_fd().unwrap()), Interest::READABLE) }.unwrap();
        loop {
            let next = turns.turn();
            if next == Some(Duration::ZERO) {
                neocs::task::yield_now().await;
                continue;
            }
            let ready = async { fd.readable().await.unwrap().clear_ready() };
            match next {
                None => ready.await,
                Some(next) => drop(neocs::time::timeout(next, ready).await),
            }
        }
    });
    (host, runtime, blocked)
}

fn wait<T: Send + 'static>(on: &Runtime, f: impl Future<Output = T> + Send + 'static) -> T {
    let (tell, told) = std::sync::mpsc::channel();
    on.spawn(async move { tell.send(f.await).unwrap_or(()) });
    told.recv_timeout(Duration::from_secs(30)).expect("it ends")
}

fn here() -> String {
    std::thread::current().name().unwrap_or_default().to_owned()
}

#[test]
fn tasks_run_on_the_hosts_threads_and_several_at_once() {
    let (_host, own, _) = both(2);
    let meet = Arc::new(std::sync::Barrier::new(2));
    let two: Vec<_> = (0..2).map(|_| { let meet = meet.clone(); own.spawn(async move { meet.wait(); here() }) }).collect();
    for one in two {
        assert_eq!(wait(&own, one).unwrap(), "host");
    }
}

#[test]
fn a_wake_queues_the_task_and_never_runs_it() {
    let (_host, own, _) = both(2);
    let (tell, told) = tokio::sync::oneshot::channel::<()>();
    let (on, seen) = (Arc::new(AtomicBool::new(false)), Arc::new(OnceLock::new()));
    let (inside, saw) = (on.clone(), seen.clone());
    let task = own.spawn(async move { told.await.unwrap(); saw.set((std::thread::current().id(), inside.load(SeqCst))).unwrap(); });
    std::thread::sleep(Duration::from_millis(20));
    let waker = own.spawn(async move { on.store(true, SeqCst); tell.send(()).unwrap(); let me = std::thread::current().id(); on.store(false, SeqCst); me });
    let waker = wait(&own, waker).unwrap();
    wait(&own, task).unwrap();
    let (thread, waking) = *seen.get().unwrap();
    assert!(!(waking && thread == waker), "it ran inside the wake");
}

#[test]
fn more_sockets_than_one_turn_takes_are_all_seen() {
    let (_host, own, _) = both(2);
    let met = own.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let (mut one, _) = listener.accept().await.unwrap();
                tokio::spawn(async move { let mut b = [0; 8]; while let Ok(n @ 1..) = one.read(&mut b).await { one.write_all(&b[..n]).await.unwrap(); } });
            }
        });
        let mut all = Vec::new();
        for _ in 0..1500 {
            all.push(tokio::net::TcpStream::connect(at).await.unwrap());
        }
        let all: Vec<_> = all.into_iter().map(|mut one| tokio::spawn(async move {
            for i in 0..50u64 { one.write_all(&i.to_le_bytes()).await.unwrap(); let mut b = [0; 8]; one.read_exact(&mut b).await.unwrap(); assert_eq!(b, i.to_le_bytes()); }
        })).collect();
        let mut met = 0;
        for one in all { tokio::time::timeout(Duration::from_secs(60), one).await.expect("no wake is lost").unwrap(); met += 1; }
        met
    });
    assert_eq!(met, 1500);
}

#[test]
fn a_nearer_timer_set_on_another_thread_is_on_time() {
    let (_host, own, _) = both(2);
    let far = own.spawn(async { tokio::time::sleep(Duration::from_secs(3600)).await });
    std::thread::sleep(Duration::from_millis(30));
    for _ in 0..20 {
        let began = Instant::now();
        own.block_on(async { tokio::time::sleep(Duration::from_millis(10)).await });
        let took = began.elapsed();
        assert!(took >= Duration::from_millis(10) && took < Duration::from_millis(500), "{took:?}");
    }
    far.abort();
}

#[test]
fn a_task_that_is_always_ready_leaves_room_for_the_others() {
    let (_host, own, _) = both(1);
    let stop = Arc::new(AtomicBool::new(false));
    let (stopped, always) = (stop.clone(), own.spawn({ let stop = stop.clone(); async move {
        let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
        // tokio's budget for each time a task runs is all that makes it wait
        while !stop.load(SeqCst) { tell.send(()).unwrap(); told.recv().await.unwrap(); }
    } }));
    let began = Instant::now();
    wait(&own, async { for _ in 0..100 { tokio::task::yield_now().await; } tokio::time::sleep(Duration::from_millis(5)).await; });
    assert!(began.elapsed() < Duration::from_secs(5));
    stopped.store(true, SeqCst);
    wait(&own, always).unwrap();
}

#[test]
fn a_task_that_blocks_in_place_does_not_hold_up_the_host() {
    let (_host, own, blocked) = both(1);
    let (tell, told) = std::sync::mpsc::channel();
    let waits = own.spawn(async move { tokio::task::block_in_place(|| told.recv_timeout(Duration::from_secs(20)).unwrap()) });
    // on the host's one thread, which another takes over meanwhile
    own.spawn(async move { tell.send(7).unwrap() });
    assert_eq!(wait(&own, waits).unwrap(), 7);
    assert_eq!(blocked.load(SeqCst), 1);
}

#[test]
fn it_blocks_spawns_blocking_and_nests_as_any_runtime_does() {
    let (_host, own, _) = both(2);
    assert_eq!(own.block_on(async { tokio::task::spawn_blocking(here).await.unwrap() }), "its own");
    let nested = own.spawn(async { Handle::current().block_on(async {}) });
    assert!(wait(&own, nested).unwrap_err().is_panic(), "no runtime within a runtime, there either");
    let after = own.spawn(async { 1 });
    assert_eq!(wait(&own, after).unwrap(), 1);
}
