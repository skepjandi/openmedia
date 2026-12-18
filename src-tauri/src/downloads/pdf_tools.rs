use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

use lopdf::{Dictionary, Document, Object, ObjectId};
use tauri::State;
use uuid::Uuid;

use super::{
    manager::Manager,
    naming::{sanitize_component, unique_path},
};
use crate::error::{Error, Result};

const MAX_PDF_BYTES: u64 = 64 << 20;
const MAX_OUTPUT_BYTES: usize = 128 << 20;
const MAX_MERGE_INPUT_BYTES: u64 = 128 << 20;
const MAX_PAGES: usize = 200;
const MAX_MERGE_FILES: usize = 10;

#[tauri::command]
pub async fn downloads_pdf_merge(
    manager: State<'_, Manager>,
    ids: Vec<Uuid>,
) -> Result<Vec<String>> {
    let manager = manager.inner().clone();
    tokio::task::spawn_blocking(move || merge(&manager, ids))
        .await
        .map_err(|_| Error::Download("PDF merge failed".to_owned()))?
}

#[tauri::command]
pub async fn downloads_pdf_extract(
    manager: State<'_, Manager>,
    id: Uuid,
    pages: Vec<u32>,
) -> Result<String> {
    let manager = manager.inner().clone();
    tokio::task::spawn_blocking(move || extract(&manager, id, pages))
        .await
        .map_err(|_| Error::Download("PDF page extraction failed".to_owned()))?
}

#[tauri::command]
pub async fn downloads_pdf_split(manager: State<'_, Manager>, id: Uuid) -> Result<Vec<String>> {
    let manager = manager.inner().clone();
    tokio::task::spawn_blocking(move || split(&manager, id))
        .await
        .map_err(|_| Error::Download("PDF split failed".to_owned()))?
}

fn read_pdf(manager: &Manager, id: Uuid) -> Result<(PathBuf, Document)> {
    let path = manager
        .finished_path(id)
        .filter(|path| path.exists())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
        })
        .ok_or_else(|| Error::Download("choose a finished PDF download".to_owned()))?;
    let size = fs::metadata(&path)?.len();
    if size > MAX_PDF_BYTES {
        return Err(Error::Download(
            "PDFs must be no larger than 64 MiB".to_owned(),
        ));
    }
    let bytes = fs::read(&path)?;
    if bytes.len() as u64 > MAX_PDF_BYTES || !bytes.starts_with(b"%PDF-") {
        return Err(Error::Download(
            "this file is not a supported PDF".to_owned(),
        ));
    }
    let document = Document::load_mem(&bytes)
        .map_err(|_| Error::Download("this PDF could not be read".to_owned()))?;
    if document.is_encrypted() {
        return Err(Error::Download("encrypted PDFs are unsupported".to_owned()));
    }
    let count = document.get_pages().len();
    if count == 0 || count > MAX_PAGES {
        return Err(Error::Download(
            "PDFs must contain between 1 and 200 pages".to_owned(),
        ));
    }
    Ok((path, document))
pub fn extract_text(manager: &Manager, id: Uuid) -> Result<(String, usize)> {
    let (_, document) = read_pdf(manager, id)?;
    let pages = document.get_pages();
    let page_numbers: Vec<u32> = pages.keys().copied().collect();
    let text = document
        .extract_text_with_limit(&page_numbers, 1 << 20)
        .map_err(|_| Error::Download("PDF text could not be extracted".to_owned()))?;
    Ok((text, pages.len()))
}

fn append_document(merged: &mut Document, mut source: Document) -> Result<()> {
    let target_pages = pages_root(merged)?;
    source.renumber_objects_with(merged.max_id.saturating_add(1));
    let source_pages = pages_root(&source)?;
    let source_count = source
        .get_dictionary(source_pages)
        .and_then(|dictionary| dictionary.get(b"Count"))
        .and_then(Object::as_i64)
        .map_err(|_| Error::Download("this PDF has an invalid page count".to_owned()))?;
    let source_max_id = source.max_id;
    merged.objects.extend(source.objects);
    merged.max_id = source_max_id;
    merged
        .get_dictionary_mut(source_pages)
        .map_err(|_| Error::Download("this PDF has an invalid page tree".to_owned()))?
        .set("Parent", Object::Reference(target_pages));
    let target = merged
        .get_dictionary_mut(target_pages)
        .map_err(|_| Error::Download("this PDF has an invalid page tree".to_owned()))?;
    let target_count = target
        .get(b"Count")
        .and_then(Object::as_i64)
        .map_err(|_| Error::Download("this PDF has an invalid page count".to_owned()))?;
    target.set("Count", target_count + source_count);
    target
        .get_mut(b"Kids")
        .and_then(Object::as_array_mut)
        .map_err(|_| Error::Download("this PDF has an invalid page tree".to_owned()))?
        .push(Object::Reference(source_pages));
    Ok(())
}

