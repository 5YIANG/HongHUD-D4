use serde::{Deserialize, Serialize};

pub const PERIOD: i64 = 210 * 60;

// The desktop publishes deadlines only on state changes. The overlay uses its own clock.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BossNotice {
    pub preview_until: Option<i64>,
    pub target: Option<i64>,
    pub pinned_next: Option<i64>,
}
