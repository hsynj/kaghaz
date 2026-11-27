mod common;

use common::{
    fixture_corrupted_archives, fixture_lists_and_tables, fixture_minimal_ltr,
    fixture_persian_bidi_mixed, fixture_rich_formatting_headings, write_fixture_to_tempdir,
};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::HashSet;
use std::io::{Cursor, Read};
use zip::result::ZipError;
use zip::ZipArchive;

fn verify_xml_well_formed(entry_name: &str, xml_content: &str) -> Result<(), String> {
    let mut reader = Reader::from_str(xml_content);
    reader.config_mut().trim_text(false);

    let mut buf = Vec::new();
    let mut tag_stack: Vec<Vec<u8>> = Vec::new();
    let mut saw_root = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                saw_root = true;
                tag_stack.push(e.name().as_ref().to_vec());
            }
            Ok(Event::Empty(_)) => {
                saw_root = true;
            }
            Ok(Event::End(e)) => {
                let end_name = e.name().as_ref().to_vec();
                match tag_stack.pop() {
                    Some(open_name) if open_name == end_name => {}
                    Some(open_name) => {
                        return Err(format!(
                            "{entry_name}: mismatched closing tag </{}> for <{}>",
                            String::from_utf8_lossy(&end_name),
                            String::from_utf8_lossy(&open_name),
                        ));
                    }
                    None => {
                        return Err(format!(
                            "{entry_name}: unexpected closing tag </{}> with empty stack",
                            String::from_utf8_lossy(&end_name),
                        ));
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(format!("{entry_name}: XML parse error: {err}"));
            }
            _ => {}
        }
        buf.clear();
    }

    if !saw_root {
        return Err(format!("{entry_name}: XML document has no root element"));
    }
    if !tag_stack.is_empty() {
        let unclosed: Vec<String> = tag_stack
            .iter()
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect();
        return Err(format!(
            "{entry_name}: unclosed XML tags remaining at EOF: {:?}",
            unclosed
        ));
    }

    Ok(())
}

fn read_archive_entry(archive: &mut ZipArchive<Cursor<Vec<u8>>>, name: &str) -> String {
    let mut file = archive
        .by_name(name)
        .unwrap_or_else(|e| panic!("missing expected entry {name}: {e}"));
    let mut content = String::new();
    file.read_to_string(&mut content)
        .unwrap_or_else(|e| panic!("failed reading UTF-8 entry {name}: {e}"));
    content
}

fn assert_valid_docx_archive(bytes: Vec<u8>, expected_parts: &[&str]) {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("valid ZIP archive expected");
    let mut present_names = HashSet::new();

    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .unwrap_or_else(|e| panic!("failed to open ZIP entry #{idx}: {e}"));
        let name = entry.name().to_string();
        present_names.insert(name.clone());

        if name.ends_with(".xml") || name.ends_with(".rels") {
            let mut xml = String::new();
            entry
                .read_to_string(&mut xml)
                .unwrap_or_else(|e| panic!("entry {name} is not valid UTF-8: {e}"));
            verify_xml_well_formed(&name, &xml)
                .unwrap_or_else(|err| panic!("XML well-formedness check failed: {err}"));
        }
    }

    for required in ["[Content_Types].xml", "_rels/.rels", "word/document.xml"] {
        assert!(
            present_names.contains(required),
            "archive missing core OOXML part {required}; found: {present_names:?}"
        );
    }

    for extra in expected_parts {
        assert!(
            present_names.contains(*extra),
            "archive missing expected OOXML part {extra}; found: {present_names:?}"
        );
    }
}

#[test]
fn valid_fixtures_pass_zip_and_xml_well_formedness() {
    assert_valid_docx_archive(fixture_minimal_ltr(), &["docProps/core.xml", "word/styles.xml"]);
    assert_valid_docx_archive(
        fixture_persian_bidi_mixed(),
        &["docProps/core.xml", "word/styles.xml"],
    );
    assert_valid_docx_archive(
        fixture_rich_formatting_headings(),
        &[
            "docProps/core.xml",
            "word/styles.xml",
            "word/_rels/document.xml.rels",
        ],
    );
    assert_valid_docx_archive(
        fixture_lists_and_tables(),
        &[
            "docProps/core.xml",
            "word/styles.xml",
            "word/numbering.xml",
            "word/_rels/document.xml.rels",
        ],
    );
}

