use aes::Aes128;
use base64::Engine;
use cbc::Decryptor;
use cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
use reqwest::blocking::Client;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

const QIMAO_SEARCH_URL: &str = "https://api-bc.wtzw.com/api/v5/search/words";
const QIMAO_CHAPTER_LIST_URL: &str = "https://api-ks.wtzw.com/api/v1/chapter/chapter-list";
const QIMAO_CHAPTER_CONTENT_URL: &str = "https://api-ks.wtzw.com/api/v1/chapter/content";
const SOURCE_CATALOG_URLS: [&str; 2] = [
    "https://liufuyou.github.io/read/sources/yck-novel.json",
    "https://liufuyou.github.io/read/sources/yiove-novel.json",
];

#[derive(Debug, Clone, Serialize)]
pub struct SourceSearchBook {
    pub id: String,
    pub title: String,
    pub author: String,
    pub cover_url: Option<String>,
    pub intro: String,
    pub words: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceChapter {
    pub id: String,
    pub title: String,
    pub words: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceCatalogEntry {
    pub name: String,
    pub url: String,
    pub group: String,
    pub supported: bool,
    pub reason: String,
}

pub struct QimaoClient {
    client: Client,
}

impl QimaoClient {
    pub fn new() -> Result<Self, crate::CoreError> {
        Self::build(false)
    }

    pub fn direct() -> Result<Self, crate::CoreError> {
        Self::build(true)
    }

    fn build(direct: bool) -> Result<Self, crate::CoreError> {
        let mut builder = Client::builder();
        if direct {
            builder = builder.no_proxy();
        }
        let client = builder
            .user_agent("OfficeReader/0.1")
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|error| crate::CoreError::Source(format!("书源客户端初始化失败：{error}")))?;
        Ok(Self { client })
    }

    pub fn catalog(&self) -> Result<Vec<SourceCatalogEntry>, crate::CoreError> {
        let mut output = Vec::new();
        for url in SOURCE_CATALOG_URLS {
            let response = self
                .client
                .get(url)
                .timeout(Duration::from_secs(6))
                .send()
                .map_err(source_request_error)?;
            let response = response.error_for_status().map_err(source_request_error)?;
            let sources = response
                .json::<Vec<Value>>()
                .map_err(source_request_error)?;
            output.extend(sources.into_iter().map(parse_catalog_entry));
        }
        Ok(output)
    }

    pub fn search(
        &self,
        query: &str,
        page: Option<u32>,
    ) -> Result<Vec<SourceSearchBook>, crate::CoreError> {
        let value = self.qimao_get(
            QIMAO_SEARCH_URL,
            vec![
                ("gender".into(), "3".into()),
                ("imei_ip".into(), "2937357107".into()),
                ("page".into(), page.unwrap_or(1).to_string()),
                ("wd".into(), query.into()),
            ],
        )?;
        parse_search_books(&value)
    }

    pub fn chapters(&self, book_id: &str) -> Result<Vec<SourceChapter>, crate::CoreError> {
        let value = self.qimao_get(QIMAO_CHAPTER_LIST_URL, vec![("id".into(), book_id.into())])?;
        parse_chapters(&value)
    }

    pub fn chapter_content(
        &self,
        book_id: &str,
        chapter_id: &str,
    ) -> Result<String, crate::CoreError> {
        let value = self.qimao_get(
            QIMAO_CHAPTER_CONTENT_URL,
            vec![
                ("id".into(), book_id.into()),
                ("chapterId".into(), chapter_id.into()),
            ],
        )?;
        let encoded = value
            .pointer("/data/content")
            .and_then(Value::as_str)
            .ok_or_else(|| crate::CoreError::Source("书源没有返回章节正文".into()))?;
        decrypt_qimao_content(encoded)
    }

    fn qimao_get(
        &self,
        url: &str,
        params: Vec<(String, String)>,
    ) -> Result<Value, crate::CoreError> {
        let response = self
            .client
            .get(url)
            .headers(qimao_header_map()?)
            .query(&signed_query(params))
            .send()
            .map_err(source_request_error)?;
        let response = response.error_for_status().map_err(source_request_error)?;
        response.json().map_err(source_request_error)
    }
}

fn qimao_header_map() -> Result<HeaderMap, crate::CoreError> {
    let mut headers = HeaderMap::new();
    for (key, value) in qimao_headers() {
        let name = HeaderName::from_bytes(key.as_bytes())
            .map_err(|error| crate::CoreError::Source(format!("书源请求头名称无效：{error}")))?;
        let value = HeaderValue::from_str(&value)
            .map_err(|error| crate::CoreError::Source(format!("书源请求头值无效：{error}")))?;
        headers.insert(name, value);
    }
    Ok(headers)
}

fn source_request_error(error: reqwest::Error) -> crate::CoreError {
    let message = if error.is_timeout() {
        "请求超时，请检查网络后重试".into()
    } else if let Some(status) = error.status() {
        format!("服务返回 HTTP {}，请稍后重试", status.as_u16())
    } else if error.is_decode() {
        "返回的数据格式不正确，请稍后重试".into()
    } else {
        "无法连接书源，请检查网络后重试".into()
    };
    crate::CoreError::Source(message)
}

fn parse_catalog_entry(source: Value) -> SourceCatalogEntry {
    let name = source
        .get("bookSourceName")
        .and_then(Value::as_str)
        .unwrap_or("未命名书源")
        .to_string();
    let url = source
        .get("bookSourceUrl")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let supported = reqwest::Url::parse(&url).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https") && url.host_str() == Some("api-bc.wtzw.com")
    });
    SourceCatalogEntry {
        name,
        url,
        group: source
            .get("bookSourceGroup")
            .and_then(Value::as_str)
            .unwrap_or("小说")
            .to_string(),
        supported,
        reason: if supported {
            "已适配搜索、目录和正文".into()
        } else {
            "暂未适配，不执行自定义脚本".into()
        },
    }
}

