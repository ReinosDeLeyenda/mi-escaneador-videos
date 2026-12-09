pub mod disco_page;
pub mod grouper;
pub mod index_page;
pub mod widgets;

pub use disco_page::generar_html_disco;
pub use index_page::generar_indice;

use std::fs;
use std::path::PathBuf;

/// Carpeta con todo lo que se sube al servidor (separada del binario y de la configuracion)
pub const DIR_WEB: &str = "web";

pub fn ruta_web(nombre: &str) -> PathBuf {
    let _ = fs::create_dir_all(DIR_WEB);
    PathBuf::from(DIR_WEB).join(nombre)
}
