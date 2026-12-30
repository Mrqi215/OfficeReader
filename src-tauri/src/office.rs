use reader_core::Chapter;
use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub(crate) fn read_office_file(
    path: &Path,
    format: &str,
    cancel: &AtomicBool,
) -> Result<String, String> {
    check_cancel(cancel)?;
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| format!("无法打开 Office 文件：{error}"))?;
    match format {
        "docx" => read_docx_archive(&mut archive, cancel),
        "xlsx" => read_xlsx_archive(&mut archive, cancel),
        _ => Err(format!("不支持的 Office 格式：{format}")),
    }
}

fn read_docx_archive<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    cancel: &AtomicBool,
) -> Result<String, String> {
    check_cancel(cancel)?;
    let xml = read_zip_entry(archive, "word/document.xml", cancel)
        .map_err(|error| format!("无法读取 DOCX 正文：{error}"))?;
    let mut output = String::new();
    let mut cursor = 0;
    while let Some(start_offset) = xml[cursor..].find("<w:p") {
        check_cancel(cancel)?;
        let start = cursor + start_offset;
        let Some(end_offset) = xml[start..].find("</w:p>") else {
            break;
        };
        let end = start + end_offset + "</w:p>".len();
        let paragraph = &xml[start..end];
        let text = extract_docx_paragraph(paragraph);
        if !text.trim().is_empty() {
            if !output.is_empty() {
                output.push('\n');
            }
            output.push_str(text.trim_end());
        }
        cursor = end;
    }
    if output.trim().is_empty() {
        return Err("DOCX 没有可读取的正文".into());
    }
    Ok(output)
}

fn extract_docx_paragraph(paragraph: &str) -> String {
    let mut output = String::new();
    let mut cursor = 0;
    while cursor < paragraph.len() {
        let rest = &paragraph[cursor..];
        let text_start = rest.find("<w:t");
        let tab_start = rest.find("<w:tab");
        let break_start = rest.find("<w:br");
        let Some((offset, kind)) = [
            text_start.map(|offset| (offset, 0_u8)),
            tab_start.map(|offset| (offset, 1_u8)),
            break_start.map(|offset| (offset, 2_u8)),
        ]
        .into_iter()
        .flatten()
        .min_by_key(|(offset, _)| *offset) else {
            break;
        };
        cursor += offset;
        match kind {
            0 => {
                let rest = &paragraph[cursor..];
                let Some(tag_end) = rest.find('>') else { break };
                let content_start = cursor + tag_end + 1;
                let Some(content_end_offset) = paragraph[content_start..].find("</w:t>") else {
                    break;
                };
                let content_end = content_start + content_end_offset;
                output.push_str(&decode_xml_text(&paragraph[content_start..content_end]));
                cursor = content_end + "</w:t>".len();
            }
            1 => {
                output.push('\t');
                cursor += paragraph[cursor..].find('>').unwrap_or(0) + 1;
            }
            _ => {
                output.push('\n');
                cursor += paragraph[cursor..].find('>').unwrap_or(0) + 1;
            }
        }
    }
    output
}

fn read_xlsx_archive<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    cancel: &AtomicBool,
) -> Result<String, String> {
    check_cancel(cancel)?;
    let shared_strings = match read_zip_entry(archive, "xl/sharedStrings.xml", cancel) {
        Ok(xml) => extract_xlsx_shared_strings(&xml, cancel)?,
        Err(error) if error.starts_with("缺少 Office 文件条目") => Vec::new(),
        Err(error) => return Err(error),
    };
    let sheet_labels = match read_zip_entry(archive, "xl/workbook.xml", cancel) {
        Ok(xml) => extract_xlsx_sheet_names(&xml),
        Err(error) if error.starts_with("缺少 Office 文件条目") => Vec::new(),
        Err(error) => return Err(error),
    };
    let mut sheet_names = archive
        .file_names()
        .filter_map(Result::ok)
        .filter(|name| name.starts_with("xl/worksheets/sheet") && name.ends_with(".xml"))
        .map(|name| name.into_owned())
        .collect::<Vec<_>>();
    sheet_names.sort_by_key(|name| {
        name.strip_prefix("xl/worksheets/sheet")
            .and_then(|value| value.strip_suffix(".xml"))
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(usize::MAX)
    });
    if sheet_names.is_empty() {
        return Err("XLSX 没有可读取的工作表".into());
    }
    let mut output = String::new();
    for (sheet_index, sheet_name) in sheet_names.iter().enumerate() {
        check_cancel(cancel)?;
        let xml = read_zip_entry(archive, sheet_name, cancel)?;
        let rows = extract_xlsx_rows(&xml, &shared_strings, cancel)?;
        if rows.iter().all(|row| row.trim().is_empty()) {
            continue;
        }
        if !output.is_empty() {
            output.push_str("\n\n");
        }
        let label = sheet_labels
            .get(sheet_index)
            .filter(|value| !value.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| {
                sheet_name
                    .rsplit('/')
                    .next()
                    .unwrap_or("工作表")
                    .to_string()
            });
        output.push_str(&format!("第 {} 章 {}\n", sheet_index + 1, label));
        output.push_str(&rows.join("\n"));
    }
    if output.trim().is_empty() {
        return Err("XLSX 没有可读取的单元格内容".into());
    }
    Ok(output)
}

