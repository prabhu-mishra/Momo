//! Momo's behaviour: expressions, affinity, dialogue arbitration, roaming,
//! greetings, nudges and the speech bubble. This is a direct port of the
//! QML controllers into one deterministic state machine.
//!
//! Every timer is a deadline in [`Timers`]; the UI arms a single GLib
//! timeout for the earliest one, so an idle Momo wakes the CPU only when
//! something is actually due.

use crate::clock::{self, now_ms};
use crate::dialogue::{Category, Dialogue};
use crate::memories::Memories;
use crate::settings::{parse_count, Settings};
use crate::sound::Sound;
use crate::tasks::{Tasks, View};
use crate::stats::Stats;
use crate::timer::{Mode, Phase, Timer, TimerEvent};
use std::time::{Duration, Instant};

pub mod alarm;
mod calendar_sync;
mod care;
pub mod link;
pub mod pose;
pub mod system;

pub const BASE_W: f64 = 300.0;
pub const BASE_H: f64 = 340.0;
const MILESTONES: [u32; 4] = [10, 25, 50, 100];

// Personality timing (personalityTestMode = false in the original).
const REACTION_COOLDOWN_MS: i64 = 4 * 60 * 1000;
const DIALOGUE_COOLDOWN_MS: i64 = 45 * 1000;
const HEADPAT_INFLUENCE_MS: i64 = 4 * 60 * 1000;
const SLEEPY_INFLUENCE_MS: i64 = 10 * 60 * 1000;
const QUIET_PERIOD_MS: u64 = 45_000;
const REACTION_DURATION_MS: u64 = 1800;
const AFFINITY_COOLDOWN_MS: i64 = 30 * 1000;
const SLEEPY_AFTER_MS: u64 = 15 * 60 * 1000;
const MEMORY_CALLBACK_COOLDOWN_MS: i64 = 45 * 60 * 1000;
const ROAM_SESSION_MS: u64 = 5 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expr {
    Idle,
    Blink,
    Happy,
    Pout,
    Sleepy,
    Curious,
    Headpat,
}

