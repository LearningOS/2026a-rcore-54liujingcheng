//! Semaphore

use crate::sync::UPSafeCell;
use crate::task::{current_process,block_current_and_run_next, current_task, wakeup_task, TaskControlBlock};
use alloc::{collections::VecDeque, sync::Arc};

/// semaphore structure
pub struct Semaphore {
    /// semaphore inner
    pub inner: UPSafeCell<SemaphoreInner>,
}

pub struct SemaphoreInner {
    pub count: isize,
    pub wait_queue: VecDeque<Arc<TaskControlBlock>>,
}

impl Semaphore {
    /// Create a new semaphore
    pub fn new(res_count: usize) -> Self {
        trace!("kernel: Semaphore::new");
        Self {
            inner: unsafe {
                UPSafeCell::new(SemaphoreInner {
                    count: res_count as isize,
                    wait_queue: VecDeque::new(),
                })
            },
        }
    }

    /// up operation of semaphore
    pub fn up(&self, sem_id: usize) {
        trace!("kernel: Semaphore::up");
        let mut inner = self.inner.exclusive_access();
        inner.count += 1;
        if inner.count <= 0 {
            if let Some(task) = inner.wait_queue.pop_front() {
                {let process = current_process();
                let mut process_inner = process.inner_exclusive_access();
                let id = process_inner.s_a[sem_id];
                let tid = current_task().unwrap().inner_exclusive_access().res.as_ref().unwrap().tid;
                let held = &mut process_inner.allocation[tid][id as usize];
                if *held > 0 {
                    *held -= 1;
                }
                let next_tid = task.inner_exclusive_access().res.as_ref().unwrap().tid;
                process_inner.allocation[next_tid][id as usize] += 1;
                process_inner.need[next_tid][id as usize] -= 1;
                }
                wakeup_task(task);
            }
        }else{
            {let process = current_process();
            let mut process_inner = process.inner_exclusive_access();
            let id = process_inner.s_a[sem_id];
            let tid = current_task().unwrap().inner_exclusive_access().res.as_ref().unwrap().tid;
            let held = &mut process_inner.allocation[tid][id as usize];
            if *held > 0 {
                *held -= 1;
            }
            process_inner.available[id as usize] += 1;}
        }
    }

    /// down operation of semaphore
    pub fn down(&self, sem_id: usize) {
        trace!("kernel: Semaphore::down");
        let mut inner = self.inner.exclusive_access();
        inner.count -= 1;
        if inner.count < 0 {
            inner.wait_queue.push_back(current_task().unwrap());
            drop(inner);
            block_current_and_run_next();
        }else {
            {let process = current_process();
            let mut process_inner = process.inner_exclusive_access();
            let id = process_inner.s_a[sem_id];
            let tid = current_task().unwrap().inner_exclusive_access().res.as_ref().unwrap().tid;
            process_inner.allocation[tid][id as usize] += 1;
            process_inner.available[id as usize] -= 1;
            process_inner.need[tid][id as usize] -= 1;}
        }
    }
}
