use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReaderMode {
    Word,
    Excel,
}

impl Default for ReaderMode {
    fn default() -> Self {
        Self::Word
    }
}

impl ReaderMode {
    pub fn window_title(self) -> &'static str {
        match self {
            Self::Word => "Office Reader · Word 模式",
            Self::Excel => "Office Reader · Excel 模式",
        }
    }

    pub fn icon_name(self) -> &'static str {
        match self {
            Self::Word => "word",
            Self::Excel => "excel",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskbarIconStrategy {
    RuntimeWindowIcon,
    RecreateWindowPreservingState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformWindowState {
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
    pub always_on_top: bool,
    pub reader_mode: ReaderMode,
    pub compact_mode: bool,
}

impl Default for PlatformWindowState {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 820,
            maximized: false,
            always_on_top: false,
            reader_mode: ReaderMode::Word,
            compact_mode: false,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("快捷键格式无效：{0}")]
    InvalidShortcut(String),
    #[error("系统拒绝注册快捷键：{0}")]
    RegistrationFailed(String),
}

pub trait ShortcutManager {
    fn register(&mut self, action: &str, shortcut: &str) -> Result<(), PlatformError>;
    fn unregister(&mut self, action: &str) -> Result<(), PlatformError>;
}
