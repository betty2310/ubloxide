//! A dialogue with the receiver that takes more than one message, such as
//! "poll MON-VER and wait for the answer" or "read the output configuration,
//! save it, and set all messages on".
//!
//! A task runs on the receiver thread. It sees every frame and can send
//! bytes, so it needs no thread and no lock of its own. Each task has its
//! own file in `tasks/`. The UI starts one with
//! [`Command::Run`](crate::Command::Run) and reads its result from
//! [`LinkStatus::task`](crate::LinkStatus::task).

use std::collections::VecDeque;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::time::{Duration, Instant};

use gnss_core::state::FrameCx;

/// Lets a task send bytes to the receiver.
pub trait LinkIo {
    fn send(&mut self, bytes: &[u8]) -> io::Result<()>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskState {
    Running,
    Done,
    Failed(String),
}

pub trait LinkTask: Send {
    /// A short name for the UI, such as "Identify receiver".
    fn name(&self) -> &'static str;

    /// Sends the first request.
    fn start(&mut self, io: &mut dyn LinkIo) -> TaskState;

    /// Called for each frame from the receiver while the task runs.
    fn on_frame(&mut self, _cx: &FrameCx, _io: &mut dyn LinkIo) -> TaskState {
        TaskState::Running
    }

    /// Called about every 20 ms with the time since `start`, so that a task
    /// can stop when the receiver does not answer.
    fn on_tick(&mut self, _since_start: Duration, _io: &mut dyn LinkIo) -> TaskState {
        TaskState::Running
    }
}

/// The report of one task: its name and how far it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskReport {
    pub name: &'static str,
    pub state: TaskState,
    /// Counts the tasks that started on this receiver, from 1. A second run
    /// of a task can end as the first one did, and the UI tells the two
    /// results apart by this number.
    pub run: u64,
}

/// Calls the code of a task. A panic there fails that task and nothing
/// else: the thread that runs the tasks also writes the recording.
fn guarded(call: impl FnOnce() -> TaskState) -> TaskState {
    panic::catch_unwind(AssertUnwindSafe(call))
        .unwrap_or_else(|_| TaskState::Failed("The task stopped on an internal error.".to_owned()))
}

/// Runs the tasks of one receiver, one after the other.
#[derive(Default)]
pub(crate) struct TaskRunner {
    waiting: VecDeque<Box<dyn LinkTask>>,
    /// The task that runs, when it started, and its run number.
    active: Option<(Box<dyn LinkTask>, Instant, u64)>,
    /// The tasks that started so far.
    started: u64,
    /// The newest report of each task, oldest first. The next queued task
    /// does not hide how the task before it ended.
    pub reports: Vec<TaskReport>,
}

impl TaskRunner {
    pub fn push(&mut self, task: Box<dyn LinkTask>, io: &mut dyn LinkIo) {
        self.waiting.push_back(task);
        self.start_next(io);
    }

    pub fn on_frame(&mut self, cx: &FrameCx, io: &mut dyn LinkIo) {
        if let Some((task, _, _)) = &mut self.active {
            let state = guarded(|| task.on_frame(cx, io));
            self.advance(state, io);
        }
    }

    /// Returns true when the report changed.
    pub fn on_tick(&mut self, io: &mut dyn LinkIo) -> bool {
        let Some((task, started, _)) = &mut self.active else {
            return false;
        };
        let state = guarded(|| task.on_tick(started.elapsed(), io));
        let changed = state != TaskState::Running;
        self.advance(state, io);
        changed
    }

    fn advance(&mut self, state: TaskState, io: &mut dyn LinkIo) {
        if state == TaskState::Running {
            return;
        }
        if let Some((task, _, run)) = self.active.take() {
            self.set_report(task.name(), state, run);
        }
        self.start_next(io);
    }

    fn set_report(&mut self, name: &'static str, state: TaskState, run: u64) {
        self.reports.retain(|report| report.name != name);
        self.reports.push(TaskReport { name, state, run });
    }

    fn start_next(&mut self, io: &mut dyn LinkIo) {
        while self.active.is_none() {
            let Some(mut task) = self.waiting.pop_front() else {
                return;
            };
            self.started += 1;
            let run = self.started;
            let state = guarded(|| task.start(io));
            self.set_report(task.name(), state.clone(), run);
            if state == TaskState::Running {
                self.active = Some((task, Instant::now(), run));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoIo;

    impl LinkIo for NoIo {
        fn send(&mut self, _: &[u8]) -> io::Result<()> {
            Ok(())
        }
    }

    /// Runs until the first tick, then ends with `end`.
    struct EndsAtTick(&'static str, TaskState);

    impl LinkTask for EndsAtTick {
        fn name(&self) -> &'static str {
            self.0
        }

        fn start(&mut self, _: &mut dyn LinkIo) -> TaskState {
            TaskState::Running
        }

        fn on_tick(&mut self, _: Duration, _: &mut dyn LinkIo) -> TaskState {
            self.1.clone()
        }
    }

    #[test]
    fn the_next_task_keeps_the_report_of_the_task_before() {
        let mut runner = TaskRunner::default();
        let failed = TaskState::Failed("no answer".to_owned());
        runner.push(Box::new(EndsAtTick("first", failed.clone())), &mut NoIo);
        runner.push(Box::new(EndsAtTick("second", TaskState::Done)), &mut NoIo);
        assert!(runner.on_tick(&mut NoIo));

        let reports = |runner: &TaskRunner| {
            runner
                .reports
                .iter()
                .map(|report| (report.name, report.state.clone(), report.run))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            reports(&runner),
            [("first", failed, 1), ("second", TaskState::Running, 2)]
        );

        // A new run of a task replaces its old report, becomes the newest,
        // and gets the next run number.
        runner.push(Box::new(EndsAtTick("first", TaskState::Done)), &mut NoIo);
        assert!(runner.on_tick(&mut NoIo));
        assert_eq!(
            reports(&runner),
            [
                ("second", TaskState::Done, 2),
                ("first", TaskState::Running, 3)
            ]
        );
    }
}
