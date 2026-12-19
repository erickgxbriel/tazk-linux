use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TaskPriority {
    #[default]
    None = 0,
    Low = 1,
    Medium = 2,
    High = 3,
}

impl TaskPriority {
    pub fn from_level(level: i32) -> Self {
        match level {
            1 => Self::Low,
            2 => Self::Medium,
            3 => Self::High,
            _ => Self::None,
        }
    }

    pub fn level(self) -> i32 {
        self as i32
    }
}

impl Serialize for TaskPriority {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i32(self.level())
    }
}

impl<'de> Deserialize<'de> for TaskPriority {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let level = i32::deserialize(deserializer)?;
        Ok(Self::from_level(level))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaskRecurrenceRule {
    #[default]
    None,
    Daily,
    Weekdays,
    Weekly,
    Monthly,
}

impl TaskRecurrenceRule {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Daily => "DAILY",
            Self::Weekdays => "WEEKDAYS",
            Self::Weekly => "WEEKLY",
            Self::Monthly => "MONTHLY",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "DAILY" => Self::Daily,
            "WEEKDAYS" => Self::Weekdays,
            "WEEKLY" => Self::Weekly,
            "MONTHLY" => Self::Monthly,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tags: String,
    #[serde(default)]
    pub is_alarm: bool,
    #[serde(default)]
    pub priority: TaskPriority,
    pub due_date_epoch_day: Option<i64>,
    pub due_time_minutes: Option<i32>,
    #[serde(default)]
    pub duration_minutes: Option<i32>,
    #[serde(default)]
    pub reminder_offsets_minutes: String,
    #[serde(default)]
    pub estimated_pomodoros: Option<i32>,
    #[serde(default)]
    pub completed_pomodoros: i32,
    #[serde(default)]
    pub recurrence_rule: TaskRecurrenceRule,
    #[serde(default)]
    pub is_completed: bool,
    pub completed_at_millis: Option<i64>,
    pub created_at_millis: i64,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub sync_id: String,
    #[serde(default)]
    pub updated_at_millis: i64,
    #[serde(default)]
    pub deleted_at_millis: Option<i64>,
}

impl Task {
    pub fn parsed_reminder_offsets(&self) -> Vec<i32> {
        let mut out: Vec<i32> = self
            .reminder_offsets_minutes
            .split(',')
            .filter_map(|s| s.trim().parse::<i32>().ok())
            .filter(|&v| v >= 0)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subtask {
    pub id: i64,
    pub task_id: i64,
    pub title: String,
    #[serde(default)]
    pub is_completed: bool,
    #[serde(default)]
    pub position: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub tags: String,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default)]
    pub is_locked: bool,
    #[serde(default)]
    pub deleted_at_millis: Option<i64>,
    pub created_at_millis: i64,
    pub updated_at_millis: i64,
    #[serde(default)]
    pub sync_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SmartFilterDueWindow {
    #[default]
    Any,
    Overdue,
    Today,
    Upcoming,
    NoDate,
}

impl SmartFilterDueWindow {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Any => "ANY",
            Self::Overdue => "OVERDUE",
            Self::Today => "TODAY",
            Self::Upcoming => "UPCOMING",
            Self::NoDate => "NO_DATE",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "OVERDUE" => Self::Overdue,
            "TODAY" => Self::Today,
            "UPCOMING" => Self::Upcoming,
            "NO_DATE" => Self::NoDate,
            _ => Self::Any,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartFilter {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub priority_level: Option<i32>,
    #[serde(default)]
    pub tag_filter: String,
    #[serde(default)]
    pub due_window: SmartFilterDueWindow,
    pub created_at_millis: i64,
    #[serde(default)]
    pub sync_id: String,
    #[serde(default)]
    pub deleted_at_millis: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FocusMode {
    #[default]
    Pomodoro,
    Stopwatch,
}

impl FocusMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pomodoro => "POMODORO",
            Self::Stopwatch => "STOPWATCH",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "STOPWATCH" => Self::Stopwatch,
            _ => Self::Pomodoro,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusSession {
    pub id: i64,
    pub task_id: Option<i64>,
    pub mode: FocusMode,
    #[serde(default)]
    pub planned_seconds: i32,
    #[serde(default)]
    pub net_focus_seconds: i32,
    #[serde(default)]
    pub paused_seconds: i32,
    pub started_at_millis: i64,
    pub ended_at_millis: i64,
    #[serde(default)]
    pub is_completed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HabitFrequencyType {
    #[default]
    Daily,
    SpecificDays,
    XPerWeek,
}

impl HabitFrequencyType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "DAILY",
            Self::SpecificDays => "SPECIFIC_DAYS",
            Self::XPerWeek => "X_PER_WEEK",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "SPECIFIC_DAYS" => Self::SpecificDays,
            "X_PER_WEEK" => Self::XPerWeek,
            _ => Self::Daily,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HabitSection {
    #[default]
    Anytime,
    Morning,
    Afternoon,
    Evening,
}

impl HabitSection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Anytime => "ANYTIME",
            Self::Morning => "MORNING",
            Self::Afternoon => "AFTERNOON",
            Self::Evening => "EVENING",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "MORNING" => Self::Morning,
            "AFTERNOON" => Self::Afternoon,
            "EVENING" => Self::Evening,
            _ => Self::Anytime,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Habit {
    pub id: i64,
    pub name: String,
    pub frequency_type: HabitFrequencyType,
    #[serde(default = "default_days_mask")]
    pub days_mask: i32,
    #[serde(default = "default_target_per_week")]
    pub target_per_week: i32,
    pub reminder_hour: Option<i32>,
    pub reminder_minute: Option<i32>,
    pub created_at_millis: i64,
    #[serde(default)]
    pub section: HabitSection,
    #[serde(default)]
    pub start_epoch_day: Option<i64>,
    #[serde(default)]
    pub goal_days: Option<i32>,
    #[serde(default = "default_daily_target_count")]
    pub daily_target_count: i32,
    #[serde(default)]
    pub unit_label: String,
    #[serde(default)]
    pub sync_id: String,
    #[serde(default)]
    pub updated_at_millis: i64,
    #[serde(default)]
    pub deleted_at_millis: Option<i64>,
}

fn default_days_mask() -> i32 {
    0b111_1111
}

fn default_target_per_week() -> i32 {
    7
}

fn default_daily_target_count() -> i32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HabitLog {
    pub id: i64,
    pub habit_id: i64,
    pub epoch_day: i64,
    pub completed_at_millis: i64,
    #[serde(default = "default_daily_target_count")]
    pub progress_count: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSnapshot {
    #[serde(default = "default_backup_version")]
    pub version: i32,
    pub exported_at_millis: i64,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub subtasks: Vec<Subtask>,
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub focus_sessions: Vec<FocusSession>,
    #[serde(default)]
    pub habits: Vec<Habit>,
    #[serde(default)]
    pub habit_logs: Vec<HabitLog>,
    #[serde(default)]
    pub smart_filters: Vec<SmartFilter>,
}

fn default_backup_version() -> i32 {
    7
}
