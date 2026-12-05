//! Acceso a archivos según la plataforma.
//!
//! - Escritorio: diálogos nativos (rfd) y el sistema de archivos.
//! - Web: descarga mediante un Blob; para abrir se usa la ventana de JSON.

/// Resultado de guardar: la ruta elegida (en escritorio) o el nombre descargado (en web).
pub type SaveResult = Result<Option<String>, String>;

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::SaveResult;
    use std::path::PathBuf;

    pub fn save_text(
        suggested: &str,
        filter: &str,
        ext: &str,
        content: &str,
        known_path: Option<&str>,
    ) -> SaveResult {
        let path: Option<PathBuf> = match known_path {
            Some(p) => Some(PathBuf::from(p)),
            None => rfd::FileDialog::new()
                .set_file_name(suggested)
                .add_filter(filter, &[ext])
                .save_file(),
        };
        match path {
            Some(path) => {
                std::fs::write(&path, content).map_err(|e| e.to_string())?;
                Ok(Some(path.display().to_string()))
            }
            None => Ok(None),
        }
    }

    /// Abre un archivo de texto. Devuelve (ruta, contenido).
    pub fn open_text(filter: &str, ext: &str) -> Result<Option<(String, String)>, String> {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(filter, &[ext])
            .pick_file()
        else {
            return Ok(None);
        };
        let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        Ok(Some((path.display().to_string(), content)))
    }

    pub const CAN_OPEN_FILES: bool = true;
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::SaveResult;
    use eframe::wasm_bindgen::{JsCast as _, JsValue};

    fn js_err(e: JsValue) -> String {
        format!("{e:?}")
    }

    pub fn save_text(
        suggested: &str,
        _filter: &str,
        ext: &str,
        content: &str,
        _known_path: Option<&str>,
    ) -> SaveResult {
        let mime = match ext {
            "svg" => "image/svg+xml",
            "json" => "application/json",
            _ => "text/plain",
        };
        let parts = js_sys::Array::new();
        parts.push(&JsValue::from_str(content));
        let options = web_sys::BlobPropertyBag::new();
        options.set_type(mime);
        let blob =
            web_sys::Blob::new_with_str_sequence_and_options(&parts, &options).map_err(js_err)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(js_err)?;

        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or("sin documento")?;
        let anchor: web_sys::HtmlAnchorElement = document
            .create_element("a")
            .map_err(js_err)?
            .dyn_into()
            .map_err(|_| "no se pudo crear el enlace".to_owned())?;
        anchor.set_href(&url);
        anchor.set_download(suggested);
        anchor.click();
        web_sys::Url::revoke_object_url(&url).map_err(js_err)?;
        Ok(Some(suggested.to_owned()))
    }

    pub fn open_text(_filter: &str, _ext: &str) -> Result<Option<(String, String)>, String> {
        Ok(None)
    }

    pub const CAN_OPEN_FILES: bool = false;
}

pub use imp::{open_text, save_text, CAN_OPEN_FILES};
