//! Safe `.docx` ZIP archive opener with zip-bomb limits and part extraction.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;
use zip::ZipArchive;
use zip::result::ZipError;

use crate::document_model::LoadProgressStage;
use crate::error::AppError;

/// Maximum uncompressed size allowed for any single XML/media part (64 MiB).
pub const MAX_UNCOMPRESSED_PART_BYTES: u64 = 64 * 1024 * 1024;

/// Maximum ZIP entry count allowed in a `.docx` package.
pub const MAX_ARCHIVE_ENTRIES: usize = 2048;

/// Extracted UTF-8 OOXML parts and binary media entries needed to construct a `KaghazDocument`.
#[derive(Debug, Clone)]
pub struct DocxPackageParts {
    pub core_props_xml: Option<String>,
    pub styles_xml: Option<String>,
    pub numbering_xml: Option<String>,
    pub document_rels_xml: Option<String>,
    pub document_xml: String,
    pub media_parts: HashMap<String, Vec<u8>>,
    pub header_footer_parts: HashMap<String, String>,
}

/// Reads and validates a `.docx` file from disk into extracted XML parts.
pub fn read_package_from_path(path: &Path) -> Result<DocxPackageParts, AppError> {
    read_package_from_path_with_progress(path, |_, _, _| {})
}

/// Reads and validates a `.docx` file from disk while reporting `reading_archive` progress.
pub fn read_package_from_path_with_progress<F>(
    path: &Path,
    mut on_progress: F,
) -> Result<DocxPackageParts, AppError>
where
    F: FnMut(LoadProgressStage, u8, String),
{
    on_progress(
        LoadProgressStage::ReadingArchive,
        2,
        "Reading .docx file from disk...".to_string(),
    );
    let bytes = std::fs::read(path).map_err(|err| {
        AppError::io_with_details(
            format!("Failed to read .docx file '{}'", path.display()),
            err.to_string(),
        )
    })?;
    read_package_from_bytes_with_progress(&bytes, &mut on_progress)
}

/// Reads and validates `.docx` bytes in memory into extracted XML parts.
pub fn read_package_from_bytes(bytes: &[u8]) -> Result<DocxPackageParts, AppError> {
    read_package_from_bytes_with_progress(bytes, |_, _, _| {})
}

/// Reads and validates `.docx` bytes in memory while reporting `reading_archive` progress (`4%..=20%`).
pub fn read_package_from_bytes_with_progress<F>(
    bytes: &[u8],
    mut on_progress: F,
) -> Result<DocxPackageParts, AppError>
where
    F: FnMut(LoadProgressStage, u8, String),
{
    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor).map_err(|err| {
        AppError::invalid_zip_with_details("File is not a valid .docx ZIP archive", err.to_string())
    })?;

    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(AppError::invalid_zip_with_details(
            "Archive exceeds maximum allowed entry count",
            format!(
                "Found {} entries; maximum allowed is {}",
                archive.len(),
                MAX_ARCHIVE_ENTRIES
            ),
        ));
    }

    on_progress(
        LoadProgressStage::ReadingArchive,
        6,
        "Extracting OOXML package parts...".to_string(),
    );

    // Verify core OOXML manifest exists.
    let _content_types = read_required_xml_part(&mut archive, "[Content_Types].xml")?;
    let document_xml = read_required_xml_part(&mut archive, "word/document.xml")?;

    let core_props_xml = read_optional_xml_part(&mut archive, "docProps/core.xml")?;
    let styles_xml = read_optional_xml_part(&mut archive, "word/styles.xml")?;
    let numbering_xml = read_optional_xml_part(&mut archive, "word/numbering.xml")?;
    let document_rels_xml = read_optional_xml_part(&mut archive, "word/_rels/document.xml.rels")?;
    let media_parts = read_media_parts(&mut archive, &mut on_progress)?;
    let header_footer_parts = read_header_footer_parts(&mut archive)?;

    on_progress(
        LoadProgressStage::ReadingArchive,
        20,
        "Archive extracted".to_string(),
    );

    Ok(DocxPackageParts {
        core_props_xml,
        styles_xml,
        numbering_xml,
        document_rels_xml,
        document_xml,
        media_parts,
        header_footer_parts,
    })
}

fn read_header_footer_parts<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
) -> Result<HashMap<String, String>, AppError> {
    let mut parts = HashMap::new();
    for idx in 0..archive.len() {
        let entry = archive.by_index(idx).map_err(|err| {
            AppError::invalid_zip_with_details(
                format!("Failed to open archive entry #{idx}"),
                err.to_string(),
            )
        })?;
        let name = entry.name().to_string();
        let is_hf = (name.starts_with("word/header") || name.starts_with("word/footer"))
            && name.ends_with(".xml")
            && !name.ends_with('/');
        if !is_hf {
            continue;
        }
        if entry.size() > MAX_UNCOMPRESSED_PART_BYTES {
            return Err(AppError::invalid_zip_with_details(
                format!("Header/footer entry '{name}' exceeds maximum uncompressed size limit"),
                format!(
                    "Declared size {} bytes exceeds {} bytes limit",
                    entry.size(),
                    MAX_UNCOMPRESSED_PART_BYTES
                ),
            ));
        }

        let mut limited = entry.take(MAX_UNCOMPRESSED_PART_BYTES + 1);
        let mut buf = Vec::new();
        limited.read_to_end(&mut buf).map_err(|err| {
            AppError::invalid_zip_with_details(
                format!("Failed to decompress header/footer entry '{name}'"),
                err.to_string(),
            )
        })?;
        if buf.len() as u64 > MAX_UNCOMPRESSED_PART_BYTES {
            return Err(AppError::invalid_zip_with_details(
                format!("Header/footer entry '{name}' exceeds 64 MiB uncompressed limit"),
                "Aborted decompression to prevent zip-bomb memory exhaustion",
            ));
        }
        let xml = String::from_utf8(buf).map_err(|err| {
            AppError::malformed_ooxml_with_details(
                format!("Archive entry '{name}' is not valid UTF-8"),
                err.to_string(),
            )
        })?;
        parts.insert(name, xml);
    }
    Ok(parts)
}

