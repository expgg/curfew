use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum IpcCommand {
    Arm { seconds: u64 },
    Pause { remaining: u64 },
    Abort,
    ExecuteShutdown,
    Minimize,
    Close,
    DragWindow,
    SetAlwaysOnTop { pinned: bool },
}

#[derive(Debug, Clone)]
pub enum UserEvent {
    Ipc(String),
    TickRemaining(u64),
    RestoreForWarning(u64),
    ShutdownTriggered,
    ShowWindow,
    TrayAddTenMin,
    TrayAbort,
    Quit,
}

impl IpcCommand {
    pub fn parse(raw: &str) -> Option<Self> {
        serde_json::from_str::<Self>(raw).ok()
    }
}
