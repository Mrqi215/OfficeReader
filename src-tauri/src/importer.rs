use encoding_rs::{BIG5, GB18030, UTF_16BE, UTF_16LE};
use epub::doc::{EpubDoc, NavPoint};
use reader_core::normalize_document;
use std::fs::File;
use std::io::{BufReader, ErrorKind, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter};

pub(crate) fn import_event(app: &AppHandle, name: &str, id: &str, progress: u8, message: &str) {
    let _ = app.emit(
        name,
        serde_json::json!({
            "import_id": id,
            "progress": progress,
            "message": message,
        }),
    );
}

pub(crate) fn read_import_file(
    path: &Path,
    cancel: &AtomicBool,
    app: &AppHandle,
    import_id: &str,
    encoding: &str,
) -> Result<String, String> {
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    let total = file.metadata().map(|meta| meta.len()).unwrap_or(0);
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 64 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("导入已取消".into());
        }
        let read = match file.read(&mut chunk) {
            Ok(read) => read,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.to_string()),
        };
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..read]);
        let progress = if total == 0 {
            100
        } else {
            ((bytes.len() as u64 * 80) / total).min(80) as u8
        };
        import_event(
            app,
            "book-import-progress",
            import_id,
            progress,
            "正在读取文件",
        );
    }
    decode_import_bytes(&bytes, encoding)
}

pub(crate) fn read_epub_file(
    path: &Path,
    cancel: &AtomicBool,
    app: &AppHandle,
    import_id: &str,
) -> Result<String, String> {
    let mut doc = EpubDoc::new(path).map_err(|error| format!("无法打开 EPUB：{error}"))?;
    let total = doc.get_num_chapters();
    if total == 0 {
        return Err("EPUB 没有可读取的章节".into());
    }
    let mut output = String::new();
    for (index, (title, content)) in extract_epub_sections(&mut doc, cancel, |done| {
        let progress = (done * 80 / total.max(1)) as u8;
        import_event(
            app,
            "book-import-progress",
            import_id,
            progress,
            "正在读取 EPUB 章节",
        );
    })?
    .into_iter()
    .enumerate()
    {
        if index > 0 {
            output.push_str("\n\n");
        }
        // Keep a parser-recognizable boundary while retaining the TOC label.
        output.push_str(&format!("第 {} 章 {}\n\n{}", index + 1, title, content));
    }
    if output.trim().is_empty() {
        return Err("EPUB 没有可读取的正文".into());
    }
    Ok(output)
}

fn extract_epub_sections(
    doc: &mut EpubDoc<BufReader<File>>,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(usize),
) -> Result<Vec<(String, String)>, String> {
    let total = doc.get_num_chapters();
    let toc = doc.toc.clone();
    let mut sections = Vec::new();
    for index in 0..total {
        if cancel.load(Ordering::Relaxed) {
            return Err("导入已取消".into());
        }
        if !doc.set_current_chapter(index) {
            continue;
        }
        let chapter_path = doc.get_current_path();
        let title = chapter_path
            .as_ref()
            .and_then(|path| find_toc_label(&toc, path))
            .unwrap_or_else(|| format!("第 {} 章", index + 1));
        let (html, _) = doc
            .get_current_str()
            .ok_or_else(|| format!("无法读取 EPUB 第 {} 章", index + 1))?;
        let content = normalize_document("html", &html);
        if !content.trim().is_empty() {
            sections.push((title.trim().to_string(), content.trim().to_string()));
        }
        on_progress(index + 1);
    }
    Ok(sections)
}

fn find_toc_label(points: &[NavPoint], path: &std::path::Path) -> Option<String> {
    let normalized_path = path.to_string_lossy().split('#').next()?.to_string();
    for point in points {
        let point_path = point
            .content
            .to_string_lossy()
            .split('#')
            .next()?
            .to_string();
        if point_path == normalized_path
            || point_path.ends_with(&normalized_path)
            || normalized_path.ends_with(&point_path)
        {
            return Some(point.label.clone());
        }
        if let Some(label) = find_toc_label(&point.children, path) {
            return Some(label);
        }
    }
    None
}

