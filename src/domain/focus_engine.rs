use crate::model::{FocusMode, FocusSession};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusPhase {
    #[default]
    Idle,
    FocusRunning,
    FocusPaused,
    FocusCompleted,
    BreakRunning,
    BreakPaused,
    BreakCompleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusAlertEvent {
    FocusDone {
        focus_minutes: i32,
        break_minutes: i32,
    },
    BreakDone,
}

#[derive(Debug, Clone)]
pub struct FocusTimerEngine {
    pub mode: FocusMode,
    pub phase: FocusPhase,
    pub focus_duration_minutes: i32,
    pub break_duration_minutes: i32,
    pub remaining_seconds: i32,
    pub elapsed_focus_seconds: i32,
    pub paused_seconds: i32,
    pub started_at_millis: i64,
    pub linked_task_id: Option<i64>,
    pub linked_task_title: Option<String>,
}

impl Default for FocusTimerEngine {
    fn default() -> Self {
        Self {
            mode: FocusMode::Pomodoro,
            phase: FocusPhase::Idle,
            focus_duration_minutes: 25,
            break_duration_minutes: 5,
            remaining_seconds: 25 * 60,
            elapsed_focus_seconds: 0,
            paused_seconds: 0,
            started_at_millis: 0,
            linked_task_id: None,
            linked_task_title: None,
        }
    }
}

impl FocusTimerEngine {
    pub fn is_ticking(&self) -> bool {
        matches!(
            self.phase,
            FocusPhase::FocusRunning
                | FocusPhase::BreakRunning
                | FocusPhase::FocusPaused
                | FocusPhase::BreakPaused
        )
    }

    pub fn set_mode(&mut self, mode: FocusMode) {
        if self.phase != FocusPhase::Idle {
            return;
        }
        self.mode = mode;
        self.remaining_seconds = if mode == FocusMode::Pomodoro {
            self.focus_duration_minutes * 60
        } else {
            0
        };
    }

    pub fn select_preset(&mut self, focus_minutes: i32, break_minutes: i32) {
        if self.phase != FocusPhase::Idle {
            return;
        }
        self.focus_duration_minutes = focus_minutes;
        self.break_duration_minutes = break_minutes;
        if self.mode == FocusMode::Pomodoro {
            self.remaining_seconds = focus_minutes * 60;
        }
    }

    pub fn link_task(&mut self, task_id: Option<i64>, task_title: Option<String>) {
        self.linked_task_id = task_id;
        self.linked_task_title = task_title;
    }

    pub fn start_or_resume(&mut self, now_millis: i64) {
        match self.phase {
            FocusPhase::Idle | FocusPhase::FocusCompleted | FocusPhase::BreakCompleted => {
                self.phase = FocusPhase::FocusRunning;
                self.started_at_millis = now_millis;
                self.elapsed_focus_seconds = 0;
                self.paused_seconds = 0;
                self.remaining_seconds = if self.mode == FocusMode::Pomodoro {
                    self.focus_duration_minutes * 60
                } else {
                    0
                };
            }
            FocusPhase::FocusPaused => self.phase = FocusPhase::FocusRunning,
            FocusPhase::BreakPaused => self.phase = FocusPhase::BreakRunning,
            FocusPhase::FocusRunning | FocusPhase::BreakRunning => {}
        }
    }

    pub fn pause(&mut self) {
        match self.phase {
            FocusPhase::FocusRunning => self.phase = FocusPhase::FocusPaused,
            FocusPhase::BreakRunning => self.phase = FocusPhase::BreakPaused,
            _ => {}
        }
    }

    pub fn toggle_play_pause(&mut self, now_millis: i64) {
        match self.phase {
            FocusPhase::FocusRunning | FocusPhase::BreakRunning => self.pause(),
            _ => self.start_or_resume(now_millis),
        }
    }

    pub fn tick_one_second(
        &mut self,
        now_millis: i64,
        auto_start_break: bool,
        auto_start_next_pomodoro: bool,
    ) -> (Option<FocusSession>, Option<FocusAlertEvent>) {
        match self.phase {
            FocusPhase::FocusPaused | FocusPhase::BreakPaused => {
                self.paused_seconds += 1;
                (None, None)
            }
            FocusPhase::FocusRunning => {
                self.elapsed_focus_seconds += 1;
                if self.mode == FocusMode::Pomodoro {
                    let next_remaining = (self.remaining_seconds - 1).max(0);
                    self.remaining_seconds = next_remaining;
                    if next_remaining == 0 {
                        let session = FocusSession {
                            id: 0,
                            task_id: self.linked_task_id,
                            mode: FocusMode::Pomodoro,
                            planned_seconds: self.focus_duration_minutes * 60,
                            net_focus_seconds: self.elapsed_focus_seconds,
                            paused_seconds: self.paused_seconds,
                            started_at_millis: self.started_at_millis,
                            ended_at_millis: now_millis,
                            is_completed: true,
                        };
                        if auto_start_break {
                            self.phase = FocusPhase::BreakRunning;
                            self.remaining_seconds = self.break_duration_minutes * 60;
                            self.elapsed_focus_seconds = 0;
                            self.paused_seconds = 0;
                            return (Some(session), None);
                        } else {
                            self.phase = FocusPhase::FocusCompleted;
                            return (
                                Some(session),
                                Some(FocusAlertEvent::FocusDone {
                                    focus_minutes: self.focus_duration_minutes,
                                    break_minutes: self.break_duration_minutes,
                                }),
                            );
                        }
                    }
                }
                (None, None)
            }
            FocusPhase::BreakRunning => {
                let next_remaining = (self.remaining_seconds - 1).max(0);
                self.remaining_seconds = next_remaining;
                if next_remaining == 0 {
                    if auto_start_next_pomodoro {
                        self.phase = FocusPhase::FocusRunning;
                        self.started_at_millis = now_millis;
                        self.remaining_seconds = self.focus_duration_minutes * 60;
                        self.elapsed_focus_seconds = 0;
                        self.paused_seconds = 0;
                        return (None, None);
                    } else {
                        self.phase = FocusPhase::BreakCompleted;
                        return (None, Some(FocusAlertEvent::BreakDone));
                    }
                }
                (None, None)
            }
            _ => (None, None),
        }
    }

    pub fn stop_and_save(&mut self, now_millis: i64) -> Option<FocusSession> {
        let saved = if matches!(
            self.phase,
            FocusPhase::FocusRunning | FocusPhase::FocusPaused
        ) && self.elapsed_focus_seconds >= 5
        {
            Some(FocusSession {
                id: 0,
                task_id: self.linked_task_id,
                mode: self.mode,
                planned_seconds: if self.mode == FocusMode::Pomodoro {
                    self.focus_duration_minutes * 60
                } else {
                    0
                },
                net_focus_seconds: self.elapsed_focus_seconds,
                paused_seconds: self.paused_seconds,
                started_at_millis: self.started_at_millis,
                ended_at_millis: now_millis,
                is_completed: self.mode == FocusMode::Stopwatch,
            })
        } else {
            None
        };
        self.reset_to_idle();
        saved
    }

    pub fn start_break_from_alert(&mut self) {
        self.phase = FocusPhase::BreakRunning;
        self.remaining_seconds = self.break_duration_minutes * 60;
        self.elapsed_focus_seconds = 0;
        self.paused_seconds = 0;
    }

    pub fn start_next_pomodoro_from_alert(&mut self, now_millis: i64) {
        self.phase = FocusPhase::FocusRunning;
        self.started_at_millis = now_millis;
        self.remaining_seconds = self.focus_duration_minutes * 60;
        self.elapsed_focus_seconds = 0;
        self.paused_seconds = 0;
    }

    pub fn dismiss_completion_to_idle(&mut self) {
        self.reset_to_idle();
    }

    pub fn reset_to_idle(&mut self) {
        self.phase = FocusPhase::Idle;
        self.elapsed_focus_seconds = 0;
        self.paused_seconds = 0;
        self.remaining_seconds = if self.mode == FocusMode::Pomodoro {
            self.focus_duration_minutes * 60
        } else {
            0
        };
    }

    pub fn display_seconds(&self) -> i32 {
        match self.mode {
            FocusMode::Pomodoro => self.remaining_seconds,
            FocusMode::Stopwatch => self.elapsed_focus_seconds,
        }
    }

    pub fn progress_fraction(&self) -> f32 {
        match self.phase {
            FocusPhase::Idle => 0.0,
            FocusPhase::FocusCompleted | FocusPhase::BreakCompleted => 1.0,
            FocusPhase::FocusRunning | FocusPhase::FocusPaused => {
                if self.mode == FocusMode::Pomodoro {
                    let total = (self.focus_duration_minutes * 60).max(1) as f32;
                    1.0 - (self.remaining_seconds as f32 / total)
                } else {
                    (self.elapsed_focus_seconds % 60) as f32 / 60.0
                }
            }
            FocusPhase::BreakRunning | FocusPhase::BreakPaused => {
                let total = (self.break_duration_minutes * 60).max(1) as f32;
                1.0 - (self.remaining_seconds as f32 / total)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pomodoro_completes_then_transitions_manually() {
        let mut engine = FocusTimerEngine {
            focus_duration_minutes: 1,
            break_duration_minutes: 1,
            remaining_seconds: 60,
            ..Default::default()
        };
        engine.start_or_resume(1_000);
        for s in 1..=59 {
            let (sess, alert) = engine.tick_one_second(1_000 + s * 1_000, false, false);
            assert!(sess.is_none());
            assert!(alert.is_none());
        }
        let (sess, alert) = engine.tick_one_second(61_000, false, false);
        assert!(sess.is_some());
        assert_eq!(
            alert,
            Some(FocusAlertEvent::FocusDone {
                focus_minutes: 1,
                break_minutes: 1
            })
        );
        assert_eq!(engine.phase, FocusPhase::FocusCompleted);

        engine.start_break_from_alert();
        assert_eq!(engine.phase, FocusPhase::BreakRunning);
        for s in 1..=60 {
            engine.tick_one_second(61_000 + s * 1_000, false, false);
        }
        assert_eq!(engine.phase, FocusPhase::BreakCompleted);

        engine.start_next_pomodoro_from_alert(125_000);
        assert_eq!(engine.phase, FocusPhase::FocusRunning);
    }

    #[test]
    fn pomodoro_auto_starts_break_and_next_pomodoro_when_enabled() {
        let mut engine = FocusTimerEngine {
            focus_duration_minutes: 1,
            break_duration_minutes: 1,
            remaining_seconds: 60,
            ..Default::default()
        };
        engine.start_or_resume(1_000);
        for s in 1..=60 {
            engine.tick_one_second(1_000 + s * 1_000, true, true);
        }
        assert_eq!(engine.phase, FocusPhase::BreakRunning);
        for s in 1..=60 {
            engine.tick_one_second(61_000 + s * 1_000, true, true);
        }
        assert_eq!(engine.phase, FocusPhase::FocusRunning);
    }
}
