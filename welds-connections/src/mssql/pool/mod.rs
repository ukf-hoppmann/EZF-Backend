use super::{ Client, Param };
use crate::errors::Error::PoolError;
use crate::errors::Result;
use async_mutex::Mutex as AsyncMutex;
use bb8::ManageConnection;
use bb8_tiberius::ConnectionManager;
use std::ops::DerefMut;
use std::sync::Arc;
use std::sync::Mutex;
use tokio::sync::{ mpsc, Semaphore };

// ******************************************************************************
// Why in the world are we making our own connection pool?
// I know this seems crazy and unnecessary
//
// Long story short, rust doesn't have "async drop"
// we need a way to cleanup a connection before it returns to the pool for others to use
// The need here is if a user drops a connection that has an open transaction.
// This is very common if an Err() is returned from their code.
// Ideally we would like to rollback that transaction for them.
//
// This pool allows us to "cleanup" a connection before returning it back to the pool
// that is check if it has open transactions that needs a rollback.
//
// The semaphore below is deliberately separate from the slot storage. The semaphore
// provides a real async wait queue for callers, while the slots keep the existing
// connection ownership/cleanup model intact.
// ******************************************************************************

pub(crate) type TiberiusConn = tiberius::Client<tokio_util::compat::Compat<tokio::net::TcpStream>>;

mod pooledconnection;
pub(crate) use pooledconnection::PooledConnection;

type ReturnMessage = (TiberiusConn, ConnectionStatus, tokio::sync::OwnedSemaphorePermit);

pub struct Pool {
    mgr: ConnectionManager,
    slots: Vec<Mutex<Slot>>,
    round_robin_next: Mutex<usize>,
    capacity: Arc<Semaphore>,
    tx: mpsc::UnboundedSender<ReturnMessage>,
}

impl Pool {
    /// Create a new connection pool
    pub fn new(mgr: ConnectionManager, poolsize: usize) -> Arc<Self> {
        assert!(poolsize > 0, "MSSQL connection pool size must be greater than zero");

        let size = poolsize;
        let mut slots = Vec::with_capacity(size);
        for _ in 0..size {
            slots.push(Mutex::new(Slot::Empty));
        }

        let (tx, rx) = mpsc::unbounded_channel();

        let me = Arc::new(Self {
            mgr,
            slots,
            round_robin_next: Mutex::new(0),
            capacity: Arc::new(Semaphore::new(size)),
            tx,
        });
        let return_ref = me.clone();
        tokio::spawn(async move { pool_return(return_ref, rx).await });
        me
    }

    /// Returns a connection from the connection pool.
    ///
    /// Callers wait on a Tokio semaphore instead of repeatedly scanning the pool
    /// and yielding the executor. This gives bounded, event-driven waiting when
    /// the pool is saturated.
    pub async fn get(&self) -> Result<PooledConnection> {
        let permit = self.capacity
            .clone()
            .acquire_owned().await
            .map_err(|_| PoolError)?;

        // Reserve a concrete slot synchronously before awaiting any database I/O.
        // Merely reading the round-robin cursor here is not enough: several callers
        // can otherwise read the same index and race for the same slot even though
        // the semaphore has given each of them a distinct permit.
        let (slot_index, slot) = reserve_slot(&self.slots, &self.round_robin_next)?;
        // A cancelled future must not leave the selected slot permanently marked
        // as checked out. Until the PooledConnection is returned, this guard restores
        // the slot to Empty on every early return, error, or cancellation.
        let mut reservation = SlotReservation::new(slot_index, &self.slots);

        let checked_out = match slot {
            Slot::Avalable(mut conn) => {
                // Validate an existing connection. If it is stale, replace it.
                if conn.execute("SELECT 1", &[]).await.is_err() {
                    log::debug!("MSSQL POOL rebuild Connection");
                    self.mgr.connect().await?
                } else {
                    conn
                }
            }
            Slot::Empty => {
                log::debug!("MSSQL POOL adding Connection");
                self.mgr.connect().await?
            }
            Slot::Checkedout => unreachable!("reserve_slot must never return a checked-out slot"),
        };

        // The slot remains Checkedout for the lifetime of PooledConnection. It is
        // only restored by pool_return_inner after the connection is safely stored.
        reservation.disarm();

        let tiberius_conn = AsyncMutex::new(Some(checked_out));
        Ok(PooledConnection {
            status: ConnectionStatus::Clean,
            tiberius_conn,
            conn_return: self.tx.clone(),
            permit: Some(permit),
        })
    }

