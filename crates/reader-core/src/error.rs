#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("数据库错误：{0}")]
    Database(#[from] rusqlite::Error),
    #[error("序列化错误：{0}")]
    Serialization(#[from] serde_json::Error),
    #[error("文件错误：{0}")]
    Io(#[from] std::io::Error),
    #[error("不支持的文件格式：{0}")]
    UnsupportedFormat(String),
    #[error("文件编码无法识别：{0}")]
    Encoding(String),
    #[error("书源错误：{0}")]
    Source(String),
}