#[test]
fn minimal_ltr_fixture_has_a4_section_and_english_text() {
    let bytes = fixture_minimal_ltr();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("minimal fixture ZIP");
    let doc_xml = read_archive_entry(&mut archive, "word/document.xml");

    assert!(doc_xml.contains(r#"<w:pgSz w:w="11906" w:h="16838"/>"#));
    assert!(doc_xml.contains("Kaghaz Minimal LTR Fixture"));
}

#[test]
fn persian_bidi_mixed_fixture_preserves_zwnj_and_complex_script_tags() {
    let bytes = fixture_persian_bidi_mixed();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("persian bidi fixture ZIP");
    let doc_xml = read_archive_entry(&mut archive, "word/document.xml");

    assert!(
        doc_xml.contains('\u{200c}'),
        "Persian fixture must preserve U+200C ZWNJ"
    );
    assert!(doc_xml.contains("می\u{200c}روم"));
    assert!(doc_xml.contains("واژه\u{200c}پرداز"));
    assert!(doc_xml.contains("Rust + Tauri v2"));
    assert!(doc_xml.contains("<w:bidi/>"));
    assert!(doc_xml.contains(r#"<w:rFonts w:cs="Vazirmatn"/>"#));
    assert!(doc_xml.contains(r#"<w:rFonts w:ascii="Inter" w:hAnsi="Inter" w:cs="Vazirmatn"/>"#));
    assert!(doc_xml.contains(r#"<w:szCs w:val="28"/>"#));
    assert!(doc_xml.contains("<w:rtl/>"));
}

#[test]
fn rich_formatting_headings_fixture_contains_styles_marks_and_hyperlink_rels() {
    let bytes = fixture_rich_formatting_headings();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("rich formatting fixture ZIP");

    let doc_xml = read_archive_entry(&mut archive, "word/document.xml");
    let styles_xml = read_archive_entry(&mut archive, "word/styles.xml");
    let rels_xml = read_archive_entry(&mut archive, "word/_rels/document.xml.rels");

    for style in ["Heading1", "Heading2", "Heading3"] {
        assert!(doc_xml.contains(&format!(r#"w:val="{style}""#)));
        assert!(styles_xml.contains(&format!(r#"w:styleId="{style}""#)));
    }
    assert!(styles_xml.contains(r#"<w:outlineLvl w:val="0"/>"#));
    assert!(doc_xml.contains("<w:b/><w:bCs/>") || (doc_xml.contains("<w:b/>") && doc_xml.contains("<w:bCs/>")));
    assert!(doc_xml.contains("<w:i/>") && doc_xml.contains("<w:iCs/>"));
    assert!(doc_xml.contains(r#"<w:u w:val="single"/>"#));
    assert!(doc_xml.contains("<w:strike/>"));
    assert!(doc_xml.contains(r#"<w:color w:val="0F172A"/>"#));
    assert!(doc_xml.contains(r#"<w:hyperlink r:id="rId1""#));
    assert!(rels_xml.contains(r#"Id="rId1""#));
    assert!(rels_xml.contains(r#"Target="https://kaghaz.dev/docs""#));
    assert!(rels_xml.contains(r#"TargetMode="External""#));
}

#[test]
fn lists_and_tables_fixture_contains_persian_numbering_and_rtl_merged_table() {
    let bytes = fixture_lists_and_tables();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("lists and tables fixture ZIP");

    let numbering_xml = read_archive_entry(&mut archive, "word/numbering.xml");
    let doc_xml = read_archive_entry(&mut archive, "word/document.xml");

    assert!(numbering_xml.contains(r#"<w:numFmt w:val="bullet"/>"#));
    assert!(numbering_xml.contains(r#"<w:numFmt w:val="hindiNumbers"/>"#));
    assert!(doc_xml.contains("<w:bidiVisual/>"));
    assert!(doc_xml.contains(r#"<w:gridSpan w:val="2"/>"#));
    assert!(doc_xml.contains(r#"<w:vMerge w:val="restart"/>"#));
    assert!(doc_xml.contains(r#"<w:vMerge w:val="continue"/>"#));
    assert!(doc_xml.contains(r#"w:fill="F1F5F9""#));
}

#[test]
fn corrupted_fixtures_fail_cleanly_as_expected() {
    let corrupted = fixture_corrupted_archives();

    // 1. Truncated non-ZIP bytes fail ZipArchive::new
    let err = ZipArchive::new(Cursor::new(corrupted.truncated_non_zip))
        .expect_err("truncated bytes must fail ZIP opening");
    assert!(matches!(err, ZipError::InvalidArchive(_)));

    // 2. Missing word/document.xml opens as ZIP, but lookup returns FileNotFound
    let mut missing_archive =
        ZipArchive::new(Cursor::new(corrupted.missing_document_xml)).expect("valid outer ZIP");
    match missing_archive.by_name("word/document.xml") {
        Err(err) => assert!(matches!(err, ZipError::FileNotFound)),
        Ok(_) => panic!("word/document.xml must be absent"),
    }

    // 3. Malformed XML opens as ZIP, but fails well-formedness check
    let mut malformed_archive =
        ZipArchive::new(Cursor::new(corrupted.malformed_xml)).expect("valid outer ZIP");
    let bad_doc_xml = read_archive_entry(&mut malformed_archive, "word/document.xml");
    let xml_err = verify_xml_well_formed("word/document.xml", &bad_doc_xml)
        .expect_err("malformed XML must fail well-formedness");
    assert!(
        xml_err.contains("mismatched") || xml_err.contains("unclosed") || xml_err.contains("parse error"),
        "unexpected error text: {xml_err}"
    );
}

#[test]
fn tempdir_helper_writes_readable_fixture_file() {
    let bytes = fixture_minimal_ltr();
    let (_dir, path) = write_fixture_to_tempdir(&bytes, "sample.docx").expect("write tempdir");
    let disk_bytes = std::fs::read(&path).expect("read fixture back");
    assert_eq!(bytes, disk_bytes);
}