    /// returns a string displaying the status of each Slot in the pool
    pub async fn status(&self) -> String {
        let mut display = Vec::with_capacity(self.slots.len() + 2);
        display.push('[');
        for slot in &self.slots {
            let guard = slot.lock().unwrap();
            let slot_guard: &Slot = &guard;
            match slot_guard {
                Slot::Avalable(_) => display.push('A'),
                Slot::Empty => display.push('.'),
                Slot::Checkedout => display.push('C'),
            }
        }
        display.push(']');
        display.iter().collect()
    }
}

/// Atomically claims a non-checked-out slot and advances the round-robin cursor
/// before the caller starts any async connection work.
fn reserve_slot(slots: &[Mutex<Slot>], round_robin_next: &Mutex<usize>) -> Result<(usize, Slot)> {
    if slots.is_empty() {
        return Err(PoolError);
    }

    // Keep a single lock order (cursor -> slot). The return path releases its slot
    // lock before touching the cursor, avoiding an inverse-order deadlock.
    let mut cursor = round_robin_next.lock().map_err(|_| PoolError)?;
    let start = *cursor % slots.len();

    for offset in 0..slots.len() {
        let index = (start + offset) % slots.len();
        let mut slot_guard = slots[index].lock().map_err(|_| PoolError)?;
        if matches!(&*slot_guard, Slot::Checkedout) {
            continue;
        }

        let mut previous = Slot::Checkedout;
        std::mem::swap(&mut previous, slot_guard.deref_mut());
        *cursor = (index + 1) % slots.len();
        return Ok((index, previous));
    }

    // This should be unreachable if the semaphore permits and slot states remain
    // consistent. Return a controlled pool error rather than probing one slot only.
    Err(PoolError)
}

/// RAII rollback for a slot claimed by `Pool::get`. If connection creation/health
/// checking errors or the future is cancelled, the slot is made Empty again.
struct SlotReservation<'a> {
    index: usize,
    slots: &'a [Mutex<Slot>],
    armed: bool,
}

