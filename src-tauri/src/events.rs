use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct UiEvent {
    pub kind: String,
    pub message: String,
}
