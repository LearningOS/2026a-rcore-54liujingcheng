//! Mutex (spin-like and blocking(sleep))

use super::UPSafeCell;
use crate::task::TaskControlBlock;
use crate::task::{block_current_and_run_next, suspend_current_and_run_next};
use crate::task::{current_task, wakeup_task,current_process};
use alloc::{collections::VecDeque, sync::Arc};
/// Mutex trait
pub trait Mutex: Sync + Send {
    /// Lock the mutex
    fn lock(&self,mutex_id:usize);
    /// Unlock the mutex
    fn unlock(&self,mutex_id:usize);
}

/// Spinlock Mutex struct
pub struct MutexSpin {
    locked: UPSafeCell<bool>,
}

impl MutexSpin {
    /// Create a new spinlock mutex
    pub fn new() -> Self {
        Self {
            locked: unsafe { UPSafeCell::new(false) },
        }
    }
}

impl Mutex for MutexSpin {
    /// Lock the spinlock mutex
    fn lock(&self, mutex_id : usize) {
        trace!("kernel: MutexSpin::lock");
        loop {
            let mut locked = self.locked.exclusive_access();
            if *locked {
                drop(locked);
                suspend_current_and_run_next();
                continue;
            } else {
                *locked = true;
                {let process = current_process();
                let mut process_inner = process.inner_exclusive_access();
                let id = process_inner.m_a[mutex_id];
                let tid = current_task().unwrap().inner_exclusive_access().res.as_ref().unwrap().tid;
                process_inner.need[tid][id as usize] -= 1;
                process_inner.allocation[tid][id as usize] += 1;
                process_inner.available[id as usize] = 0}
                return;
            }
        }
    }

    fn unlock(&self,mutex_id:usize) {
        trace!("kernel: MutexSpin::unlock");
        let mut locked = self.locked.exclusive_access();
        *locked = false;
        {let process = current_process();
        let mut process_inner = process.inner_exclusive_access();
        let id = process_inner.m_a[mutex_id];
        let tid = current_task().unwrap().inner_exclusive_access().res.as_ref().unwrap().tid;
        process_inner.allocation[tid][id as usize] -= 1;
        process_inner.available[id as usize] = 1}
    }
}

/// Blocking Mutex struct
pub struct MutexBlocking {
    inner: UPSafeCell<MutexBlockingInner>,
}

pub struct MutexBlockingInner {
    locked: bool,
    wait_queue: VecDeque<Arc<TaskControlBlock>>,
}

impl MutexBlocking {
    /// Create a new blocking mutex
    pub fn new() -> Self {
        trace!("kernel: MutexBlocking::new");
        Self {
            inner: unsafe {
                UPSafeCell::new(MutexBlockingInner {
                    locked: false,
                    wait_queue: VecDeque::new(),
                })
            },
        }
    }
}

impl Mutex for MutexBlocking {
    /// lock the blocking mutex
    fn lock(&self,mutex_id:usize) {
        trace!("kernel: MutexBlocking::lock");
        let mut mutex_inner = self.inner.exclusive_access();
        if mutex_inner.locked {
            mutex_inner.wait_queue.push_back(current_task().unwrap());
            drop(mutex_inner);
            block_current_and_run_next();
        } else {
            mutex_inner.locked = true;
            {let process = current_process();
            let mut process_inner = process.inner_exclusive_access();
            let id = process_inner.m_a[mutex_id];
            let tid = current_task().unwrap().inner_exclusive_access().res.as_ref().unwrap().tid;
            process_inner.allocation[tid][id as usize] += 1;
            process_inner.available[id as usize] = 0;
            process_inner.need[tid][id as usize] -= 1;}
        }
    }

    /// unlock the blocking mutex
    fn unlock(&self,mutex_id:usize) {
        trace!("kernel: MutexBlocking::unlock");
        let mut mutex_inner = self.inner.exclusive_access();
        assert!(mutex_inner.locked);
        if let Some(waking_task) = mutex_inner.wait_queue.pop_front() {
            {let process = current_process();
            let mut process_inner = process.inner_exclusive_access();
            let id = process_inner.m_a[mutex_id];
            let tid = current_task().unwrap().inner_exclusive_access().res.as_ref().unwrap().tid;
            process_inner.allocation[tid][id as usize] -= 1;
            let next_tid = waking_task.inner_exclusive_access().res.as_ref().unwrap().tid;
            process_inner.allocation[next_tid][id as usize] += 1;
            process_inner.need[next_tid][id as usize] -= 1;
            }
            wakeup_task(waking_task);
        } else {
            mutex_inner.locked = false;
            {let process = current_process();
            let mut process_inner = process.inner_exclusive_access();
            let id = process_inner.m_a[mutex_id];
            let tid = current_task().unwrap().inner_exclusive_access().res.as_ref().unwrap().tid;
            process_inner.allocation[tid][id as usize] -= 1;
            process_inner.available[id as usize] = 1;}
        }
    }
}