impl Expr {
    pub fn key(self) -> &'static str {
        match self {
            Expr::Idle => "idle",
            Expr::Blink => "blink",
            Expr::Happy => "happy",
            Expr::Pout => "pout",
            Expr::Sleepy => "sleepy",
            Expr::Curious => "curious",
            Expr::Headpat => "headpat",
        }
    }
    pub fn from_key(key: &str) -> Option<Expr> {
        Some(match key {
            "idle" => Expr::Idle,
            "blink" => Expr::Blink,
            "happy" => Expr::Happy,
            "pout" => Expr::Pout,
            "sleepy" => Expr::Sleepy,
            "curious" => Expr::Curious,
            "headpat" => Expr::Headpat,
            _ => return None,
        })
    }
    pub fn persistent(self) -> bool {
        matches!(self, Expr::Idle | Expr::Happy | Expr::Pout | Expr::Sleepy | Expr::Curious)
    }
    pub fn joyful(self) -> bool {
        matches!(self, Expr::Happy | Expr::Headpat)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Behavior {
    Chill,
    Sleepy,
    Curious,
    Playful,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReactionKind {
    Curious,
    Playful,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum T {
    Headpat,
    WelcomeBack,
    WelcomeBubble,
    Inactivity,
    AutoBlink,
    BlinkReset,
    Milestone,
    IdlePersonality,
    PersonalityReaction,
    InteractionCooldown,
    InteractionBubble,
    GoodbyeFade,
    Goodbye,
    FocusNudge,
    MusicBubble,
    Checkpoint,
    Ambient,
    MemoryCallback,
    RoamSession,
    RoamCooldown,
    RoamPause,
    Save,
    TaskClock,
    TimerExpiry,
    DeferredMilestones,
    DeferredPraise,
    TaskReminder,
    Water,
    Stretch,
    Eyes,
    Bedtime,
    CalendarSync,
    Alarm,
    AlarmRing,
    Pose,
}
const TIMER_COUNT: usize = T::Pose as usize + 1;
const ALL_TIMERS: [T; TIMER_COUNT] = [
    T::Headpat,
    T::WelcomeBack,
    T::WelcomeBubble,
    T::Inactivity,
    T::AutoBlink,
    T::BlinkReset,
    T::Milestone,
    T::IdlePersonality,
    T::PersonalityReaction,
    T::InteractionCooldown,
    T::InteractionBubble,
    T::GoodbyeFade,
    T::Goodbye,
    T::FocusNudge,
    T::MusicBubble,
    T::Checkpoint,
    T::Ambient,
    T::MemoryCallback,
    T::RoamSession,
    T::RoamCooldown,
    T::RoamPause,
    T::Save,
    T::TaskClock,
    T::TimerExpiry,
    T::DeferredMilestones,
    T::DeferredPraise,
    T::TaskReminder,
    T::Water,
    T::Stretch,
    T::Eyes,
    T::Bedtime,
    T::CalendarSync,
    T::Alarm,
    T::AlarmRing,
    T::Pose,
];

#[derive(Debug)]
pub struct Timers {
    due: [Option<Instant>; TIMER_COUNT],
}

impl Default for Timers {
    fn default() -> Self {
        Timers { due: [None; TIMER_COUNT] }
    }
}

impl Timers {
    pub fn start(&mut self, t: T, ms: u64) {
        self.due[t as usize] = Some(Instant::now() + Duration::from_millis(ms));
    }
    pub fn stop(&mut self, t: T) {
        self.due[t as usize] = None;
    }
    pub fn running(&self, t: T) -> bool {
        self.due[t as usize].is_some()
    }
    pub fn next_deadline(&self) -> Option<Instant> {
        self.due.iter().flatten().min().copied()
    }
    fn take_expired(&mut self, now: Instant) -> Option<T> {
        let mut best: Option<(T, Instant)> = None;
        for t in ALL_TIMERS {
            if let Some(d) = self.due[t as usize] {
                if d <= now && best.is_none_or(|(_, b)| d < b) {
                    best = Some((t, d));
                }
            }
        }
        let (t, _) = best?;
        self.due[t as usize] = None;
        Some(t)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BubbleContent {
    pub title: String,
    pub subtitle: String,
    pub dialogue_mode: bool,
    pub now_playing: bool,
    pub dismissible: bool,
}

#[derive(Debug, Clone)]
pub struct Travel {
    from: (f64, f64),
    pub to: (f64, f64),
    start: Instant,
    duration_ms: f64,
    correction: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Reactive {
    can_sleep: bool,
    blink: bool,
    idle_personality: bool,
    ambient: bool,
    focus_nudge: bool,
    music_allowed: bool,
    roam_blocked: bool,
    roam_eligible: bool,
    memory_callbacks: bool,
}

/// Which open panel the menu or windows refer to.
#[derive(Debug, Default, Clone, Copy)]
pub struct Panels {
    pub menu: bool,
    pub settings: bool,
    pub personality_page: bool,
    pub tasks: bool,
    pub memories: bool,
    pub timer: bool,
    pub fullscreen: bool,
    pub quick_add: bool,
    /// The PC health card.
    pub system: bool,
    /// The alarm list, and the card of a ringing alarm.
    pub alarms: bool,
    pub alarm_ring: bool,
    /// The box for replying to a phone notification.
    pub phone_reply: bool,
}

pub struct Brain {
    pub settings: Settings,
    pub tasks: Tasks,
    pub memories: Memories,
    pub stats: Stats,
    pub timer: Timer,
    dialogue: Dialogue,
    pub timers: Timers,

    // Output queues read by the UI after each event.
    pub sounds: Vec<Sound>,
    pub notifications: Vec<(String, String)>,
    pub quit: bool,
    pub tasks_rev: u64,
    pub memories_rev: u64,
    pub timer_rev: u64,
    pub affinity_rev: u64,
    pub settings_rev: u64,
    pub stats_rev: u64,

    // Geometry (work-area local, logical pixels).
    pub pet_x: f64,
    pub pet_y: f64,
    pub scale: f64,
    pub area_w: f64,
    pub area_h: f64,

    // Shell state.
    pub panels: Panels,
    pub shutting_down: bool,
    pub walking: bool,
    pub dragging: bool,
    pub pointer_hovered: bool,
    pub bubble: BubbleContent,
    pub interaction_visible: bool,
    interaction_priority: u8,
    interaction_category: Option<Category>,
    pub music_visible: bool,
    music_content_key: String,
    pub goodbye_visible: bool,
    welcome_back_line: String,
    pending_task_praise: bool,
    pub music_title: String,
    pub music_artist: String,
    pub music_playing: bool,

    // Expression controller.
    pub expression: Expr,
    pub selected: Expr,
    return_expr: Expr,
    pub reaction_id: u64,
    automatic_sleepy: bool,
    welcome_back_active: bool,
    welcome_back_checked: bool,
    welcome_back_expr: Option<Expr>,
    welcome_back_return: Expr,
    welcome_bubble_active: bool,
    interaction_cooldown_active: bool,
    personality_active: bool,
    behavior: Behavior,
    reaction_kind: Option<ReactionKind>,
    reaction_expr: Option<Expr>,
    reaction_from_pointer: bool,
    next_personality_delay: u64,
    next_blink_delay: u64,
    last_curious_ms: i64,
    last_playful_ms: i64,
    last_dialogue_ms: i64,
    last_headpat_ms: i64,
    last_auto_sleepy_ms: i64,
    pub affinity_points: u64,
    pub headpat_count: u64,
    dialogue_sequence: u64,
    pub milestones: Vec<u32>,
    last_award_ms: i64,
    pending_milestones: Vec<u32>,
    active_milestone: u32,
    active_milestone_expr: Option<Expr>,
    milestone_return: Expr,
    special_phase: u8,

    // Roaming.
    pub travel: Option<Travel>,
    pub walk_direction: i32,
    last_travel_direction: i32,
    roam_session_active: bool,
    roam_session_deadline: Option<Instant>,
    recent_regions: Vec<usize>,
    recent_destinations: Vec<(f64, f64)>,

    // Care: away detection and battery.
    pub away: bool,
    away_since_ms: i64,
    paused_for_away: bool,
    pub battery_percent: Option<f64>,
    battery_warned: u8,
    /// Calendar sources the UI should fetch next (drained by the UI).
    pub calendar_fetch: Option<Vec<String>>,
    calendar_manual: bool,
    pub calendar_rev: u64,
    /// Momo Link: (device id, JSON) waiting to be sent; drained by the UI.
    pub link_outbox: Vec<(String, String)>,
    /// Phone notifications to show or withdraw on the desktop.
    pub phone_notes: Vec<link::PhoneNote>,
    /// Text a device copied, to put on the PC clipboard.
    pub clip_out: Option<String>,
    link_last_clip: String,
    /// Phone notifications on the desktop, by notification id.
    pub(crate) phone_note_info: std::collections::HashMap<String, link::PhoneNoteInfo>,
    /// The notification the reply box answers.
    pub phone_reply_to: Option<String>,
    pub link_online: std::collections::HashSet<String>,
    /// Pairing code and when it stops working (epoch ms).
    pub link_pairing: Option<(String, i64)>,
    pub link_rev: u64,
    /// Send the full state to every device on the next sync.
    pub link_resend: bool,
    link_battery_warned: std::collections::HashMap<String, u8>,
    /// The latest look at the PC, and when each PC warning was last given.
    pub system_reading: Option<system::SysReading>,
    pub alarm_rev: u64,
    temp_pose: Option<pose::Pose>,
    pub alarm_ringing: Option<String>,
    pub alarm_ring_label: String,
    alarm_ring_started: i64,
    system_busy_since: Option<i64>,
    system_warned: std::collections::HashMap<&'static str, i64>,

    reactive: Reactive,
}

fn rand_ms(base: u64, spread: u64) -> u64 {
    base + fastrand::u64(..=spread)
}

impl Brain {
    pub fn new(settings: Settings) -> Self {
        let tasks = Tasks::load(&settings.str_or("tasksJson", "[]"));
        let memories = Memories::load(&settings.str_or("memoriesJson", r#"{"version":1,"records":[]}"#));
        let timer = Timer::restore(&settings);
        let stats = Stats::load(&settings.str_or("statsJson", "{}"));
        let pet_size = settings.str_or("petSize", "large").trim().to_lowercase();
        let size_fallback = match pet_size.as_str() {
            "small" => 0.6,
            "medium" => 0.8,
            _ => 1.0,
        };
        let scale = settings
            .get("petScale")
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite() && (0.6..=1.25).contains(v))
            .map(|v| (v * 100.0).round() / 100.0)
            .unwrap_or(size_fallback);
        let selected = Expr::from_key(settings.get("expression").unwrap_or("idle"))
            .filter(|e| e.persistent())
            .unwrap_or(Expr::Idle);
        let count = |key: &str| parse_count(settings.get(key).unwrap_or(""), 1_000_000).unwrap_or(0);
        let affinity_points = count("affinityPoints");
        let headpat_count = count("completedHeadpatCount");
        let dialogue_sequence = count("dialogueSequence");
        let now = now_ms();
        let last_award_ms = parse_count(settings.get("lastAffinityAwardTimestampMs").unwrap_or(""), u64::MAX)
            .map(|v| v as i64)
            .filter(|v| *v > 0 && *v <= now)
            .unwrap_or(0);
        let mut stored: Vec<u32> = settings
            .get("unlockedAffinityMilestones")
            .unwrap_or("")
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .filter(|m| MILESTONES.contains(m))
            .collect();
        stored.sort_unstable();
        stored.dedup();
        let stored_text = join(&stored);
        // Quietly mark already-earned thresholds; never replay celebrations.
        let mut milestones: Vec<u32> = MILESTONES
            .iter()
            .copied()
            .filter(|m| affinity_points >= *m as u64)
            .collect();
        milestones.sort_unstable();

        let pet_x = settings.int_or("petX", 32) as f64;
        let pet_y = settings.int_or("petY", 32) as f64;
        let mut brain = Brain {
            settings,
            tasks,
            memories,
            stats,
            timer,
            dialogue: Dialogue::default(),
            timers: Timers::default(),
            sounds: Vec::new(),
            notifications: Vec::new(),
            quit: false,
            tasks_rev: 1,
            memories_rev: 1,
            timer_rev: 1,
            affinity_rev: 1,
            settings_rev: 1,
            stats_rev: 1,
            pet_x,
            pet_y,
            scale,
            area_w: 0.0,
            area_h: 0.0,
            panels: Panels::default(),
            shutting_down: false,
            walking: false,
            dragging: false,
            pointer_hovered: false,
            bubble: BubbleContent::default(),
            interaction_visible: false,
            interaction_priority: 99,
            interaction_category: None,
            music_visible: false,
            music_content_key: String::new(),
            goodbye_visible: false,
            welcome_back_line: String::new(),
            pending_task_praise: false,
            music_title: String::new(),
            music_artist: String::new(),
            music_playing: false,
            expression: selected,
            selected,
            return_expr: selected,
            reaction_id: 0,
            automatic_sleepy: false,
            welcome_back_active: false,
            welcome_back_checked: false,
            welcome_back_expr: None,
            welcome_back_return: Expr::Idle,
            welcome_bubble_active: false,
            interaction_cooldown_active: false,
            personality_active: false,
            behavior: if selected == Expr::Sleepy { Behavior::Sleepy } else { Behavior::Chill },
            reaction_kind: None,
            reaction_expr: None,
            reaction_from_pointer: false,
            next_personality_delay: rand_ms(90_000, 90_000),
            next_blink_delay: rand_ms(3000, 3000),
            last_curious_ms: 0,
            last_playful_ms: 0,
            last_dialogue_ms: 0,
            last_headpat_ms: 0,
            last_auto_sleepy_ms: 0,
            affinity_points,
            headpat_count,
            dialogue_sequence,
            milestones,
            last_award_ms,
            pending_milestones: Vec::new(),
            active_milestone: 0,
            active_milestone_expr: None,
            milestone_return: Expr::Idle,
            special_phase: 0,
            travel: None,
            walk_direction: 1,
            last_travel_direction: 0,
            roam_session_active: false,
            roam_session_deadline: None,
            recent_regions: Vec::new(),
            recent_destinations: Vec::new(),
            away: false,
            away_since_ms: 0,
            paused_for_away: false,
            battery_percent: None,
            battery_warned: 0,
            calendar_fetch: None,
            calendar_manual: false,
            calendar_rev: 0,
            link_outbox: Vec::new(),
            phone_notes: Vec::new(),
            clip_out: None,
            link_last_clip: String::new(),
            phone_note_info: Default::default(),
            phone_reply_to: None,
            link_online: Default::default(),
            link_pairing: None,
            link_rev: 0,
            link_resend: false,
            link_battery_warned: Default::default(),
            system_reading: None,
            alarm_rev: 0,
            temp_pose: None,
            alarm_ringing: None,
            alarm_ring_label: String::new(),
            alarm_ring_started: 0,
            system_busy_since: None,
            system_warned: Default::default(),
            reactive: Reactive::default(),
        };
        if join(&brain.milestones) != stored_text {
            brain.save_affinity();
        }
        brain.settings.set("petScale", format!("{}", brain.scale));
        brain.settings.set("walkingSpeed", brain.walking_speed().to_string());
        if !brain.timer.anything_running() {
            brain.timer.persist(&mut brain.settings);
        }
        brain.timers.start(T::Checkpoint, 5 * 60 * 1000);
        brain.timers.start(T::TaskClock, 60_000);
        brain
    }

    // ---- settings accessors ---------------------------------------------------

    pub fn flag(&self, key: &str, fallback: bool) -> bool {
        self.settings.bool_or(key, fallback)
    }
    pub fn reduced_motion(&self) -> bool {
        self.flag("reducedMotion", false)
    }
    pub fn roaming_enabled(&self) -> bool {
        self.flag("roamingEnabled", false)
    }
    pub fn walking_speed(&self) -> f64 {
        let v = self.settings.float_or("walkingSpeed", 80.0);
        if (30.0..=140.0).contains(&v) { v.round() } else { 80.0 }
    }
    pub fn sound_enabled(&self) -> bool {
        self.flag("soundEffectsEnabled", true)
    }
    pub fn sound_volume(&self) -> f64 {
        let v = self.settings.float_or("soundEffectsVolume", 0.45);
        if (0.0..=1.0).contains(&v) { (v * 100.0).round() / 100.0 } else { 0.45 }
    }
    pub fn break_text(&self) -> String {
        self.settings.str_or("breakText", "Take a Brake!")
    }
    fn living_personality(&self) -> bool {
        self.flag("livingPersonalityEnabled", true)
    }
    fn pointer_awareness(&self) -> bool {
        self.flag("pointerAwarenessEnabled", true)
    }
    fn welcome_greetings(&self) -> bool {
        self.flag("welcomeBackGreetingsEnabled", true)
    }
    fn personality_dialogue(&self) -> bool {
        self.flag("personalityDialogueEnabled", true)
    }
    pub fn music_awareness(&self) -> bool {
        self.flag("musicAwarenessEnabled", true)
    }
    pub fn daily_summary_enabled(&self) -> bool {
        self.flag("dailySummaryEnabled", false)
    }

    pub fn pet_w(&self) -> f64 {
        BASE_W * self.scale
    }
    pub fn pet_h(&self) -> f64 {
        BASE_H * self.scale
    }

    fn play(&mut self, sound: Sound) {
        if self.sound_enabled() {
            self.sounds.push(sound);
        }
    }

    // ---- derived conditions -------------------------------------------------

    fn blinking_allowed(&self) -> bool {
        !self.reduced_motion() && !self.walking && !self.dragging
    }

    fn can_become_sleepy(&self) -> bool {
        self.selected == Expr::Idle
            && self.expression == Expr::Idle
            && !self.walking
            && !self.dragging
            && !self.automatic_sleepy
            && !self.welcome_back_active
    }

    fn personality_reaction_eligible(&self) -> bool {
        self.behavior == Behavior::Chill
            && self.selected == Expr::Idle
            && self.expression == Expr::Idle
            && !self.walking
            && !self.dragging
            && !self.automatic_sleepy
            && !self.welcome_back_active
            && !self.welcome_bubble_active
            && !self.interaction_visible
            && !self.shutting_down
            && !self.interaction_cooldown_active
            && !self.personality_active
            && self.active_milestone == 0
            && self.pending_milestones.is_empty()
            && !self.timers.running(T::Headpat)
    }

    fn idle_personality_eligible(&self) -> bool {
        self.living_personality() && self.personality_reaction_eligible()
    }

    pub fn roaming_moving(&self) -> bool {
        self.travel.is_some()
    }

    pub fn walk_animation_active(&self) -> bool {
        self.walking || self.roaming_moving()
    }

    fn roaming_interaction_blocked(&self) -> bool {
        let p = self.panels;
        self.shutting_down
            || self.away
            || self.walking
            || self.dragging
            || self.pointer_hovered
            || p.menu
            || p.personality_page
            || p.tasks
            || p.memories
            || p.timer
            || p.fullscreen
            || self.welcome_bubble_active
            || self.interaction_visible
            || self.music_visible
            || self.goodbye_visible
            || self.automatic_sleepy
            || self.selected == Expr::Sleepy
            || (self.expression != self.selected && self.expression != Expr::Blink)
            || self.welcome_back_active
            || self.active_milestone != 0
            || !self.pending_milestones.is_empty()
            || self.personality_active
    }

    pub fn ambient_eligible(&self) -> bool {
        let p = self.panels;
        !self.shutting_down
            && !self.away
            && !self.dragging
            && !self.walk_animation_active()
            && !self.pointer_hovered
            && !p.menu
            && !p.personality_page
            && !p.tasks
            && !p.memories
            && !p.timer
            && !p.fullscreen
            && !self.welcome_bubble_active
            && !self.interaction_visible
            && !self.music_visible
            && !self.goodbye_visible
            && !self.automatic_sleepy
            && self.selected == Expr::Idle
            && matches!(self.expression, Expr::Idle | Expr::Blink)
            && !self.welcome_back_active
            && !self.personality_active
            && self.active_milestone == 0
            && self.pending_milestones.is_empty()
    }

    fn focus_nudge_eligible(&self) -> bool {
        let now = now_ms();
        self.flag("focusNudgesEnabled", false)
            && (self.tasks.for_view(View::Today, now).len() + self.tasks.for_view(View::Upcoming, now).len()) > 0
            && self.settings.get("lastFocusNudgeDate").unwrap_or("") != clock::today_key()
            && self.ambient_eligible()
    }

    pub fn music_presentation_allowed(&self) -> bool {
        self.music_awareness()
            && self.music_playing
            && !self.shutting_down
            && !self.walking
            && !self.dragging
            && !self.automatic_sleepy
            && self.expression != Expr::Sleepy
            && self.expression == self.selected
            && !self.welcome_back_active
            && !self.welcome_bubble_active
            && !self.interaction_visible
            && !self.goodbye_visible
            && !self.panels.menu
            && !self.panels.personality_page
            && !self.panels.tasks
            && self.active_milestone == 0
            && !self.personality_active
    }

    fn roam_bounds(&self) -> (f64, f64, f64, f64) {
        (0.0, 0.0, (self.area_w - self.pet_w()).floor(), (self.area_h - self.pet_h()).floor())
    }

    fn roam_eligible(&self) -> bool {
        let (min_x, min_y, max_x, max_y) = self.roam_bounds();
        self.roaming_enabled()
            && !self.reduced_motion()
            && !self.roaming_interaction_blocked()
            && !self.dragging
            && self.area_w > 0.0
            && self.area_h > 0.0
            && max_x >= min_x
            && max_y >= min_y
    }

    fn memory_callbacks_eligible(&self) -> bool {
        self.flag("memoryCallbacksEnabled", false)
            && self.ambient_eligible()
            && !self.memories.records.is_empty()
            && self.memories.available
    }

    pub fn bubble_active(&self) -> bool {
        self.welcome_bubble_active || self.interaction_visible || self.music_visible || self.goodbye_visible
    }

    // ---- reactive bindings --------------------------------------------------

    /// Re-evaluates QML-style bindings and reacts to edges. Call after every event.
    pub fn reconcile(&mut self) {
        for _ in 0..8 {
            let now = Reactive {
                can_sleep: self.can_become_sleepy(),
                blink: self.blinking_allowed() && self.expression == Expr::Idle,
                idle_personality: self.idle_personality_eligible(),
                ambient: self.ambient_eligible() && self.personality_dialogue(),
                focus_nudge: self.focus_nudge_eligible(),
                music_allowed: self.music_presentation_allowed(),
                roam_blocked: self.roaming_interaction_blocked(),
                roam_eligible: self.roam_eligible(),
                memory_callbacks: self.memory_callbacks_eligible(),
            };
            let before = self.reactive;
            if now == before {
                break;
            }
            self.reactive = now;
            if now.can_sleep != before.can_sleep {
                if now.can_sleep {
                    self.timers.start(T::Inactivity, SLEEPY_AFTER_MS);
                } else {
                    self.timers.stop(T::Inactivity);
                }
            }
            if now.blink != before.blink {
                if now.blink {
                    self.timers.start(T::AutoBlink, self.next_blink_delay);
                } else {
                    self.timers.stop(T::AutoBlink);
                }
            }
            if now.idle_personality != before.idle_personality {
                self.schedule_idle_personality();
            }
            if now.ambient != before.ambient {
                self.schedule_ambient();
            }
            if now.focus_nudge != before.focus_nudge || now.ambient != before.ambient {
                self.schedule_focus_nudge();
            }
            if now.memory_callbacks != before.memory_callbacks {
                self.schedule_memory_callbacks();
            }
            if now.music_allowed != before.music_allowed {
                self.on_music_allowed_changed();
            }
            if now.roam_blocked != before.roam_blocked || now.roam_eligible != before.roam_eligible {
                self.roam_update_schedule();
            }
        }
        if self.settings.is_dirty() && !self.timers.running(T::Save) {
            self.timers.start(T::Save, 400);
        }
        match self.timer.next_expiry() {
            Some(wait) => self.timers.start(T::TimerExpiry, wait.as_millis() as u64 + 1),
            None => self.timers.stop(T::TimerExpiry),
        }
    }

    // ---- timer dispatch -------------------------------------------------------

    pub fn tick(&mut self) {
        let now = Instant::now();
        while let Some(t) = self.timers.take_expired(now) {
            self.fire(t);
        }
        self.reconcile();
    }

    fn fire(&mut self, t: T) {
        match t {
            T::Headpat => self.finish_headpat(),
            T::WelcomeBack => self.finish_welcome_back(),
            T::WelcomeBubble => {
                self.welcome_bubble_active = false;
                self.process_pending_milestones();
            }
            T::Inactivity => self.enter_automatic_sleepy(),
            T::AutoBlink => {
                // Now and then a quick double blink, like a person.
                self.next_blink_delay = if fastrand::u8(0..5) == 0 { 150 } else { rand_ms(2200, 4300) };
                self.start_blink();
                if self.expression == Expr::Idle && self.blinking_allowed() {
                    self.timers.start(T::AutoBlink, self.next_blink_delay);
                }
            }
            T::BlinkReset => self.finish_blink(),
            T::Milestone => self.finish_milestone_reaction(),
            T::IdlePersonality => self.trigger_idle_personality(),
            T::PersonalityReaction => self.finish_personality_reaction(),
            T::InteractionCooldown => self.interaction_cooldown_active = false,
            T::InteractionBubble => self.hide_interaction(),
            T::GoodbyeFade => self.goodbye_visible = false,
            T::Goodbye => self.finish_goodbye(),
            T::FocusNudge => {
                if self.focus_nudge_eligible() {
                    if self.request(Category::FocusNudge) {
                        self.settings.set("lastFocusNudgeDate", clock::today_key());
                    } else {
                        self.schedule_focus_nudge();
                    }
                }
            }
            T::MusicBubble => self.music_visible = false,
            T::Checkpoint => {
                self.settings.set("lastSessionTimestampMs", now_ms().to_string());
                if !self.shutting_down {
                    self.timers.start(T::Checkpoint, 5 * 60 * 1000);
                }
            }
            T::Ambient => {
                if self.ambient_eligible() && self.personality_dialogue() {
                    self.request(Category::Ambient);
                }
                self.schedule_ambient();
            }
            T::MemoryCallback => self.offer_memory_callback(),
            T::RoamSession => {
                self.roam_session_active = false;
                self.timers.stop(T::RoamPause);
                self.travel = None;
                self.timers.start(T::RoamCooldown, rand_ms(30_000, 60_000));
            }
            T::RoamCooldown => self.roam_update_schedule(),
            T::RoamPause => self.roam_begin_movement(),
            T::Save => {
                if let Err(e) = self.settings.save() {
                    eprintln!("momo: could not save settings: {e}");
                }
            }
            T::TaskClock => {
                self.tasks_rev += 1;
                self.check_weekly_recap();
                self.timers.start(T::TaskClock, 60_000);
            }
            T::TimerExpiry => {
                let events = self.timer.refresh();
                self.after_timer_change(events);
            }
            T::DeferredMilestones => self.process_pending_milestones(),
            T::DeferredPraise => {
                self.request(Category::TaskPraise);
            }
            T::TaskReminder => self.fire_task_reminders(),
            T::Water | T::Stretch | T::Eyes => self.fire_break(t),
            T::Bedtime => self.fire_bedtime(),
            T::CalendarSync => self.request_calendar_sync(false),
            T::Alarm => self.fire_alarms(),
            T::AlarmRing => self.alarm_ring_tick(),
            T::Pose => self.end_flash_pose(),
        }
    }

    pub fn flush_settings(&mut self) {
        self.timers.stop(T::Save);
        if let Err(e) = self.settings.save() {
            eprintln!("momo: could not save settings: {e}");
        }
    }

    // ---- session ----------------------------------------------------------------

    pub fn begin_session(&mut self) {
        let now = now_ms();
        let previous = parse_count(self.settings.get("lastSessionTimestampMs").unwrap_or(""), u64::MAX)
            .map(|v| v as i64)
            .filter(|v| *v > 0 && *v <= now);
        let ten_years = (10.0 * 365.25 * 24.0 * 3600.0 * 1000.0) as i64;
        let elapsed = previous.map(|p| now - p).filter(|e| *e <= ten_years);
        self.settings.set("lastSessionTimestampMs", now.to_string());
        self.show_welcome_back(elapsed);
        self.check_weekly_recap();
        self.schedule_all_care();
        self.request_calendar_sync(false);
        self.reconcile();
    }

    // ---- expression controller -------------------------------------------------

    pub fn set_expression(&mut self, e: Expr) {
        self.note_activity();
        match e {
            Expr::Headpat => {
                self.behavior = if self.selected == Expr::Sleepy { Behavior::Sleepy } else { Behavior::Chill };
                if self.expression != Expr::Headpat {
                    self.return_expr = self.selected;
                }
                self.expression = Expr::Headpat;
                self.reaction_id += 1;
                self.timers.start(T::Headpat, 1500);
            }
            Expr::Blink => self.start_blink(),
            _ => {
                self.selected = e;
                self.return_expr = e;
                self.expression = e;
                self.behavior = if e == Expr::Sleepy { Behavior::Sleepy } else { Behavior::Chill };
                if e == Expr::Happy {
                    self.reaction_id += 1;
                    // Now and then a wink instead of the usual smile.
                    if fastrand::u8(0..3) == 0 {
                        self.flash_pose(pose::Pose::Wink, 1400);
                    }
                }
                self.settings.set("expression", e.key());
            }
        }
    }

    fn start_blink(&mut self) {
        if !self.blinking_allowed() || self.expression != Expr::Idle || self.selected != Expr::Idle {
            return;
        }
        self.expression = Expr::Blink;
        self.timers.start(T::BlinkReset, 170);
    }

    fn finish_blink(&mut self) {
        if self.expression == Expr::Blink && self.blinking_allowed() && self.selected == Expr::Idle {
            self.expression = self.selected;
        } else {
            self.cancel_blink();
        }
    }

    fn cancel_blink(&mut self) {
        self.timers.stop(T::BlinkReset);
        if self.expression == Expr::Blink {
            self.expression = self.selected;
        }
    }

    fn finish_headpat(&mut self) {
        if self.expression == Expr::Headpat {
            self.timers.stop(T::Headpat);
            self.expression = self.return_expr;
            self.record_completed_headpat();
            self.process_pending_milestones();
        }
    }

    fn schedule_idle_personality(&mut self) {
        if !self.idle_personality_eligible() {
            self.timers.stop(T::IdlePersonality);
        } else if !self.timers.running(T::IdlePersonality) {
            self.timers.start(T::IdlePersonality, self.next_personality_delay);
        }
    }

    fn trigger_idle_personality(&mut self) {
        if !self.idle_personality_eligible() {
            return;
        }
        let now = now_ms();
        if now - self.last_dialogue_ms < DIALOGUE_COOLDOWN_MS {
            self.next_personality_delay = (DIALOGUE_COOLDOWN_MS - (now - self.last_dialogue_ms)).max(10_000) as u64;
            self.schedule_idle_personality();
            return;
        }
        let mut choices = Vec::new();
        if now - self.last_curious_ms >= REACTION_COOLDOWN_MS {
            choices.push(ReactionKind::Curious);
        }
        if now - self.last_playful_ms >= REACTION_COOLDOWN_MS {
            choices.push(ReactionKind::Playful);
        }
        if choices.is_empty() {
            self.next_personality_delay = 60_000;
            self.schedule_idle_personality();
            return;
        }
        let kind = self.select_idle_kind(now, &choices);
        self.start_personality_reaction(kind, now, true, false);
    }

    fn select_idle_kind(&self, now: i64, choices: &[ReactionKind]) -> ReactionKind {
        let headpat_age = now - self.last_headpat_ms;
        let sleepy_age = now - self.last_auto_sleepy_ms;
        let recent_headpat = self.last_headpat_ms > 0 && (0..=HEADPAT_INFLUENCE_MS).contains(&headpat_age);
        let recent_sleepy = self.last_auto_sleepy_ms > 0 && (0..=SLEEPY_INFLUENCE_MS).contains(&sleepy_age);
        let has = |k| choices.contains(&k);
        if recent_headpat && has(ReactionKind::Playful) && (!recent_sleepy || headpat_age <= sleepy_age) {
            return ReactionKind::Playful;
        }
        if recent_sleepy && has(ReactionKind::Curious) {
            return ReactionKind::Curious;
        }
        if recent_headpat && has(ReactionKind::Playful) {
            return ReactionKind::Playful;
        }
        if choices.len() == 1 {
            return choices[0];
        }
        if self.last_curious_ms != self.last_playful_ms {
            return if self.last_curious_ms < self.last_playful_ms {
                ReactionKind::Curious
            } else {
                ReactionKind::Playful
            };
        }
        choices[fastrand::usize(..choices.len())]
    }

    fn start_personality_reaction(&mut self, kind: ReactionKind, now: i64, dialogue: bool, pointer: bool) {
        let eligible = if pointer { self.personality_reaction_eligible() } else { self.idle_personality_eligible() };
        if !eligible {
            return;
        }
        self.personality_active = true;
        self.reaction_from_pointer = pointer;
        self.reaction_kind = Some(kind);
        let e = if kind == ReactionKind::Curious { Expr::Curious } else { Expr::Happy };
        self.reaction_expr = Some(e);
        self.behavior = if kind == ReactionKind::Curious { Behavior::Curious } else { Behavior::Playful };
        self.expression = e;
        if e == Expr::Happy {
            self.reaction_id += 1;
        }
        if kind == ReactionKind::Curious {
            self.last_curious_ms = now;
        } else {
            self.last_playful_ms = now;
            self.play(Sound::Happy);
        }
        if dialogue && !self.interaction_visible && now - self.last_dialogue_ms >= DIALOGUE_COOLDOWN_MS {
            let style = if kind == ReactionKind::Playful { "playful" } else { "curious" };
            let line = self.select_dialogue_line(style);
            self.show_dialogue_line(line);
        }
        self.timers.start(T::PersonalityReaction, REACTION_DURATION_MS);
    }

    pub fn pointer_entered(&mut self) {
        self.pointer_hovered = true;
        if !self.pointer_awareness() || !self.welcome_back_checked || !self.personality_reaction_eligible() {
            return;
        }
        let now = now_ms();
        if now - self.last_curious_ms < REACTION_COOLDOWN_MS || fastrand::f64() >= 0.35 {
            return;
        }
        self.start_personality_reaction(ReactionKind::Curious, now, false, true);
    }

    pub fn pointer_left(&mut self) {
        self.pointer_hovered = false;
    }

    fn finish_personality_reaction(&mut self) {
        if !self.personality_active {
            return;
        }
        if Some(self.expression) == self.reaction_expr {
            self.expression = self.selected;
        }
        self.behavior = if self.selected == Expr::Sleepy { Behavior::Sleepy } else { Behavior::Chill };
        self.next_personality_delay = rand_ms(90_000, 90_000);
        self.reaction_kind = None;
        self.reaction_expr = None;
        self.reaction_from_pointer = false;
        self.personality_active = false;
        self.schedule_idle_personality();
    }

    fn cancel_personality_reaction(&mut self) {
        self.timers.stop(T::IdlePersonality);
        self.timers.stop(T::PersonalityReaction);
        if !self.personality_active {
            return;
        }
        if Some(self.expression) == self.reaction_expr {
            self.expression = self.selected;
        }
        self.behavior = if self.automatic_sleepy || self.selected == Expr::Sleepy {
            Behavior::Sleepy
        } else {
            Behavior::Chill
        };
        self.reaction_kind = None;
        self.reaction_expr = None;
        self.reaction_from_pointer = false;
        self.personality_active = false;
    }

    /// Settings toggles that cancel an in-flight reaction (QML change handlers).
    fn personality_settings_changed(&mut self) {
        if self.personality_active {
            if !self.living_personality() && !self.reaction_from_pointer {
                self.cancel_personality_reaction();
            } else if !self.pointer_awareness() && self.reaction_from_pointer {
                self.cancel_personality_reaction();
            }
        }
        self.schedule_idle_personality();
    }

    fn record_completed_headpat(&mut self) {
        if self.shutting_down {
            return;
        }
        let now = now_ms();
        self.last_headpat_ms = now;
        if self.last_award_ms > 0 && (now < self.last_award_ms || now - self.last_award_ms < AFFINITY_COOLDOWN_MS) {
            return;
        }
        let previous = self.affinity_points;
        self.affinity_points += 1;
        self.headpat_count += 1;
        self.last_award_ms = now;
        let mut reached = Vec::new();
        for m in MILESTONES {
            if previous < m as u64 && self.affinity_points >= m as u64 && !self.milestones.contains(&m) {
                self.milestones.push(m);
                reached.push(m);
            }
        }
        self.milestones.sort_unstable();
        self.save_affinity();
        if !reached.is_empty() {
            for m in reached {
                if !self.pending_milestones.contains(&m) && self.active_milestone != m {
                    self.pending_milestones.push(m);
                }
            }
            self.pending_milestones.sort_unstable();
        } else if self.pending_milestones.is_empty() && self.active_milestone == 0 && self.may_show_interaction_dialogue() {
            let line = self.select_dialogue_line("friendly");
            self.show_dialogue_line(line);
        }
        self.process_pending_milestones();
    }

    fn save_affinity(&mut self) {
        self.settings.set("affinityPoints", self.affinity_points.to_string());
        self.settings.set("completedHeadpatCount", self.headpat_count.to_string());
        self.settings.set("dialogueSequence", self.dialogue_sequence.to_string());
        self.settings.set("unlockedAffinityMilestones", join(&self.milestones));
        self.settings.set(
            "lastAffinityAwardTimestampMs",
            if self.last_award_ms > 0 { self.last_award_ms.to_string() } else { String::new() },
        );
        self.affinity_rev += 1;
    }

    fn may_show_interaction_dialogue(&self) -> bool {
        !self.shutting_down
            && !self.walking
            && !self.dragging
            && !self.welcome_back_active
            && !self.welcome_bubble_active
            && self.expression == self.selected
    }

    fn select_dialogue_line(&self, style: &str) -> (String, String) {
        const BASE: &[(&str, &str)] = &[
            ("Hehe, that was cozy~ ♡", "You found my soft spot!"),
            ("A very good headpat!", "My ears approve~"),
            ("That made me smile! ♡", "Thanks for the gentle pat~"),
        ];
        const PLAYFUL: &[(&str, &str)] = &[
            ("Bet you can't out-cuddle me~", "Just kidding, you're pretty good."),
            ("Race you to the comfiest spot!", "Winner gets the sunny cushion~"),
        ];
        const AFFECTIONATE: &[(&str, &str)] = &[
            ("I'm glad you're here, friend. ♡", "This is a lovely little routine."),
            ("You're one of my favorite pals.", "Let's enjoy a quiet moment~"),
        ];
        const SPECIAL: &[(&str, &str)] = &[
            ("Best-buddy bonus line! ♡", "Cozy days are better together."),
            ("Our friendship has a gold star!", "Thanks for being so kind~"),
        ];
        let unlocked = |m: u32| self.milestones.contains(&m);
        let playful: &[_] = if unlocked(25) { PLAYFUL } else { &[] };
        let affectionate: &[_] = if unlocked(50) { AFFECTIONATE } else { &[] };
        let special: &[_] = if unlocked(100) { SPECIAL } else { &[] };
        let preferred: &[_] = match style {
            "playful" => playful,
            "affectionate" => affectionate,
            "special" => special,
            _ => &[],
        };
        let all: Vec<(&str, &str)> = BASE.iter().chain(playful).chain(affectionate).chain(special).copied().collect();
        let lines: Vec<(&str, &str)> = if preferred.is_empty() { all } else { preferred.to_vec() };
        let (a, b) = lines[(self.dialogue_sequence as usize) % lines.len()];
        (a.to_string(), b.to_string())
    }

    fn show_dialogue_line(&mut self, line: (String, String)) {
        if !self.personality_dialogue() || self.shutting_down {
            return;
        }
        self.dialogue_sequence += 1;
        self.last_dialogue_ms = now_ms();
        self.save_affinity();
        self.dialogue_requested(&line.0, &line.1);
    }

    fn can_present_milestone(&self) -> bool {
        !self.shutting_down
            && !self.walking
            && !self.dragging
            && !self.automatic_sleepy
            && !self.welcome_back_active
            && !self.welcome_bubble_active
            && self.active_milestone == 0
            && self.expression == self.selected
    }

    fn process_pending_milestones(&mut self) {
        if self.pending_milestones.is_empty() || !self.can_present_milestone() {
            return;
        }
        let m = self.pending_milestones.remove(0);
        let (e, title, subtitle) = match m {
            10 => (Expr::Happy, "First Bond! ♡", "Our first 10 cozy moments!"),
            25 => (Expr::Pout, "Playful buddies!", "I think you can keep up~"),
            50 => (Expr::Headpat, "Close companions ♡", "I'm glad we're pals."),
            _ => (Expr::Curious, "Best Buddies!", "A special cozy surprise is unlocked ♡"),
        };
        self.active_milestone = m;
        self.milestone_return = self.selected;
        self.set_milestone_expr(e);
        self.special_phase = 0;
        self.expression = e;
        if e.joyful() {
            self.reaction_id += 1;
        }
        self.last_dialogue_ms = now_ms();
        self.dialogue_requested(title, subtitle);
        let ms = if m == 100 && !self.reduced_motion() {
            500
        } else if m == 100 {
            1800
        } else {
            1600
        };
        self.timers.start(T::Milestone, ms);
    }

    fn set_milestone_expr(&mut self, e: Expr) {
        if self.active_milestone_expr != Some(e) && self.active_milestone != 0 {
            match e {
                Expr::Happy => self.play(Sound::Happy),
                Expr::Pout => self.play(Sound::Pout),
                Expr::Headpat => self.play(Sound::Headpat),
                _ => {}
            }
        }
        self.active_milestone_expr = Some(e);
    }

    fn finish_milestone_reaction(&mut self) {
        if self.active_milestone == 100 && self.special_phase == 0 && !self.reduced_motion() {
            self.special_phase = 1;
            self.set_milestone_expr(Expr::Happy);
            self.expression = Expr::Happy;
            self.reaction_id += 1;
            self.timers.start(T::Milestone, 1400);
            return;
        }
        if Some(self.expression) == self.active_milestone_expr && !self.walking && !self.dragging {
            self.expression = self.milestone_return;
        }
        self.active_milestone = 0;
        self.active_milestone_expr = None;
        self.special_phase = 0;
        self.process_pending_milestones();
    }

    fn cancel_milestone_reaction(&mut self) {
        if self.active_milestone == 0 {
            return;
        }
        self.timers.stop(T::Milestone);
        if Some(self.expression) == self.active_milestone_expr {
            self.expression = self.selected;
        }
        self.active_milestone = 0;
        self.active_milestone_expr = None;
        self.special_phase = 0;
        self.timers.start(T::DeferredMilestones, 0);
    }

    fn cancel_temporary_reactions(&mut self) {
        self.timers.stop(T::Headpat);
        self.timers.stop(T::BlinkReset);
        self.cancel_welcome_back();
        self.cancel_milestone_reaction();
        self.cancel_personality_reaction();
        if matches!(self.expression, Expr::Headpat | Expr::Blink) {
            self.expression = self.selected;
        }
    }

    fn prepare_for_goodbye(&mut self) {
        for t in [
            T::Headpat,
            T::WelcomeBack,
            T::WelcomeBubble,
            T::Inactivity,
            T::AutoBlink,
            T::BlinkReset,
            T::Milestone,
            T::IdlePersonality,
            T::PersonalityReaction,
            T::InteractionCooldown,
            T::Ambient,
            T::FocusNudge,
            T::MemoryCallback,
        ] {
            self.timers.stop(t);
        }
        self.pending_milestones.clear();
        self.active_milestone = 0;
        self.active_milestone_expr = None;
        self.welcome_back_active = false;
        self.welcome_back_expr = None;
        self.welcome_bubble_active = false;
        self.automatic_sleepy = false;
        self.expression = Expr::Headpat;
    }

    pub fn note_activity(&mut self) {
        // activityNoted handler in the shell.
        if !matches!(
            self.interaction_category,
            Some(Category::DragHold | Category::Shake | Category::UpwardRelease)
        ) {
            self.hide_interaction();
        }
        self.timers.stop(T::FocusNudge);

        self.interaction_cooldown_active = true;
        self.timers.start(T::InteractionCooldown, QUIET_PERIOD_MS);
        self.cancel_personality_reaction();
        self.cancel_milestone_reaction();
        if self.automatic_sleepy {
            self.automatic_sleepy = false;
            if self.expression == Expr::Sleepy && self.selected == Expr::Idle {
                self.expression = Expr::Idle;
            }
        }
        self.behavior = if self.selected == Expr::Sleepy { Behavior::Sleepy } else { Behavior::Chill };
        self.cancel_temporary_reactions();
        if self.can_become_sleepy() {
            self.timers.start(T::Inactivity, SLEEPY_AFTER_MS);
        }
        self.timers.start(T::DeferredMilestones, 0);
        // Focus nudge is re-armed by reconcile() through schedule_focus_nudge.
        self.reactive.focus_nudge = !self.reactive.focus_nudge;
    }

    fn enter_automatic_sleepy(&mut self) {
        if !self.can_become_sleepy() {
            return;
        }
        self.automatic_sleepy = true;
        self.last_auto_sleepy_ms = now_ms();
        self.behavior = Behavior::Sleepy;
        self.expression = Expr::Sleepy;
    }

    fn local_time_welcome() -> (&'static str, &'static str) {
        match clock::local_hour() {
            5..=11 => ("Good morning! ♡", "Welcome back, I missed you~"),
            12..=16 => ("Hey there! ♡", "Taking a little break together?"),
            17..=21 => ("Good evening! ♡", "Let's relax a bit~"),
            _ => ("Still up? ♡", "Let's keep things cozy."),
        }
    }

    fn show_welcome_back(&mut self, elapsed: Option<i64>) -> bool {
        self.welcome_back_checked = true;
        if !self.welcome_greetings() {
            return false;
        }
        let Some(elapsed) = elapsed.filter(|e| *e >= 5 * 60 * 1000) else { return false };
        if self.shutting_down
            || self.walking
            || self.dragging
            || self.expression != self.selected
            || self.automatic_sleepy
            || self.welcome_back_active
            || self.welcome_bubble_active
            || self.interaction_visible
            || self.active_milestone != 0
            || !self.pending_milestones.is_empty()
        {
            return false;
        }
        self.cancel_temporary_reactions();
        self.welcome_back_return = self.selected;
        let e = if elapsed >= 60 * 60 * 1000 { Expr::Headpat } else { Expr::Happy };
        self.welcome_back_expr = Some(e);
        self.welcome_back_active = true;
        self.expression = e;
        self.reaction_id += 1;
        self.timers.start(T::WelcomeBack, 1500);
        self.timers.start(T::WelcomeBubble, 3600);
        let (title, subtitle) = Self::local_time_welcome();
        self.welcome_bubble_requested(title, subtitle);
        true
    }

    fn finish_welcome_back(&mut self) {
        if !self.welcome_back_active {
            return;
        }
        let completed = self.welcome_back_expr.take();
        self.welcome_back_active = false;
        if Some(self.expression) == completed && !self.walking && !self.dragging {
            self.expression = self.welcome_back_return;
        }
        self.process_pending_milestones();
    }

    fn cancel_welcome_back(&mut self) {
        self.timers.stop(T::WelcomeBack);
        self.timers.stop(T::WelcomeBubble);
        if !(self.welcome_back_active || self.welcome_bubble_active) {
            return;
        }
        let cancelled = self.welcome_back_expr.take();
        self.welcome_back_active = false;
        self.welcome_bubble_active = false;
        if Some(self.expression) == cancelled {
            self.expression = self.selected;
        }
        self.timers.start(T::DeferredMilestones, 0);
    }

    // ---- walking / dragging -------------------------------------------------------

    pub fn set_walking(&mut self, walking: bool) {
        let walking = walking && !self.reduced_motion();
        if self.walking != walking {
            self.walking = walking;
            self.note_activity();
        }
    }

    pub fn set_dragging(&mut self, dragging: bool) {
        if self.dragging != dragging {
            self.dragging = dragging;
            if dragging {
                self.travel = None;
                self.timers.stop(T::RoamPause);
            }
            self.note_activity();
        }
    }

    // ---- shell: bubble arbitration --------------------------------------------------

    /// Says something from outside (momo --say), e.g. when a build is done.
    pub fn say(&mut self, text: &str) {
        let text: String = text.trim().chars().take(200).collect();
        if !text.is_empty() {
            self.show_interaction("", &text, 3, None, (2500 + 60 * text.chars().count() as u64).min(9000), true, true);
        }
    }

    fn show_interaction(
        &mut self,
        title: &str,
        subtitle: &str,
        priority: u8,
        category: Option<Category>,
        duration: u64,
        dialogue: bool,
        dismissible: bool,
    ) -> bool {
        if self.shutting_down {
            return false;
        }
        let current = if self.interaction_visible {
            self.interaction_priority
        } else if self.welcome_bubble_active {
            5
        } else if self.music_visible {
            7
        } else {
            99
        };
        if priority >= current {
            return false;
        }
        self.bubble = BubbleContent {
            title: title.into(),
            subtitle: subtitle.into(),
            dialogue_mode: dialogue,
            now_playing: false,
            dismissible,
        };
        self.interaction_priority = priority;
        self.interaction_category = category;
        self.interaction_visible = true;
        self.timers.start(T::InteractionBubble, if duration > 0 { duration } else { 3600 });
        true
    }

    pub fn hide_interaction(&mut self) {
        self.timers.stop(T::InteractionBubble);
        self.interaction_visible = false;
        self.interaction_priority = 99;
        self.interaction_category = None;
        self.bubble.dismissible = false;
        if self.welcome_bubble_active && !self.welcome_back_line.is_empty() {
            self.bubble = BubbleContent {
                title: "Momo".into(),
                subtitle: self.welcome_back_line.clone(),
                dialogue_mode: true,
                ..Default::default()
            };
        } else if self.music_visible {
            self.bubble = BubbleContent {
                title: format!("♫ {}", self.music_title),
                subtitle: self.music_artist.clone(),
                now_playing: true,
                ..Default::default()
            };
        } else {
            self.bubble.dialogue_mode = false;
        }
    }

    fn welcome_bubble_requested(&mut self, title: &str, subtitle: &str) {
        self.play(Sound::Welcome);
        let today = clock::today_key();
        let daily = self.flag("dailyGreetingsEnabled", true)
            && self.settings.get("lastDailyGreetingDate").unwrap_or("") != today;
        let category = if daily { Category::DailyGreeting } else { Category::WelcomeBack };
        let mut line = self.dialogue.choose(category);
        if daily && !line.is_empty() {
            let remaining = self.tasks.for_view(View::Today, now_ms()).len();
            line.push('\n');
            line.push_str(&if remaining > 0 {
                format!(
                    "You have {remaining} task{} on today's list.",
                    if remaining == 1 { "" } else { "s" }
                )
            } else {
                "Your task list is clear for today.".to_string()
            });
            if let Some((title, when)) = self.next_deadline() {
                line.push_str(&format!("\n⏳ Next deadline: {title} — {when}"));
            }
            self.settings.set("lastDailyGreetingDate", today);
        }
        self.welcome_back_line = line.clone();
        if !line.is_empty() {
            if !self.interaction_visible || self.interaction_priority >= 5 {
                self.bubble = BubbleContent {
                    title: "Momo".into(),
                    subtitle: line,
                    dialogue_mode: true,
                    ..Default::default()
                };
            }
        } else {
            self.bubble = BubbleContent { title: title.into(), subtitle: subtitle.into(), ..Default::default() };
        }
        self.welcome_bubble_active = true;
        self.flash_pose(pose::Pose::Wave, 2600);
    }

    fn dialogue_requested(&mut self, title: &str, subtitle: &str) {
        if self.active_milestone > 0 {
            let source = format!("affinity-{}", self.active_milestone);
            if matches!(self.memories.add("bond", title, subtitle, &source), Ok(true)) {
                self.persist_memories();
            }
        }
        self.show_interaction(title, subtitle, 4, None, 2800, false, false);
    }

    /// DialogueController.request + the shell's lineRequested handler.
    pub fn request(&mut self, category: Category) -> bool {
        self.request_with(category, None)
    }

    fn request_with(&mut self, category: Category, detail: Option<&str>) -> bool {
        if category != Category::WelcomeBack && !category.independent() && !self.personality_dialogue() {
            return false;
        }
        if category == Category::WelcomeBack && !self.welcome_greetings() {
            return false;
        }
        if category == Category::MemoryCallback
            && (!self.flag("memoryCallbacksEnabled", false) || !self.ambient_eligible())
        {
            return false;
        }
        let Some(mut line) = self.dialogue.request(category, detail) else { return false };
        let priority = category.priority();
        if category == Category::WelcomeBack {
            self.welcome_back_line = line.clone();
            if !self.interaction_visible || self.interaction_priority >= priority {
                self.bubble = BubbleContent {
                    title: "Momo".into(),
                    subtitle: line,
                    dialogue_mode: true,
                    ..Default::default()
                };
            }
            return true;
        }
        if category == Category::DailySummary {
            line.push_str(&format!(
                "\n{} completed · {} still open\n{}",
                self.tasks.completed_today(),
                self.tasks.for_view(View::Today, now_ms()).len(),
                self.rhythm_line()
            ));
        }
        let dismissible = matches!(category, Category::FocusNudge | Category::DailySummary);
        self.show_interaction("Momo", &line, priority, Some(category), 0, true, dismissible);
        true
    }

    fn schedule_ambient(&mut self) {
        if !self.personality_dialogue() || !self.ambient_eligible() {
            self.timers.stop(T::Ambient);
        } else if !self.timers.running(T::Ambient) {
            self.timers.start(T::Ambient, rand_ms(120_000, 180_000));
        }
    }

    fn schedule_focus_nudge(&mut self) {
        if !self.focus_nudge_eligible() {
            self.timers.stop(T::FocusNudge);
        } else if !self.timers.running(T::FocusNudge) {
            self.timers.start(T::FocusNudge, 45 * 60 * 1000);
        }
    }

    // ---- memory callbacks ------------------------------------------------------------

    fn schedule_memory_callbacks(&mut self) {
        if !self.memory_callbacks_eligible() {
            self.timers.stop(T::MemoryCallback);
            return;
        }
        if self.timers.running(T::MemoryCallback) {
            return;
        }
        let last = parse_count(self.settings.get("lastMemoryCallbackAtMs").unwrap_or(""), u64::MAX)
            .map(|v| (v as i64).min(now_ms()))
            .unwrap_or(0);
        let remaining = last + MEMORY_CALLBACK_COOLDOWN_MS - now_ms();
        let wait = if remaining > 0 { remaining as u64 } else { rand_ms(20 * 60 * 1000, 15 * 60 * 1000) };
        self.timers.start(T::MemoryCallback, wait);
    }

    fn offer_memory_callback(&mut self) {
        if !self.memory_callbacks_eligible() {
            return;
        }
        let last_id = self.settings.str_or("lastMemoryCallbackId", "");
        let single = self.memories.records.len() == 1;
        let candidates: Vec<_> =
            self.memories.records.iter().filter(|m| single || m.id != last_id).cloned().collect();
        if candidates.is_empty() {
            self.timers.start(T::MemoryCallback, MEMORY_CALLBACK_COOLDOWN_MS as u64);
            return;
        }
        let memory = &candidates[fastrand::usize(..candidates.len())];
        let detail = format!("“{}”", memory.title);
        if self.request_with(Category::MemoryCallback, Some(&detail)) {
            self.settings.set("lastMemoryCallbackId", memory.id.clone());
            self.settings.set("lastMemoryCallbackAtMs", now_ms().to_string());
            self.schedule_memory_callbacks();
        } else {
            self.timers.start(T::MemoryCallback, 5 * 60 * 1000);
        }
    }

    // ---- music --------------------------------------------------------------------------

    pub fn set_music(&mut self, playing: bool, title: String, artist: String) {
        let changed = self.music_playing != playing || self.music_title != title || self.music_artist != artist;
        self.music_playing = playing;
        self.music_title = title;
        self.music_artist = artist;
        if changed {
            self.reconcile();
            self.sync_music_bubble();
        }
    }

    fn sync_music_bubble(&mut self) {
        let title = self.music_title.trim().to_string();
        if !self.music_awareness() || title.is_empty() {
            self.timers.stop(T::MusicBubble);
            self.music_visible = false;
            self.music_content_key.clear();
            return;
        }
        if !self.music_presentation_allowed() {
            self.timers.stop(T::MusicBubble);
            self.music_visible = false;
            return;
        }
        let artist = self.music_artist.trim().to_string();
        let display = format!("♫ {title}");
        let key = format!("{display}\u{1f}{artist}");
        if key == self.music_content_key {
            return;
        }
        self.bubble = BubbleContent { title: display, subtitle: artist, now_playing: true, ..Default::default() };
        self.music_content_key = key;
        self.music_visible = true;
        self.timers.start(T::MusicBubble, 6000);
    }

    fn on_music_allowed_changed(&mut self) {
        if !self.music_presentation_allowed() {
            self.timers.stop(T::MusicBubble);
            self.music_visible = false;
            if !self.music_awareness() || self.music_title.trim().is_empty() {
                self.music_content_key.clear();
            }
            return;
        }
        self.sync_music_bubble();
    }

    // ---- goodbye ------------------------------------------------------------------------

    pub fn begin_goodbye(&mut self) {
        if self.shutting_down {
            return;
        }
        self.play(Sound::Goodbye);
        self.flash_pose(pose::Pose::Wave, 5000);
        self.shutting_down = true;
        self.schedule_all_care();
        self.hide_interaction();
        self.panels.menu = false;
        self.panels.settings = false;
        self.panels.personality_page = false;
        self.panels.memories = false;
        self.panels.tasks = false;
        self.pending_task_praise = false;
        self.timers.stop(T::MusicBubble);
        self.music_visible = false;
        self.walking = false;
        self.travel = None;
        self.prepare_for_goodbye();
        self.bubble = BubbleContent {
            title: "Bye-bye! ♡".into(),
            subtitle: "See you soon, okay?".into(),
            ..Default::default()
        };
        self.goodbye_visible = true;
        self.timers.start(T::GoodbyeFade, 1650);
        self.timers.start(T::Goodbye, 1800);
    }

    fn finish_goodbye(&mut self) {
        if !self.shutting_down {
            return;
        }
        self.save_position();
        self.settings.set("lastSessionTimestampMs", now_ms().to_string());
        self.flush_settings();
        self.quit = true;
    }

    // ---- interactions from the UI -------------------------------------------------------

    pub fn clicked(&mut self) {
        self.set_walking(false);
        self.play(Sound::Headpat);
        self.set_expression(Expr::Headpat);
    }

    pub fn context_requested(&mut self) {
        self.set_walking(false);
        self.play(Sound::Pop);
        self.hide_interaction();
        self.note_activity();
        self.panels.menu = true;
    }

    pub fn menu_expression(&mut self, e: Expr) {
        self.set_walking(false);
        self.play(match e {
            Expr::Headpat => Sound::Headpat,
            Expr::Happy => Sound::Happy,
            Expr::Pout => Sound::Pout,
            _ => Sound::Pop,
        });
        self.set_expression(e);
    }

    pub fn drag_started(&mut self) {
        self.set_walking(false);
        self.set_dragging(true);
        self.request(Category::DragHold);
    }

    pub fn drag_to(&mut self, x: f64, y: f64) {
        let max_x = if self.area_w > 0.0 { (self.area_w - self.pet_w()).max(0.0) } else { 100_000.0 };
        let max_y = if self.area_h > 0.0 { (self.area_h - self.pet_h()).max(0.0) } else { 100_000.0 };
        self.pet_x = x.round().clamp(0.0, max_x);
        self.pet_y = y.round().clamp(0.0, max_y);
    }

    pub fn shake_detected(&mut self) {
        self.request(Category::Shake);
    }

    pub fn drag_finished(&mut self, upward_release: bool) {
        self.set_dragging(false);
        if upward_release {
            self.request(Category::UpwardRelease);
        }
        self.save_position();
    }

    pub fn save_position(&mut self) {
        self.settings.set("petX", (self.pet_x.round() as i64).to_string());
        self.settings.set("petY", (self.pet_y.round() as i64).to_string());
    }

    pub fn clamp_position(&mut self) {
        if self.area_w <= 0.0 || self.area_h <= 0.0 {
            return;
        }
        self.pet_x = self.pet_x.clamp(0.0, (self.area_w - self.pet_w()).max(0.0));
        self.pet_y = self.pet_y.clamp(0.0, (self.area_h - self.pet_h()).max(0.0));
    }

    pub fn set_area(&mut self, w: f64, h: f64) {
        if (w - self.area_w).abs() < 0.5 && (h - self.area_h).abs() < 0.5 {
            return;
        }
        self.area_w = w;
        self.area_h = h;
        self.clamp_position();
        // Geometry changed: restart the roaming route from scratch.
        self.timers.stop(T::RoamPause);
        self.travel = None;
        self.recent_regions.clear();
        self.recent_destinations.clear();
        self.last_travel_direction = 0;
        self.roam_update_schedule();
    }

    pub fn toggle_walk_preview(&mut self) {
        let next = !self.walking;
        self.set_walking(next);
    }

    pub fn toggle_reduced_motion(&mut self) {
        self.note_activity();
        let next = !self.reduced_motion();
        self.settings.set_bool("reducedMotion", next);
        if next {
            self.cancel_blink();
            self.set_walking(false);
            self.travel = None;
        }
        self.settings_rev += 1;
    }

    pub fn set_roaming(&mut self, enabled: bool) {
        self.settings.set_bool("roamingEnabled", enabled);
        if !enabled {
            self.stop_roaming();
        }
        self.settings_rev += 1;
        self.roam_update_schedule();
    }

    pub fn set_scale(&mut self, next: f64) {
        let next = (next.clamp(0.6, 1.25) * 100.0).round() / 100.0;
        if (next - self.scale).abs() < 0.001 {
            return;
        }
        let size = if (next - 0.6).abs() < (next - 0.8).abs() {
            "small"
        } else if (next - 1.0).abs() <= (next - 0.8).abs() {
            "large"
        } else {
            "medium"
        };
        let center_x = self.pet_x + self.pet_w() / 2.0;
        let bottom = self.pet_y + self.pet_h();
        self.scale = next;
        self.settings.set("petSize", size);
        self.settings.set("petScale", format!("{next}"));
        self.pet_x = (center_x - self.pet_w() / 2.0).round();
        self.pet_y = (bottom - self.pet_h()).round();
        self.clamp_position();
        self.save_position();
        self.settings_rev += 1;
    }

    pub fn set_walking_speed(&mut self, speed: f64) {
        let speed = if (30.0..=140.0).contains(&speed) { speed.round() } else { 80.0 };
        self.settings.set("walkingSpeed", speed.to_string());
        if let Some(travel) = &self.travel {
            let remaining = (travel.to.0 - self.pet_x).hypot(travel.to.1 - self.pet_y);
            let to = travel.to;
            let correction = travel.correction;
            self.start_travel(to, remaining, correction);
        }
        self.settings_rev += 1;
    }

    pub fn set_sound(&mut self, enabled: bool, volume: f64) {
        self.settings.set_bool("soundEffectsEnabled", enabled);
        let v = if (0.0..=1.0).contains(&volume) { (volume * 100.0).round() / 100.0 } else { 0.45 };
        self.settings.set("soundEffectsVolume", format!("{v}"));
        self.settings_rev += 1;
    }

    pub fn set_personality_flag(&mut self, key: &str, enabled: bool) {
        const KEYS: [&str; 9] = [
            "livingPersonalityEnabled",
            "pointerAwarenessEnabled",
            "welcomeBackGreetingsEnabled",
            "personalityDialogueEnabled",
            "musicAwarenessEnabled",
            "dailyGreetingsEnabled",
            "focusNudgesEnabled",
            "dailySummaryEnabled",
            "memoryCallbacksEnabled",
        ];
        if !KEYS.contains(&key) {
            return;
        }
        self.settings.set_bool(key, enabled);
        self.personality_settings_changed();
        if key == "musicAwarenessEnabled" {
            self.sync_music_bubble();
        }
        self.settings_rev += 1;
    }

    pub fn set_break_text(&mut self, text: &str) {
        self.settings.set("breakText", text.to_string());
        self.timer_rev += 1;
    }

    pub fn daily_summary(&mut self) {
        if self.daily_summary_enabled() {
            self.request(Category::DailySummary);
        }
    }

    pub fn dismiss_bubble(&mut self) {
        self.hide_interaction();
    }

    pub fn set_panel(&mut self, f: impl FnOnce(&mut Panels)) {
        let was_tasks = self.panels.tasks;
        f(&mut self.panels);
        if was_tasks && !self.panels.tasks && self.pending_task_praise {
            self.pending_task_praise = false;
            self.timers.start(T::DeferredPraise, 0);
        }
    }

    // ---- tasks ----------------------------------------------------------------------------

    pub fn persist_tasks(&mut self) {
        let json = self.tasks.to_json();
        self.settings.set("tasksJson", json);
        self.tasks_rev += 1;
        self.schedule_task_reminders();
    }

    pub fn toggle_task(&mut self, id: &str) {
        let today = clock::today_key();
        let was_done_today = self
            .tasks
            .tasks
            .iter()
            .any(|t| t.id == id && t.completed && clock::same_local_day(t.completed_at, &today));
        let completed = self.tasks.toggle_completed(id);
        if completed.is_some() {
            self.stats.record_task(&today, 1);
            self.persist_stats();
        } else if was_done_today {
            self.stats.record_task(&today, -1);
            self.persist_stats();
        }
        self.persist_tasks();
        if completed.is_some() {
            self.play(Sound::Task);
            self.pending_task_praise = true;
            self.timers.stop(T::FocusNudge);
            let done = self.tasks.completed_count();
            if done == 1 || (done >= 5 && done % 5 == 0) {
                let (title, desc) = if done == 1 {
                    ("Our first little task win! ♡".to_string(), "One small thing finished, and a lovely start to our list.")
                } else {
                    (format!("{done} tasks completed together ♡"), "A growing list of little wins, one step at a time.")
                };
                if matches!(self.memories.add("productivity", &title, desc, &format!("completed-tasks-{done}")), Ok(true)) {
                    self.persist_memories();
                }
            }
        }
    }

    // ---- memories -------------------------------------------------------------------------

    pub fn persist_memories(&mut self) {
        let json = self.memories.to_json();
        self.settings.set("memoriesJson", json);
        self.memories_rev += 1;
        self.schedule_memory_callbacks();
    }

    // ---- timers ---------------------------------------------------------------------------

    /// Start, pause or resume the timer in its current mode (the Timer
    /// window's main button, `momo --timer`).
    pub fn toggle_timer(&mut self) {
        let t = &mut self.timer;
        let events = match t.mode {
            Mode::Pomodoro if t.pomo_state == Phase::Running => t.pause_pomo(),
            Mode::Pomodoro => {
                t.start_pomo();
                Vec::new()
            }
            Mode::Stopwatch => {
                if t.stopwatch_phase == Phase::Running {
                    t.pause_stopwatch()
                } else {
                    t.start_stopwatch()
                }
                Vec::new()
            }
            Mode::Countdown if t.phase == Phase::Running => t.pause(),
            Mode::Countdown => t.start(),
        };
        self.after_timer_change(events);
    }

    /// Stops whichever timer is running or paused, back to its full length.
    pub fn stop_timer(&mut self) {
        let t = &mut self.timer;
        if matches!(t.pomo_state, Phase::Running | Phase::Paused) {
            t.reset_pomo_phase();
        } else if matches!(t.phase, Phase::Running | Phase::Paused) {
            t.reset();
        } else if matches!(t.stopwatch_phase, Phase::Running | Phase::Paused) {
            t.reset_stopwatch();
        } else {
            return;
        }
        self.after_timer_change(Vec::new());
    }

    pub fn after_timer_change(&mut self, events: Vec<TimerEvent>) {
        self.timer.persist(&mut self.settings);
        self.timer_rev += 1;
        self.record_timer_stats(&events);
        for event in events {
            self.play(Sound::Timer);
            self.request(Category::TimerComplete);
            let (title, body) = match event {
                TimerEvent::FocusSessionCompleted => ("🍅 Focus session done", "Break time! Thoda stretch kar le."),
                TimerEvent::CountdownCompleted => ("⏰ Timer done", "Countdown khatam ho gaya."),
            };
            self.link_alert("timer", title, body, None);
            if event == TimerEvent::FocusSessionCompleted {
                let done = self.timer.completed_focus_sessions;
                if done >= 4 && done % 4 == 0 {
                    if matches!(
                        self.memories.add(
                            "focus",
                            &format!("{done} cozy focus sessions"),
                            "You made room for focused work, one session at a time.",
                            &format!("focus-sessions-{done}"),
                        ),
                        Ok(true)
                    ) {
                        self.persist_memories();
                    }
                }
            }
        }
    }

    // ---- roaming --------------------------------------------------------------------------

    fn stop_roaming(&mut self) {
        self.timers.stop(T::RoamSession);
        self.timers.stop(T::RoamCooldown);
        self.timers.stop(T::RoamPause);
        self.travel = None;
        self.roam_session_active = false;
    }

    fn roam_update_schedule(&mut self) {
        if !self.roaming_enabled() {
            self.stop_roaming();
            return;
        }
        if !self.roam_eligible() {
            self.timers.stop(T::RoamPause);
            if self.travel.as_ref().is_some_and(|t| !t.correction) {
                self.travel = None;
            }
            return;
        }
        if self.travel.is_some() {
            return;
        }
        if self.correct_position_if_needed() {
            return;
        }
        if !self.roam_session_active && !self.timers.running(T::RoamCooldown) {
            self.roam_start_session();
        } else if self.roam_session_active && !self.timers.running(T::RoamPause) {
            self.roam_pause_before_next(false);
        }
    }

    fn roam_start_session(&mut self) {
        self.roam_session_active = true;
        self.roam_session_deadline = Some(Instant::now() + Duration::from_millis(ROAM_SESSION_MS));
        self.timers.start(T::RoamSession, ROAM_SESSION_MS);
        self.roam_pause_before_next(true);
    }

    fn roam_pause_before_next(&mut self, first: bool) {
        if !self.roam_eligible()
            || !self.roam_session_active
            || self.travel.is_some()
            || self.roam_session_deadline.is_none_or(|d| Instant::now() >= d)
        {
            return;
        }
        let ms = if first { rand_ms(700, 800) } else { rand_ms(500, 1500) };
        self.timers.start(T::RoamPause, ms);
    }

    fn correct_position_if_needed(&mut self) -> bool {
        let (min_x, min_y, max_x, max_y) = self.roam_bounds();
        let safe_x = self.pet_x.clamp(min_x, max_x.max(min_x));
        let safe_y = self.pet_y.clamp(min_y, max_y.max(min_y));
        if safe_x == self.pet_x && safe_y == self.pet_y {
            return false;
        }
        let to = (safe_x.round(), safe_y.round());
        let dx = to.0 - self.pet_x;
        if dx != 0.0 {
            self.walk_direction = if dx < 0.0 { -1 } else { 1 };
            self.last_travel_direction = self.walk_direction;
        }
        let distance = dx.hypot(to.1 - self.pet_y);
        self.start_travel(to, distance, true);
        true
    }

    fn start_travel(&mut self, to: (f64, f64), distance: f64, correction: bool) {
        let duration_ms = (distance / self.walking_speed() * 1000.0).round().max(1.0);
        self.travel = Some(Travel {
            from: (self.pet_x, self.pet_y),
            to,
            start: Instant::now(),
            duration_ms,
            correction,
        });
    }

    fn choose_destination(&mut self, cx: f64, cy: f64) -> ((f64, f64), usize) {
        let (min_x, min_y, max_x, max_y) = self.roam_bounds();
        let span_x = (max_x - min_x).max(0.0);
        let span_y = (max_y - min_y).max(0.0);
        let diagonal = span_x.hypot(span_y).max(1.0);
        let preferred = (diagonal * 0.22).clamp(180.0, 420.0);
        let short_trip = fastrand::f64() < 0.18;
        let min_distance = if short_trip { (preferred * 0.4).max(90.0) } else { preferred };
        let mut best: Option<((f64, f64), usize)> = None;
        let mut best_score = f64::NEG_INFINITY;
        let recent = &self.recent_regions;
        for region in 0..9 {
            let previous_visit = recent.iter().rposition(|r| *r == region);
            if !short_trip && recent.len() >= 4 && previous_visit.is_some_and(|p| p + 4 >= recent.len()) {
                continue;
            }
            let (col, row) = ((region % 3) as f64, (region / 3) as f64);
            let (left, right) = (min_x + span_x * col / 3.0, min_x + span_x * (col + 1.0) / 3.0);
            let (top, bottom) = (min_y + span_y * row / 3.0, min_y + span_y * (row + 1.0) / 3.0);
            let age = match previous_visit {
                None => recent.len() as f64 + 1.0,
                Some(p) => (recent.len() - p) as f64,
            };
            for _ in 0..10 {
                let x = (left + fastrand::f64() * (right - left)).round().clamp(min_x, max_x);
                let y = (top + fastrand::f64() * (bottom - top)).round().clamp(min_y, max_y);
                let (dx, dy) = (x - cx, y - cy);
                let distance = dx.hypot(dy);
                if distance < min_distance {
                    continue;
                }
                if self.recent_destinations.iter().any(|(ox, oy)| (x - ox).hypot(y - oy) < 170.0) {
                    continue;
                }
                let reverse = self.last_travel_direction != 0
                    && dx * self.last_travel_direction as f64 * 1.0 < 0.0
                    && dx.abs() < span_x * 0.42;
                if reverse && distance < diagonal * 0.48 {
                    continue;
                }
                let penalty = if reverse { 45.0 } else { 0.0 };
                let score = if short_trip {
                    age * 3.0 - distance / diagonal * 60.0 + fastrand::f64() * 24.0
                } else {
                    age * 28.0 + (distance / diagonal).min(2.0) * 28.0 + fastrand::f64() * 50.0 - penalty
                };
                if score > best_score {
                    best_score = score;
                    best = Some(((x, y), region));
                }
            }
        }
        if best.is_none() {
            for region in 0..9 {
                let x = min_x + span_x * ((region % 3) as f64 + 0.5) / 3.0;
                let y = min_y + span_y * ((region / 3) as f64 + 0.5) / 3.0;
                let score = (x - cx).hypot(y - cy) - if recent.contains(&region) { diagonal } else { 0.0 };
                if best.is_none() || score > best_score {
                    best = Some(((x, y), region));
                    best_score = score;
                }
            }
        }
        let ((x, y), region) = best.unwrap_or(((cx, cy), 4));
        ((x.round().clamp(min_x, max_x), y.round().clamp(min_y, max_y)), region)
    }

    fn roam_begin_movement(&mut self) {
        if !self.roam_eligible()
            || !self.roam_session_active
            || self.roam_session_deadline.is_none_or(|d| Instant::now() >= d)
        {
            self.roam_update_schedule();
            return;
        }
        if self.correct_position_if_needed() {
            return;
        }
        let (cx, cy) = (self.pet_x, self.pet_y);
        let (to, region) = self.choose_destination(cx, cy);
        let distance = (to.0 - cx).hypot(to.1 - cy);
        if distance < 1.0 {
            self.roam_pause_before_next(false);
            return;
        }
        let dx = to.0 - cx;
        if dx != 0.0 {
            self.walk_direction = if dx < 0.0 { -1 } else { 1 };
            self.last_travel_direction = self.walk_direction;
        }
        self.recent_regions.push(region);
        if self.recent_regions.len() > 9 {
            self.recent_regions.remove(0);
        }
        self.recent_destinations.push(to);
        if self.recent_destinations.len() > 5 {
            self.recent_destinations.remove(0);
        }
        self.start_travel(to, distance, false);
    }

    /// Advance roaming travel; returns true while still moving.
    pub fn advance_travel(&mut self) -> bool {
        let Some(travel) = self.travel.clone() else { return false };
        let t = (travel.start.elapsed().as_secs_f64() * 1000.0 / travel.duration_ms).min(1.0);
        self.pet_x = travel.from.0 + (travel.to.0 - travel.from.0) * t;
        self.pet_y = travel.from.1 + (travel.to.1 - travel.from.1) * t;
        if t < 1.0 {
            return true;
        }
        self.travel = None;
        self.save_position();
        if travel.correction {
            self.roam_update_schedule();
        } else if self.roam_eligible() && self.roam_session_active {
            self.roam_pause_before_next(false);
        }
        self.reconcile();
        false
    }
}

fn join(values: &[u32]) -> String {
    values.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brain() -> Brain {
        let mut b = Brain::new(Settings::parse("[Momo]\nsoundEffectsEnabled=true\n"));
        b.set_area(1920.0, 1080.0);
        b.reconcile();
        b
    }

    #[test]
    fn headpat_awards_affinity_once_per_cooldown() {
        let mut b = brain();
        b.clicked();
        assert_eq!(b.expression, Expr::Headpat);
        assert!(b.sounds.contains(&Sound::Headpat));
        b.finish_headpat();
        assert_eq!(b.affinity_points, 1);
        assert_eq!(b.expression, Expr::Idle);
        b.clicked();
        b.finish_headpat();
        assert_eq!(b.affinity_points, 1, "cooldown prevents farming");
    }

    #[test]
    fn milestone_celebration_and_memory() {
        let mut b = brain();
        b.affinity_points = 9;
        b.clicked();
        b.finish_headpat();
        assert_eq!(b.affinity_points, 10);
        assert_eq!(b.active_milestone, 10);
        assert!(b.interaction_visible);
        assert!(b.memories.has_source("affinity-10"));
    }

    #[test]
    fn selected_expression_persists() {
        let mut b = brain();
        b.menu_expression(Expr::Pout);
        assert_eq!(b.settings.get("expression"), Some("pout"));
        assert_eq!(b.selected, Expr::Pout);
    }

    #[test]
    fn roaming_picks_destinations_inside_bounds() {
        let mut b = brain();
        for _ in 0..200 {
            let ((x, y), _) = b.choose_destination(b.pet_x, b.pet_y);
            assert!(x >= 0.0 && x <= 1920.0 - b.pet_w());
            assert!(y >= 0.0 && y <= 1080.0 - b.pet_h());
        }
    }

    #[test]
    fn goodbye_quits_after_timers() {
        let mut b = brain();
        b.begin_goodbye();
        assert!(b.shutting_down && b.goodbye_visible);
        b.fire(T::Goodbye);
        assert!(b.quit);
    }

    #[test]
    fn welcome_back_after_long_gap() {
        let old = now_ms() - 2 * 60 * 60 * 1000;
        let mut b = Brain::new(Settings::parse(&format!(
            "[Momo]\nlastSessionTimestampMs={old}\ndailyGreetingsEnabled=false\n"
        )));
        b.begin_session();
        assert_eq!(b.expression, Expr::Headpat);
        assert!(b.bubble_active());
        assert!(b.bubble.dialogue_mode);
    }
}