fn parse_search_books(value: &Value) -> Result<Vec<SourceSearchBook>, crate::CoreError> {
    let books = value
        .pointer("/data/books")
        .and_then(Value::as_array)
        .ok_or_else(|| crate::CoreError::Source("书源没有返回搜索结果".into()))?;
    Ok(books
        .iter()
        .map(|book| SourceSearchBook {
            id: book
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            title: strip_html(
                book.get("original_title")
                    .or_else(|| book.get("title"))
                    .and_then(Value::as_str)
                    .unwrap_or("未命名"),
            ),
            author: book
                .get("original_author")
                .or_else(|| book.get("author"))
                .and_then(Value::as_str)
                .unwrap_or("未知作者")
                .into(),
            cover_url: book
                .get("image_link")
                .and_then(Value::as_str)
                .map(str::to_string),
            intro: strip_html(
                book.get("intro")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ),
            words: book
                .get("words_num")
                .and_then(Value::as_str)
                .map(str::to_string),
        })
        .collect())
}

fn parse_chapters(value: &Value) -> Result<Vec<SourceChapter>, crate::CoreError> {
    let chapters = value
        .pointer("/data/chapter_lists")
        .and_then(Value::as_array)
        .ok_or_else(|| crate::CoreError::Source("书源没有返回目录".into()))?;
    Ok(chapters
        .iter()
        .map(|chapter| SourceChapter {
            id: chapter
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            title: strip_html(
                chapter
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("未命名章节"),
            ),
            words: chapter
                .get("words")
                .and_then(Value::as_str)
                .map(str::to_string),
        })
        .collect())
}

fn strip_html(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut inside = false;
    for ch in value.chars() {
        match ch {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => output.push(ch),
            _ => {}
        }
    }
    output
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .trim()
        .to_string()
}

pub fn qimao_headers() -> HashMap<String, String> {
    let mut headers: HashMap<String, String> = [
        ("app-version", "51110"),
        ("platform", "android"),
        ("reg", "0"),
        ("AUTHORIZATION", ""),
        ("application-id", "com.****.reader"),
        ("net-env", "1"),
        ("channel", "unknown"),
        ("qm-params", ""),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value.to_string()))
    .collect();
    let mut entries = headers.iter().collect::<Vec<_>>();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    let body = entries
        .iter()
        .map(|(key, value)| format!("{}={}", key, value))
        .collect::<String>();
    headers.insert(
        "sign".into(),
        format!("{:x}", md5::compute(format!("{}d3dGiJc651gSQ8w1", body))),
    );
    headers
}

pub fn signed_query(mut params: Vec<(String, String)>) -> Vec<(String, String)> {
    params.sort_by(|a, b| a.0.cmp(&b.0));
    let body = params
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<String>();
    let sign = format!("{:x}", md5::compute(format!("{body}d3dGiJc651gSQ8w1")));
    params.push(("sign".into(), sign));
    params
}

