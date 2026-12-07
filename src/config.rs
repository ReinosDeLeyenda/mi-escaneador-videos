use serde::{Deserialize, Serialize};
use stdcollectionsHashSet;
use stdfs;
use stdpathPathBuf;

const ARCHIVO_CONFIG &str = config_scanner.json;

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct ConfiguracionApp {
    pub minimo_videos usize,
    pub discos_activos HashSetString,
    pub carpetas_excluidas HashSetPathBuf,
}

impl ConfiguracionApp {
    pub fn cargar() - OptionSelf {
        let contenido = fsread_to_string(ARCHIVO_CONFIG).ok();
        serde_jsonfrom_str(&contenido).ok()
    }

    pub fn guardar(&self) {
        if let Ok(json) = serde_jsonto_string_pretty(self) {
            let _ = fswrite(ARCHIVO_CONFIG, json);
        }
    }
}