fn read_zip_entry<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    cancel: &AtomicBool,
) -> Result<String, String> {
    check_cancel(cancel)?;
    let mut entry = archive
        .by_name(name)
        .map_err(|error| format!("缺少 Office 文件条目 {name}：{error}"))?;
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 64 * 1024];
    loop {
        check_cancel(cancel)?;
        let read = entry
            .read(&mut chunk)
            .map_err(|error| format!("无法读取 Office 文件条目 {name}：{error}"))?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..read]);
    }
    check_cancel(cancel)?;
    String::from_utf8(bytes)
        .map_err(|error| format!("Office 文件条目 {name} 不是有效 UTF-8：{error}"))
}

fn extract_xlsx_shared_strings(xml: &str, cancel: &AtomicBool) -> Result<Vec<String>, String> {
    let mut values = Vec::new();
    let mut cursor = 0;
    while let Some(start_offset) = xml[cursor..].find("<si") {
        check_cancel(cancel)?;
        let start = cursor + start_offset;
        let Some(end_offset) = xml[start..].find("</si>") else {
            break;
        };
        let end = start + end_offset + "</si>".len();
        values.push(extract_all_xml_text(&xml[start..end], "t"));
        cursor = end;
    }
    Ok(values)
}

fn extract_xlsx_sheet_names(xml: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut cursor = 0;
    while let Some(start_offset) = xml[cursor..].find("<sheet") {
        let start = cursor + start_offset;
        let Some(end_offset) = xml[start..].find('>') else {
            break;
        };
        let end = start + end_offset + 1;
        if let Some(name) = attribute_value(&xml[start..end], "name") {
            values.push(decode_xml_text(&name));
        }
        cursor = end;
    }
    values
}

fn extract_xlsx_rows(
    xml: &str,
    shared_strings: &[String],
    cancel: &AtomicBool,
) -> Result<Vec<String>, String> {
    let mut rows = Vec::new();
    let mut cursor = 0;
    while let Some(start_offset) = xml[cursor..].find("<row") {
        check_cancel(cancel)?;
        let start = cursor + start_offset;
        let Some(end_offset) = xml[start..].find("</row>") else {
            break;
        };
        let end = start + end_offset + "</row>".len();
        let row_xml = &xml[start..end];
        let mut cells = Vec::new();
        let mut cell_cursor = 0;
        while let Some(cell_start_offset) = row_xml[cell_cursor..].find("<c") {
            let cell_start = cell_cursor + cell_start_offset;
            let Some(cell_end_offset) = row_xml[cell_start..].find("</c>") else {
                break;
            };
            let cell_end = cell_start + cell_end_offset + "</c>".len();
            let cell_xml = &row_xml[cell_start..cell_end];
            let cell_type = attribute_value(cell_xml, "t");
            let raw = if cell_type.as_deref() == Some("inlineStr") {
                extract_all_xml_text(cell_xml, "t")
            } else {
                let value = extract_tag_text(cell_xml, "v");
                if cell_type.as_deref() == Some("s") {
                    value
                        .and_then(|index| index.parse::<usize>().ok())
                        .and_then(|index| shared_strings.get(index).cloned())
                        .unwrap_or_default()
                } else {
                    value.unwrap_or_default()
                }
            };
            cells.push(decode_xml_text(&raw));
            cell_cursor = cell_end;
        }
        rows.push(cells.join("\t"));
        cursor = end;
    }
    Ok(rows)
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("导入已取消".into())
    } else {
        Ok(())
    }
}

fn extract_all_xml_text(xml: &str, tag: &str) -> String {
    let mut output = String::new();
    let mut cursor = 0;
    let needle = format!("<{}", tag);
    let closing = format!("</{}>", tag);
    while let Some(start_offset) = xml[cursor..].find(&needle) {
        let start = cursor + start_offset;
        let Some(tag_end_offset) = xml[start..].find('>') else {
            break;
        };
        let content_start = start + tag_end_offset + 1;
        let Some(content_end_offset) = xml[content_start..].find(&closing) else {
            break;
        };
        let content_end = content_start + content_end_offset;
        output.push_str(&decode_xml_text(&xml[content_start..content_end]));
        cursor = content_end + closing.len();
    }
    output
}