pub fn decrypt_qimao_content(encoded: &str) -> Result<String, crate::CoreError> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|error| crate::CoreError::Source(format!("正文 Base64 无法解码：{error}")))?;
    if bytes.len() < 16 {
        return Err(crate::CoreError::Source("章节正文格式错误".into()));
    }
    let (iv, encrypted) = bytes.split_at(16);
    let mut buffer = encrypted.to_vec();
    let decrypted = Decryptor::<Aes128>::new_from_slices(b"242ccb8230d709e1", iv)
        .map_err(|error| crate::CoreError::Source(format!("正文密钥初始化失败：{error}")))?
        .decrypt_padded_mut::<Pkcs7>(&mut buffer)
        .map_err(|error| crate::CoreError::Source(format!("正文解密失败：{error}")))?;
    String::from_utf8(decrypted.to_vec())
        .map_err(|error| crate::CoreError::Source(format!("正文不是有效 UTF-8：{error}")))
}

#[cfg(test)]
mod tests {
    use super::{
        decrypt_qimao_content, parse_catalog_entry, parse_chapters, parse_search_books,
        qimao_headers, signed_query,
    };
    use aes::Aes128;
    use base64::Engine;
    use cbc::Encryptor;
    use cipher::{block_padding::Pkcs7, BlockEncryptMut, KeyIvInit};

    fn encoded_content(text: &str) -> String {
        let iv = b"0123456789abcdef";
        let mut buffer = text.as_bytes().to_vec();
        let position = buffer.len();
        buffer.resize(position + 16, 0);
        let encrypted = Encryptor::<Aes128>::new_from_slices(b"242ccb8230d709e1", iv)
            .expect("cipher")
            .encrypt_padded_mut::<Pkcs7>(&mut buffer, position)
            .expect("encrypt");
        let mut payload = iv.to_vec();
        payload.extend_from_slice(encrypted);
        base64::engine::general_purpose::STANDARD.encode(payload)
    }

    #[test]
    fn decrypts_qimao_payload_with_iv_prefix() {
        let encoded = encoded_content("星河正文");
        assert_eq!(
            decrypt_qimao_content(&encoded).expect("decrypt"),
            "星河正文"
        );
    }

    #[test]
    fn rejects_invalid_qimao_payload() {
        assert!(decrypt_qimao_content("not-base64").is_err());
        assert!(decrypt_qimao_content("AQID").is_err());
    }

    #[test]
    fn signs_headers_and_query_parameters_deterministically() {
        let headers = qimao_headers();
        assert!(headers.get("sign").is_some_and(|value| !value.is_empty()));
        let signed = signed_query(vec![
            ("wd".into(), "星河".into()),
            ("page".into(), "1".into()),
        ]);
        assert_eq!(signed.last().map(|item| item.0.as_str()), Some("sign"));
    }

    #[test]
    fn parses_search_response_and_cleans_html() {
        let value = serde_json::json!({
            "data": {
                "books": [{
                    "id": "book-1",
                    "original_title": "<em>星河</em>",
                    "original_author": "作者",
                    "intro": "简介&nbsp;&amp;正文",
                    "image_link": "https://example.test/cover.jpg",
                    "words_num": "10000"
                }]
            }
        });
        let books = parse_search_books(&value).expect("search response");
        assert_eq!(books[0].title, "星河");
        assert_eq!(books[0].intro, "简介 &正文");
    }

    #[test]
    fn parses_chapter_response() {
        let value = serde_json::json!({
            "data": {
                "chapter_lists": [{
                    "id": "chapter-1",
                    "title": "<b>第一章</b>",
                    "words": "1200"
                }]
            }
        });
        let chapters = parse_chapters(&value).expect("chapter response");
        assert_eq!(chapters[0].id, "chapter-1");
        assert_eq!(chapters[0].title, "第一章");
    }

    #[test]
    fn rejects_missing_source_payloads() {
        assert!(parse_search_books(&serde_json::json!({})).is_err());
        assert!(parse_chapters(&serde_json::json!({})).is_err());
    }

    #[test]
    fn classifies_catalog_sources_without_claiming_download_support() {
        let entry = parse_catalog_entry(serde_json::json!({
            "bookSourceName": "七猫",
            "bookSourceUrl": "https://api-bc.wtzw.com",
            "bookSourceGroup": "正版"
        }));
        assert!(entry.supported);
        assert_eq!(entry.reason, "已适配搜索、目录和正文");
        assert_eq!(entry.group, "正版");
    }
}