fn merge(manager: &Manager, ids: Vec<Uuid>) -> Result<Vec<String>> {
    if !(2..=MAX_MERGE_FILES).contains(&ids.len()) || has_duplicates(&ids) {
        return Err(Error::Download(
            "choose 2 to 10 different finished PDFs".to_owned(),
        ));
    }
    let (first_path, mut merged) = read_pdf(manager, ids[0])?;
    let mut total_pages = merged.get_pages().len();
    let mut total_input_bytes = fs::metadata(&first_path)?.len();
    for id in ids.into_iter().skip(1) {
        let path = manager
            .finished_path(id)
            .filter(|path| path.exists())
            .ok_or_else(|| Error::Download("choose a finished PDF download".to_owned()))?;
        total_input_bytes = total_input_bytes.saturating_add(fs::metadata(&path)?.len());
        if total_input_bytes > MAX_MERGE_INPUT_BYTES {
            return Err(Error::Download(
                "combined PDFs may not exceed 128 MiB".to_owned(),
            ));
        }
        let (_, source) = read_pdf(manager, id)?;
        total_pages += source.get_pages().len();
        if total_pages > MAX_PAGES {
            return Err(Error::Download(
                "combined PDFs may contain at most 200 pages".to_owned(),
            ));
        }
        append_document(&mut merged, source)?;
    }
    merged.renumber_objects();
    let bytes = serialize(merged)?;
    let name = output_name(&first_path, "merged.pdf");
    Ok(vec![write_output(manager, &name, &bytes)?])
}

fn extract(manager: &Manager, id: Uuid, pages: Vec<u32>) -> Result<String> {
    if pages.is_empty() || pages.len() > MAX_PAGES || has_duplicates(&pages) {
        return Err(Error::Download(
            "choose 1 to 200 unique page numbers".to_owned(),
        ));
    }
    let (path, mut document) = read_pdf(manager, id)?;
    let page_map = document.get_pages();
    if pages.iter().any(|page| !page_map.contains_key(page)) {
        return Err(Error::Download(
            "one or more page numbers are outside this PDF".to_owned(),
        ));
    }
    let root_id = pages_root(&document)?;
    let mut selected = Vec::with_capacity(pages.len());
    for page in &pages {
        let page_id = page_map[page];
        let mut dictionary = materialize_page(&document, page_id)
            .map_err(|_| Error::Download("this PDF has an invalid page tree".to_owned()))?;
        dictionary.set("Parent", Object::Reference(root_id));
        document
            .objects
            .insert(page_id, Object::Dictionary(dictionary));
        selected.push(Object::Reference(page_id));
    }
    let root = document
        .get_dictionary_mut(root_id)
        .map_err(|_| Error::Download("this PDF has an invalid page tree".to_owned()))?;
    root.set("Kids", Object::Array(selected));
    root.set("Count", pages.len() as i64);
    document.prune_objects();
    document.renumber_objects();
    let bytes = serialize(document)?;
    let name = output_name(&path, "pages.pdf");
    write_output(manager, &name, &bytes)
}

fn split(manager: &Manager, id: Uuid) -> Result<Vec<String>> {
    let (path, document) = read_pdf(manager, id)?;
    let page_map = document.get_pages();
    let mut outputs = Vec::with_capacity(page_map.len());
    let mut total_output_bytes = 0u64;
    for page in page_map.keys() {
        let mut single = document.clone();
        let root_id = pages_root(&single)?;
        let page_id = page_map[page];
        let mut dictionary = materialize_page(&single, page_id)
            .map_err(|_| Error::Download("this PDF has an invalid page tree".to_owned()))?;
        dictionary.set("Parent", Object::Reference(root_id));
        single
            .objects
            .insert(page_id, Object::Dictionary(dictionary));
        let root = single
            .get_dictionary_mut(root_id)
            .map_err(|_| Error::Download("this PDF has an invalid page tree".to_owned()))?;
        root.set("Kids", vec![Object::Reference(page_id)]);
        root.set("Count", 1);
        single.prune_objects();
        single.renumber_objects();
        let bytes = serialize(single)?;
        total_output_bytes += bytes.len() as u64;
        if total_output_bytes > MAX_OUTPUT_BYTES as u64 {
            for output in &outputs {
                let _ = fs::remove_file(manager.output_root().join(output));
            }
            return Err(Error::Download(
                "split output may not exceed 128 MiB in total".to_owned(),
            ));
        }
        let name = output_name(&path, &format!("page-{page:03}.pdf"));
        match write_output(manager, &name, &bytes) {
            Ok(name) => outputs.push(name),
            Err(error) => {
                for output in &outputs {
                    let _ = fs::remove_file(manager.output_root().join(output));
                }
                return Err(error);
            }
        }
    }
    Ok(outputs)
}

fn serialize(mut document: Document) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    document
        .save_to(&mut bytes)
        .map_err(|_| Error::Download("PDF output could not be encoded".to_owned()))?;
    if bytes.len() > MAX_OUTPUT_BYTES {
        return Err(Error::Download("PDF output exceeds 128 MiB".to_owned()));
    }
    Ok(bytes)
}