fn extract_tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].to_string())
}

fn attribute_value(xml: &str, attribute: &str) -> Option<String> {
    let needle = format!("{}=\"", attribute);
    let start = xml.find(&needle)? + needle.len();
    let end = xml[start..].find('"')? + start;
    Some(xml[start..end].to_string())
}

fn decode_xml_text(value: &str) -> String {
    let mut output = value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    let mut cursor = 0;
    while let Some(start_offset) = output[cursor..].find("&#") {
        let start = cursor + start_offset;
        let Some(end_offset) = output[start..].find(';') else {
            break;
        };
        let end = start + end_offset;
        let number = &output[start + 2..end];
        let parsed = if let Some(hex) = number
            .strip_prefix('x')
            .or_else(|| number.strip_prefix('X'))
        {
            u32::from_str_radix(hex, 16).ok()
        } else {
            number.parse::<u32>().ok()
        };
        if let Some(character) = parsed.and_then(char::from_u32) {
            output.replace_range(start..=end, &character.to_string());
            cursor = start + character.len_utf8();
        } else {
            cursor = end + 1;
        }
    }
    output
}

pub(crate) fn write_office_file(
    path: &Path,
    format: &str,
    title: &str,
    chapters: &[Chapter],
) -> Result<(), String> {
    let file = File::create(path).map_err(|error| format!("无法创建导出文件：{error}"))?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    match format {
        "docx" => write_docx_archive(&mut writer, options, title, chapters)?,
        "xlsx" => write_xlsx_archive(&mut writer, options, title, chapters)?,
        _ => return Err(format!("不支持的导出格式：{format}")),
    }
    writer
        .finish()
        .map_err(|error| format!("无法完成 Office 导出：{error}"))?;
    Ok(())
}

