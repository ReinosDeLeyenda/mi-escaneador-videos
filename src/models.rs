use std::collections::HashSet;
use std::path::PathBuf;

pub struct VideoInfo {
    pub ruta: String,
    pub nombre: String,
    pub extension: String,
    pub resolucion: String,
    pub pixeles_totales: u64,
    pub tamano_mb: f64,
}

#[derive(Clone)]
pub struct ResumenDisco {
    pub letra_limpia: String,
    pub etiqueta: String,
    pub archivo_html: String,
    pub total_videos: usize,
    pub tamano_total_mb: f64,
}

#[derive(Clone)]
pub struct ObjetivoEscaneo {
    pub id_limpio: String,
    pub titulo: String,
    pub etiqueta: String,
    pub ruta: PathBuf,
    pub carpetas_excluidas: HashSet<PathBuf>,
}

#[derive(Clone)]
pub struct ProgresoObjetivo {
    pub titulo: String,
    pub estado: String,
    pub actual: usize,
    pub total: usize,
    pub terminado: bool,
}

pub struct EstadoCompartido {
    pub en_ejecucion: bool,
    pub progresos: Vec<ProgresoObjetivo>,
    pub mensaje_final: Option<String>,
    pub indice_generado: bool,
}
