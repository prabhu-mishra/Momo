//! Extra poses beyond the seven expressions: waving hello and bye, a wink,
//! sitting with you during focus, fanning a hot PC, holding a ringing alarm
//! clock, curled up asleep while you're away, and thinking while you type a
//! task. A pose only shows when its picture exists in assets/poses/;
//! otherwise Momo keeps her usual expression art.

use super::{Brain, Expr, T};
use crate::timer::{Mode, Phase, PomoPhase};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Pose {
    Wave,
    Wink,
    Sit,
    Fan,
    Alarm,
    DeepSleep,
    Think,
}

impl Pose {

    pub fn file(self) -> &'static str {
        match self {
            Pose::Wave => "wave",
            Pose::Wink => "wink",
            Pose::Sit => "sit",
            Pose::Fan => "fan",
            Pose::Alarm => "alarm",
            Pose::DeepSleep => "deep-sleep",
            Pose::Think => "think",
        }
    }
}

impl Brain {
    /// Shows a pose for a moment (a wave, a wink, fanning the PC).
    pub fn flash_pose(&mut self, pose: Pose, ms: u64) {
        if self.reduced_motion() && pose == Pose::Wink {
            return;
        }
        self.temp_pose = Some(pose);
        self.timers.start(T::Pose, ms);
    }

    pub(super) fn end_flash_pose(&mut self) {
        self.temp_pose = None;
    }

    /// The pose to draw right now, if any (walking and dragging win).
    pub fn pose(&self) -> Option<Pose> {
        if self.walk_animation_active() || self.dragging {
            return None;
        }
        if self.alarm_ringing.is_some() {
            return Some(Pose::Alarm);
        }
        if let Some(p) = self.temp_pose {
            return Some(p);
        }
        if self.panels.quick_add {
            return Some(Pose::Think);
        }
        if self.away && self.expression == Expr::Sleepy {
            return Some(Pose::DeepSleep);
        }
        let focusing = self.timer.mode == Mode::Pomodoro
            && self.timer.pomo_state == Phase::Running
            && self.timer.pomo_phase == PomoPhase::Focus;
        if focusing && matches!(self.expression, Expr::Idle | Expr::Blink) {
            return Some(Pose::Sit);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn poses_follow_state() {
        let mut b = Brain::new(Settings::parse("[Momo]\n"));
        b.set_area(1920.0, 1080.0);
        b.reconcile();
        assert_eq!(b.pose(), None);
        b.set_panel(|p| p.quick_add = true);
        assert_eq!(b.pose(), Some(Pose::Think));
        b.set_panel(|p| p.quick_add = false);
        b.flash_pose(Pose::Wave, 1000);
        assert_eq!(b.pose(), Some(Pose::Wave));
        b.end_flash_pose();
        b.alarm_ringing = Some("a".into());
        assert_eq!(b.pose(), Some(Pose::Alarm));
        b.alarm_ringing = None;
        b.dragging = true;
        b.flash_pose(Pose::Fan, 1000);
        assert_eq!(b.pose(), None, "dragging wins");
    }
}