fn write_docx_archive<W: Write + std::io::Seek>(
    writer: &mut ZipWriter<W>,
    options: SimpleFileOptions,
    title: &str,
    chapters: &[Chapter],
) -> Result<(), String> {
    let document = build_docx_document(title, chapters);
    for (name, content) in [
        ("[Content_Types].xml", DOCX_CONTENT_TYPES),
        ("_rels/.rels", DOCX_ROOT_RELS),
        ("word/_rels/document.xml.rels", DOCX_DOCUMENT_RELS),
    ] {
        writer
            .start_file(name, options)
            .map_err(|e| e.to_string())?;
        writer
            .write_all(content.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    writer
        .start_file("word/document.xml", options)
        .map_err(|e| e.to_string())?;
    writer
        .write_all(document.as_bytes())
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn build_docx_document(title: &str, chapters: &[Chapter]) -> String {
    let mut body = String::new();
    body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Title\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", docx_text(title)));
    for chapter in chapters {
        body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", docx_text(&chapter.title)));
        for paragraph in chapter
            .content
            .split("\n\n")
            .map(str::trim)
            .filter(|text| !text.is_empty())
        {
            body.push_str(&format!(
                "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                docx_text(paragraph)
            ));
        }
    }
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/></w:sectPr></w:body></w:document>", body)
}

fn docx_text(value: &str) -> String {
    escape_xml(value).replace('\n', "<w:br/>")
}

fn write_xlsx_archive<W: Write + std::io::Seek>(
    writer: &mut ZipWriter<W>,
    options: SimpleFileOptions,
    title: &str,
    chapters: &[Chapter],
) -> Result<(), String> {
    let sheet_count = chapters.len().max(1);
    let content_types = build_xlsx_content_types(sheet_count);
    let workbook = build_xlsx_workbook(title, chapters);
    let relationships = build_xlsx_relationships(sheet_count);
    for (name, content) in [
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", XLSX_ROOT_RELS.to_string()),
        ("xl/workbook.xml", workbook),
        ("xl/_rels/workbook.xml.rels", relationships),
    ] {
        writer
            .start_file(name, options)
            .map_err(|e| e.to_string())?;
        writer
            .write_all(content.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    for index in 0..sheet_count {
        let chapter = chapters.get(index);
        let sheet = build_xlsx_sheet(chapter, title);
        writer
            .start_file(format!("xl/worksheets/sheet{}.xml", index + 1), options)
            .map_err(|e| e.to_string())?;
        writer
            .write_all(sheet.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn build_xlsx_content_types(sheet_count: usize) -> String {
    let overrides = (1..=sheet_count).map(|index| format!("<Override PartName=\"/xl/worksheets/sheet{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>", index)).collect::<String>();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>{}</Types>", overrides)
}

fn build_xlsx_workbook(title: &str, chapters: &[Chapter]) -> String {
    let mut used_names = HashSet::new();
    let sheets = (0..chapters.len().max(1))
        .map(|index| {
            let name = chapters
                .get(index)
                .map(|chapter| chapter.title.as_str())
                .unwrap_or(title);
            format!(
                "<sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>",
                escape_xml(&unique_sheet_name(name, index, &mut used_names)),
                index + 1,
                index + 1
            )
        })
        .collect::<String>();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>{}</sheets></workbook>", sheets)
}

fn build_xlsx_relationships(sheet_count: usize) -> String {
    let relationships = (1..=sheet_count).map(|index| format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{}.xml\"/>", index, index)).collect::<String>();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}</Relationships>", relationships)
}

fn build_xlsx_sheet(chapter: Option<&Chapter>, title: &str) -> String {
    let mut rows = vec![title.to_string()];
    if let Some(chapter) = chapter {
        rows.push(chapter.title.clone());
        rows.extend(
            chapter
                .content
                .split("\n\n")
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(ToOwned::to_owned),
        );
    }
    let row_xml = rows.into_iter().enumerate().map(|(index, value)| format!("<row r=\"{}\"><c r=\"A{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c></row>", index + 1, index + 1, escape_xml(&value))).collect::<String>();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{}</sheetData></worksheet>", row_xml)
}

fn sheet_name(value: &str, index: usize) -> String {
    let mut name = value
        .chars()
        .filter(|character| !matches!(character, ':' | '\\' | '/' | '?' | '*' | '[' | ']'))
        .collect::<String>();
    if name.is_empty() {
        name = format!("工作表{}", index + 1);
    }
    name.chars().take(31).collect()
}

fn unique_sheet_name(value: &str, index: usize, used: &mut HashSet<String>) -> String {
    let base = sheet_name(value, index);
    if used.insert(base.clone()) {
        return base;
    }
    for suffix_index in 2..1000 {
        let suffix = format!(" ({suffix_index})");
        let prefix: String = base
            .chars()
            .take(31usize.saturating_sub(suffix.chars().count()))
            .collect();
        let candidate = format!("{prefix}{suffix}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
    }
    format!("工作表{}", index + 1)
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

const DOCX_CONTENT_TYPES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/></Types>";
const DOCX_ROOT_RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>";
const DOCX_DOCUMENT_RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>";
const XLSX_ROOT_RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>";

#[cfg(test)]
mod tests {
    use super::{read_office_file, write_office_file};
    use reader_core::Chapter;
    use std::fs::remove_file;
    use std::path::Path;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn exports_and_reads_docx_and_xlsx_round_trip() {
        let chapters = vec![
            Chapter {
                id: "chapter-1".into(),
                book_id: "book-1".into(),
                chapter_index: 0,
                title: "第一章 起点".into(),
                content: "第一段，包含 & 和 < 符号。\n\n第二段。".into(),
                start_offset: 0,
                end_offset: 20,
            },
            Chapter {
                id: "chapter-2".into(),
                book_id: "book-1".into(),
                chapter_index: 1,
                title: "第二章 继续".into(),
                content: "第三段正文。".into(),
                start_offset: 20,
                end_offset: 30,
            },
        ];
        let docx_path =
            std::env::temp_dir().join(format!("office-reader-docx-{}.docx", std::process::id()));
        let xlsx_path =
            std::env::temp_dir().join(format!("office-reader-xlsx-{}.xlsx", std::process::id()));
        write_office_file(&docx_path, "docx", "测试书", &chapters).expect("write docx");
        write_office_file(&xlsx_path, "xlsx", "测试书", &chapters).expect("write xlsx");

        let cancel = AtomicBool::new(false);
        let docx = read_office_file(&docx_path, "docx", &cancel).expect("read docx");
        assert!(docx.contains("测试书"));
        assert!(docx.contains("第一章 起点"));
        assert!(docx.contains("第一段，包含 & 和 < 符号。"));
        assert!(docx.contains("第三段正文。"));

        let xlsx = read_office_file(&xlsx_path, "xlsx", &cancel).expect("read xlsx");
        assert!(xlsx.contains("第一章 起点"));
        assert!(xlsx.contains("第一段，包含 & 和 < 符号。"));
        assert!(xlsx.contains("第二章 继续"));
        assert!(xlsx.contains("第 1 章 第一章 起点"));

        remove_file(docx_path).expect("remove docx");
        remove_file(xlsx_path).expect("remove xlsx");
    }

    #[test]
    fn cancelled_office_read_stops_before_opening_file() {
        let cancel = AtomicBool::new(true);
        let error = read_office_file(Path::new("/missing-office-file.docx"), "docx", &cancel)
            .expect_err("cancelled read should fail");
        assert_eq!(error, "导入已取消");
    }
}