impl<'a> SlotReservation<'a> {
    fn new(index: usize, slots: &'a [Mutex<Slot>]) -> Self {
        Self { index, slots, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for SlotReservation<'_> {
    fn drop(&mut self) {
        if self.armed {
            restore_slot(self.index, self.slots);
        }
    }
}

fn restore_slot(index: usize, slots: &[Mutex<Slot>]) {
    let mut slot_guard = slots[index].lock().unwrap();
    *slot_guard = Slot::Empty;
}

pub(crate) enum Slot {
    Avalable(TiberiusConn),
    Checkedout,
    Empty,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum ConnectionStatus {
    Clean,
    NeedsRollback(String),
}

async fn pool_return(pool: Arc<Pool>, mut rx: mpsc::UnboundedReceiver<ReturnMessage>) {
    while let Some(message) = rx.recv().await {
        let pool_ref = pool.clone();
        tokio::spawn(async move {
            let _ = pool_return_inner(pool_ref, message).await;
        });
    }
}

async fn pool_return_inner(pool: Arc<Pool>, tuple: ReturnMessage) -> Result<()> {
    let (mut conn, status, permit) = tuple;

    // before putting the connection back in the pool, rollback the transaction if needed
    if let ConnectionStatus::NeedsRollback(_trans_name) = status {
        let sql = "WHILE @@TRANCOUNT > 0 BEGIN ROLLBACK TRANSACTION; END";
        let _ = conn.simple_query(sql).await;
    }

    // best guess where to start returning into the pool, doesn't need to be perfect
    let slot_index: usize = {
        let guard = pool.round_robin_next.lock().unwrap();
        *guard
    };
    let mut index = slot_index;

    let itor = pool.slots.iter().cycle().skip(slot_index).take(pool.slots.len());

    // find a slot to put the conn back into
    for slot in itor {
        let mut slot_lock = slot.lock().unwrap();
        let slot_guard: &mut Slot = slot_lock.deref_mut();

        let mut is_checkout = false;
        if let Slot::Checkedout = slot_guard {
            is_checkout = true;
        }

        if is_checkout {
            // return the connection to the pool
            let mut returning = Slot::Avalable(conn);
            std::mem::swap(&mut returning, slot_guard);
            // Release the slot mutex before acquiring the round-robin mutex. The
            // reservation path locks them in the opposite nesting order.
            drop(slot_lock);
            {
                // update the next slot to use to point to this slot.
                let mut guard = pool.round_robin_next.lock().unwrap();
                *guard = (index + 1) % pool.slots.len();
            }
            // Keep the permit alive until the slot is safely marked available.
            // Dropping it now wakes the next waiter without any polling loop.
            drop(permit);
            return Ok(());
        }
        index += 1;
        index %= pool.slots.len();
    }

    // The semaphore/slot invariant guarantees this cannot happen: the permit held
    // by this return message represents exactly one checked-out slot.
    panic!("unable to return a connection to the connection pool, pool is full");
}

#[cfg(test)]
mod reservation_tests {
    use super::{reserve_slot, Slot, SlotReservation};
    use std::collections::HashSet;
    use std::sync::{Arc, Barrier, Mutex};
    use std::thread;

    #[test]
    fn concurrent_reservations_claim_distinct_slots() {
        const SIZE: usize = 12;
        let slots = Arc::new(
            (0..SIZE).map(|_| Mutex::new(Slot::Empty)).collect::<Vec<_>>()
        );
        let cursor = Arc::new(Mutex::new(0usize));
        let barrier = Arc::new(Barrier::new(SIZE));

        let workers = (0..SIZE)
            .map(|_| {
                let slots = Arc::clone(&slots);
                let cursor = Arc::clone(&cursor);
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    barrier.wait();
                    let (index, previous) = match reserve_slot(&slots, &cursor) {
                        Ok(reservation) => reservation,
                        Err(_) => panic!("a free slot should have been reservable"),
                    };
                    assert!(matches!(previous, Slot::Empty));
                    index
                })
            })
            .collect::<Vec<_>>();

        let indices = workers
            .into_iter()
            .map(|worker| worker.join().expect("reservation worker panicked"))
            .collect::<Vec<_>>();
        let unique = indices.iter().copied().collect::<HashSet<_>>();

        assert_eq!(indices.len(), SIZE);
        assert_eq!(unique.len(), SIZE, "two callers reserved the same slot");
        for slot in slots.iter() {
            assert!(matches!(&*slot.lock().expect("slot mutex poisoned"), Slot::Checkedout));
        }
    }

    #[test]
    fn dropping_an_incomplete_reservation_restores_the_slot() {
        let slots = vec![Mutex::new(Slot::Empty)];
        let cursor = Mutex::new(0usize);
        let (index, previous) = match reserve_slot(&slots, &cursor) {
            Ok(reservation) => reservation,
            Err(_) => panic!("the initial slot should be reservable"),
        };
        assert!(matches!(previous, Slot::Empty));
        drop(previous);

        drop(SlotReservation::new(index, &slots));

        assert!(matches!(&*slots[0].lock().expect("slot mutex poisoned"), Slot::Empty));
    }

    #[test]
    fn reservation_fails_cleanly_when_all_slots_are_checked_out() {
        let slots = vec![Mutex::new(Slot::Checkedout), Mutex::new(Slot::Checkedout)];
        let cursor = Mutex::new(0usize);

        assert!(reserve_slot(&slots, &cursor).is_err());
    }
}