fn decode_import_bytes(bytes: &[u8], encoding: &str) -> Result<String, String> {
    let encoding = encoding.trim().to_ascii_lowercase();
    match encoding.as_str() {
        "utf-8" | "utf8" => String::from_utf8(bytes.to_vec())
            .map_err(|_| "文件编码无法识别，请选择正确的编码后重试".to_string()),
        "gb18030" | "gbk" => decode_with(GB18030, bytes),
        "big5" | "big-5" => decode_with(BIG5, bytes),
        "utf-16le" | "utf16le" => decode_with(UTF_16LE, bytes),
        "utf-16be" | "utf16be" => decode_with(UTF_16BE, bytes),
        _ => Err(format!("不支持的文件编码：{encoding}")),
    }
}

fn decode_with(encoding: &'static encoding_rs::Encoding, bytes: &[u8]) -> Result<String, String> {
    let (text, _, had_errors) = encoding.decode(bytes);
    if had_errors {
        Err("文件编码无法识别，请选择正确的编码后重试".into())
    } else {
        Ok(text.into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::{extract_epub_sections, find_toc_label};
    use epub::doc::EpubDoc;
    use std::fs::{remove_file, File};
    use std::io::Write;
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use zip::write::SimpleFileOptions;

    fn fixture_path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("office-reader-epub-{}.epub", std::process::id()))
    }

    fn write_fixture(path: &Path) {
        let file = File::create(path).expect("create fixture");
        let mut archive = zip::ZipWriter::new(file);
        let stored =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let deflated =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        archive.start_file("mimetype", stored).expect("mimetype");
        archive
            .write_all(b"application/epub+zip")
            .expect("mimetype data");
        archive
            .start_file("META-INF/container.xml", deflated)
            .expect("container");
        archive.write_all(br#"<?xml version="1.0"?><container><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#).expect("container data");
        archive
            .start_file("OEBPS/content.opf", deflated)
            .expect("opf");
        archive.write_all(br#"<?xml version="1.0"?><package version="2.0" xmlns="http://www.idpf.org/2007/opf"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Fixture</dc:title><dc:language>zh</dc:language><dc:identifier id="id">fixture</dc:identifier></metadata><manifest><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/><item id="ch1" href="chapter1.xhtml" media-type="application/xhtml+xml"/><item id="ch2" href="chapter2.xhtml" media-type="application/xhtml+xml"/></manifest><spine toc="ncx"><itemref idref="ch1"/><itemref idref="ch2"/></spine></package>"#).expect("opf data");
        archive.start_file("OEBPS/toc.ncx", deflated).expect("toc");
        archive.write_all(r#"<?xml version="1.0"?><ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><head/><docTitle><text>Fixture</text></docTitle><navMap><navPoint id="n1" playOrder="1"><navLabel><text>目录一</text></navLabel><content src="chapter1.xhtml#start"/></navPoint><navPoint id="n2" playOrder="2"><navLabel><text>目录二</text></navLabel><content src="chapter2.xhtml"/></navPoint></navMap></ncx>"#.as_bytes()).expect("toc data");
        archive
            .start_file("OEBPS/chapter1.xhtml", deflated)
            .expect("chapter one");
        archive
            .write_all(
                "<html><body><h1>内部标题一</h1><p>第一段正文。</p></body></html>".as_bytes(),
            )
            .expect("chapter one data");
        archive
            .start_file("OEBPS/chapter2.xhtml", deflated)
            .expect("chapter two");
        archive
            .write_all(
                "<html><body><h1>内部标题二</h1><p>第二段正文。</p></body></html>".as_bytes(),
            )
            .expect("chapter two data");
        archive.finish().expect("finish fixture");
    }

    #[test]
    fn reads_spine_in_order_and_matches_toc_fragments() {
        let path = fixture_path();
        write_fixture(&path);
        let mut doc = EpubDoc::new(&path).expect("open fixture");
        let sections = extract_epub_sections(&mut doc, &AtomicBool::new(false), |_| {})
            .expect("extract sections");
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].0, "目录一");
        assert!(sections[0].1.contains("第一段正文"));
        assert_eq!(sections[1].0, "目录二");
        assert_eq!(
            find_toc_label(&doc.toc, Path::new("OEBPS/chapter1.xhtml")),
            Some("目录一".into())
        );
        remove_file(path).expect("remove fixture");
    }
}