fn write_output(manager: &Manager, name: &str, bytes: &[u8]) -> Result<String> {
    let root = manager.output_root();
    fs::create_dir_all(&root)?;
    let safe_name = sanitize_component(name);
    let parts = [safe_name];
    for _ in 0..10_000 {
        let path = unique_path(&root, &parts, Path::exists);
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        };
        if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
            let _ = fs::remove_file(&path);
            return Err(error.into());
        }
        return Ok(path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("output.pdf")
            .to_owned());
    }
    Err(Error::Download(
        "could not choose a new PDF filename".to_owned(),
    ))
}

fn output_name(source: &Path, suffix: &str) -> String {
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("document");
    format!("{stem} - {suffix}")
}

fn pages_root(document: &Document) -> Result<ObjectId> {
    document
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .and_then(|catalog| document.get_dictionary(catalog))
        .and_then(|catalog| catalog.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(|_| Error::Download("this PDF has an invalid page tree".to_owned()))
}

fn materialize_page(document: &Document, page_id: ObjectId) -> lopdf::Result<Dictionary> {
    let mut page = document.get_dictionary(page_id)?.clone();
    let media_box = inherited_attribute(document, page_id, b"MediaBox")?
        .ok_or_else(|| lopdf::Error::DictKey("MediaBox".to_owned()))?;
    let crop_box =
        inherited_attribute(document, page_id, b"CropBox")?.unwrap_or_else(|| media_box.clone());
    let resources = inherited_attribute(document, page_id, b"Resources")?
        .unwrap_or_else(|| Object::Dictionary(Dictionary::new()));
    let rotation = inherited_attribute(document, page_id, b"Rotate")?.unwrap_or(Object::Integer(0));
    page.set("MediaBox", media_box);
    page.set("CropBox", crop_box);
    page.set("Resources", resources);
    page.set("Rotate", rotation);
    Ok(page)
}

fn inherited_attribute(
    document: &Document,
    page_id: ObjectId,
    key: &[u8],
) -> lopdf::Result<Option<Object>> {
    let mut current = page_id;
    for _ in 0..MAX_PAGES + 1 {
        let dictionary = document.get_dictionary(current)?;
        if let Ok(value) = dictionary.get(key) {
            return Ok(Some(value.clone()));
        }
        match dictionary.get(b"Parent") {
            Ok(Object::Reference(parent)) => current = *parent,
            _ => return Ok(None),
        }
    }
    Err(lopdf::Error::ReferenceCycle(current))
}

fn has_duplicates<T: Copy + Eq + std::hash::Hash>(values: &[T]) -> bool {
    let mut seen = std::collections::HashSet::with_capacity(values.len());
    values.iter().any(|value| !seen.insert(*value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;

    fn fixture(pages: u32) -> Vec<u8> {
        let mut document = Document::with_version("1.5");
        let pages_id = document.new_object_id();
        let page_ids: Vec<_> = (0..pages)
            .map(|_| {
                document.add_object(lopdf::dictionary! {
                    "Type" => "Page",
                    "Parent" => pages_id,
                    "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
                })
            })
            .collect();
        document.objects.insert(
            pages_id,
            Object::Dictionary(lopdf::dictionary! {
                "Type" => "Pages",
                "Kids" => page_ids.iter().copied().map(Object::Reference).collect::<Vec<_>>(),
                "Count" => pages as i64,
            }),
        );
        let catalog =
            document.add_object(lopdf::dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        document.trailer.set("Root", catalog);
        serialize(document).expect("generated PDF serializes")
    }

    #[test]
    fn extraction_keeps_only_requested_pages_in_requested_order() {
        let mut document = Document::load_mem(&fixture(3)).expect("fixture parses");
        let pages = document.get_pages();
        let root = pages_root(&document).expect("page root");
        let ids = [pages[&3], pages[&1]];
        for id in ids {
            let mut page = materialize_page(&document, id).expect("page attributes");
            page.set("Parent", Object::Reference(root));
            document.objects.insert(id, Object::Dictionary(page));
        }
        document.get_dictionary_mut(root).expect("page root").set(
            "Kids",
            ids.into_iter().map(Object::Reference).collect::<Vec<_>>(),
        );
        document
            .get_dictionary_mut(root)
            .expect("page root")
            .set("Count", 2);
        let output = serialize(document).expect("output serializes");
        let parsed = Document::load_mem(&output).expect("output parses");
        assert_eq!(parsed.get_pages().len(), 2);
        let parsed_root = pages_root(&parsed).expect("parsed root");
        let parsed_page = parsed.get_dictionary(parsed.get_pages()[&1]).expect("page");
        assert_eq!(
            parsed_page.get(b"Parent").expect("page parent"),
            &Object::Reference(parsed_root)
        );
    }

    #[test]
    fn merge_supports_three_documents_without_object_id_collisions() {
        let mut merged = Document::load_mem(&fixture(1)).expect("first fixture");
        for pages in [2, 3] {
            let source = Document::load_mem(&fixture(pages)).expect("source fixture");
            append_document(&mut merged, source).expect("append source");
        }
        let parsed = Document::load_mem(&serialize(merged).expect("merged output"))
            .expect("merged PDF parses");
        assert_eq!(parsed.get_pages().len(), 6);
    }
}