fn read_media_parts<R: Read + std::io::Seek, F>(
    archive: &mut ZipArchive<R>,
    on_progress: &mut F,
) -> Result<HashMap<String, Vec<u8>>, AppError>
where
    F: FnMut(LoadProgressStage, u8, String),
{
    let total_media = archive
        .file_names()
        .filter(|name| name.starts_with("word/media/") && !name.ends_with('/'))
        .count();

    let mut media = HashMap::new();
    let mut loaded: usize = 0;
    let mut last_percent: u8 = 6;

    for idx in 0..archive.len() {
        let entry = archive.by_index(idx).map_err(|err| {
            AppError::invalid_zip_with_details(
                format!("Failed to open archive entry #{idx}"),
                err.to_string(),
            )
        })?;
        let name = entry.name().to_string();
        if !name.starts_with("word/media/") || name.ends_with('/') {
            continue;
        }
        if entry.size() > MAX_UNCOMPRESSED_PART_BYTES {
            return Err(AppError::invalid_zip_with_details(
                format!("Media entry '{name}' exceeds maximum uncompressed size limit"),
                format!(
                    "Declared size {} bytes exceeds {} bytes limit",
                    entry.size(),
                    MAX_UNCOMPRESSED_PART_BYTES
                ),
            ));
        }

        let mut limited = entry.take(MAX_UNCOMPRESSED_PART_BYTES + 1);
        let mut buf = Vec::new();
        limited.read_to_end(&mut buf).map_err(|err| {
            AppError::invalid_zip_with_details(
                format!("Failed to decompress media entry '{name}'"),
                err.to_string(),
            )
        })?;
        if buf.len() as u64 > MAX_UNCOMPRESSED_PART_BYTES {
            return Err(AppError::invalid_zip_with_details(
                format!("Media entry '{name}' exceeds 64 MiB uncompressed limit"),
                "Aborted decompression to prevent zip-bomb memory exhaustion",
            ));
        }
        media.insert(name, buf);
        loaded += 1;

        if total_media > 0 && (loaded.is_multiple_of(15) || loaded == total_media) {
            let pct = (6 + (loaded * 12) / total_media).min(18) as u8;
            if pct > last_percent || loaded == total_media {
                last_percent = pct;
                on_progress(
                    LoadProgressStage::ReadingArchive,
                    pct,
                    format!("Reading embedded images ({loaded}/{total_media})..."),
                );
            }
        }
    }
    Ok(media)
}

fn read_required_xml_part<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    part_name: &str,
) -> Result<String, AppError> {
    match read_optional_xml_part(archive, part_name)? {
        Some(content) => Ok(content),
        None => Err(AppError::missing_part_with_details(
            format!("Missing required OOXML part '{part_name}'"),
            "Expected a valid ECMA-376 WordprocessingML package",
        )),
    }
}

fn read_optional_xml_part<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    part_name: &str,
) -> Result<Option<String>, AppError> {
    let entry = match archive.by_name(part_name) {
        Ok(file) => file,
        Err(ZipError::FileNotFound) => return Ok(None),
        Err(err) => {
            return Err(AppError::invalid_zip_with_details(
                format!("Failed to open archive entry '{part_name}'"),
                err.to_string(),
            ));
        }
    };

    if entry.size() > MAX_UNCOMPRESSED_PART_BYTES {
        return Err(AppError::invalid_zip_with_details(
            format!("Archive entry '{part_name}' exceeds maximum uncompressed size limit"),
            format!(
                "Declared size {} bytes exceeds {} bytes limit",
                entry.size(),
                MAX_UNCOMPRESSED_PART_BYTES
            ),
        ));
    }

    let mut limited = entry.take(MAX_UNCOMPRESSED_PART_BYTES + 1);
    let mut buf = Vec::new();
    limited.read_to_end(&mut buf).map_err(|err| {
        AppError::invalid_zip_with_details(
            format!("Failed to decompress archive entry '{part_name}'"),
            err.to_string(),
        )
    })?;

    if buf.len() as u64 > MAX_UNCOMPRESSED_PART_BYTES {
        return Err(AppError::invalid_zip_with_details(
            format!("Archive entry '{part_name}' exceeds 64 MiB uncompressed limit"),
            "Aborted decompression to prevent zip-bomb memory exhaustion",
        ));
    }

    let text = String::from_utf8(buf).map_err(|err| {
        AppError::malformed_ooxml_with_details(
            format!("Archive entry '{part_name}' is not valid UTF-8"),
            err.to_string(),
        )
    })?;

    Ok(Some(text))
}
