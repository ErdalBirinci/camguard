//! Recovery engine state types and system actions.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryState {
    Idle,
    PassiveWait,
    Recheck,
    ControllerRecovery,
    ControllerPending,
    AdvancedPending,
    AdvancedExecuting,
    VerifyingReturn,
    Cooldown,
    ManualRequired,
}

impl RecoveryState {
    pub fn as_str(&self) -> &'static str {
        match self {
            RecoveryState::Idle => "idle",
            RecoveryState::PassiveWait => "passive_wait",
            RecoveryState::Recheck => "recheck",
            RecoveryState::ControllerRecovery => "controller_recovery",
            RecoveryState::ControllerPending => "controller_recovery",
            RecoveryState::AdvancedPending => "advanced_pending",
            RecoveryState::AdvancedExecuting => "advanced_recovery",
            RecoveryState::VerifyingReturn => "verifying",
            RecoveryState::Cooldown => "cooldown",
            RecoveryState::ManualRequired => "manual_required",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            RecoveryState::Idle => "Idle",
            RecoveryState::PassiveWait => "Waiting for passive recovery",
            RecoveryState::Recheck => "Re-checking device availability",
            RecoveryState::ControllerRecovery => "Controller recovery pending",
            RecoveryState::ControllerPending => "Controller recovery in progress",
            RecoveryState::AdvancedPending => "Waiting for your confirmation",
            RecoveryState::AdvancedExecuting => "Advanced device recovery in progress",
            RecoveryState::VerifyingReturn => "Verifying camera return",
            RecoveryState::Cooldown => "Cooldown after unsuccessful attempts",
            RecoveryState::ManualRequired => "Manual action required",
        }
    }
}

pub fn state_label(state: &RecoveryState) -> &'static str {
    state.label()
}

/// Actions the recovery engine asks the runtime to execute outside the state lock.
#[derive(Debug, Clone)]
pub enum SystemAction {
    RestartController {
        incident_id: Option<String>,
        attempt_id: Option<i64>,
        exe: String,
        pids: Vec<u32>,
    },
    StartController {
        incident_id: Option<String>,
        attempt_id: Option<i64>,
        exe: String,
    },
    ToggleDevice {
        incident_id: Option<String>,
        attempt_id: Option<i64>,
        instance_id: String,
        device_name: String,
    },
}

impl SystemAction {
    pub fn action_name(&self) -> &'static str {
        match self {
            SystemAction::RestartController { .. } => "controller_restart",
            SystemAction::StartController { .. } => "controller_start",
            SystemAction::ToggleDevice { .. } => "device_disable_enable",
        }
    }

    pub fn incident_id(&self) -> Option<&str> {
        match self {
            SystemAction::RestartController { incident_id, .. }
            | SystemAction::StartController { incident_id, .. }
            | SystemAction::ToggleDevice { incident_id, .. } => incident_id.as_deref(),
        }
    }

    pub fn attempt_id(&self) -> Option<i64> {
        match self {
            SystemAction::RestartController { attempt_id, .. }
            | SystemAction::StartController { attempt_id, .. }
            | SystemAction::ToggleDevice { attempt_id, .. } => *attempt_id,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ActionOutcome {
    pub incident_id: Option<String>,
    pub attempt_id: Option<i64>,
    /// controller_restart | controller_start | device_disable_enable
    pub action: String,
    pub ok: bool,
    pub detail: String,
}
