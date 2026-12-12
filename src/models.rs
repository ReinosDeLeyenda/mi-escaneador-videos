use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct EstadisticasGraficos {
    pub uhd: usize,
    pub fhd: usize,
    pub hd: usize,
    pub otras_calidades: usize,
    #[serde(default)]
    pub sd576: usize,
    #[serde(default)]
    pub sd480: usize,
    #[serde(default)]
    pub sd_menos: usize,
    pub mkv: usize,
    pub mp4: usize,
    pub avi: usize,
    pub otros_formatos: usize,
    #[serde(default)]
    pub idiomas: BTreeMap<String, usize>,
    #[serde(default)]
    pub mono: usize,
    #[serde(default)]
    pub stereo: usize,
    #[serde(default)]
    pub surround_51: usize,
    #[serde(default)]
    pub otros_canales: usize,
    #[serde(default)]
    pub dos_uno: usize,
    #[serde(default)]
    pub siete_uno: usize,
    #[serde(default)]
    pub atmos: usize,
    #[serde(default)]
    pub dtsx: usize,
    #[serde(default)]
    pub inmersivo: usize,
    #[serde(default)]
    pub codecs: BTreeMap<String, usize>,
    #[serde(default)]
    pub subs_no: usize,
    #[serde(default)]
    pub subs_integrados: usize,
    #[serde(default)]
    pub subs_separados: usize,
    #[serde(default)]
    pub subs_quemados: usize,
}

impl EstadisticasGraficos {
    pub fn sumar(&mut self, otra: &EstadisticasGraficos) {
        self.uhd += otra.uhd;
        self.fhd += otra.fhd;
        self.hd += otra.hd;
        self.otras_calidades += otra.otras_calidades;
        self.sd576 += otra.sd576;
        self.sd480 += otra.sd480;
        self.sd_menos += otra.sd_menos;
        self.mkv += otra.mkv;
        self.mp4 += otra.mp4;
        self.avi += otra.avi;
        self.otros_formatos += otra.otros_formatos;
        self.mono += otra.mono;
        self.stereo += otra.stereo;
        self.surround_51 += otra.surround_51;
        self.otros_canales += otra.otros_canales;
        self.dos_uno += otra.dos_uno;
        self.siete_uno += otra.siete_uno;
        self.atmos += otra.atmos;
        self.dtsx += otra.dtsx;
        self.inmersivo += otra.inmersivo;
        self.subs_no += otra.subs_no;
        self.subs_integrados += otra.subs_integrados;
        self.subs_separados += otra.subs_separados;
        self.subs_quemados += otra.subs_quemados;
        for (codec, n) in &otra.codecs {
            *self.codecs.entry(codec.clone()).or_insert(0) += n;
        }
        for (lang, count) in &otra.idiomas {
            *self.idiomas.entry(lang.clone()).or_insert(0) += count;
        }
    }
}

#[derive(Clone, Default)]
pub struct VideoInfo {
    pub ruta: String,
    pub nombre: String,
    pub extension: String,
    pub resolucion: String,
    pub pixeles_totales: u64,
    pub tamano_mb: f64,
    pub ancho: u64,
    pub alto: u64,
    pub audios: String,
    pub canales: String,
    pub es_nuevo: bool,
    pub categoria: String,
    pub raiz_categoria: String,
    pub portada: String,
    pub sinopsis: String,
    pub vista_previa: String,
    pub codec: String,
    pub subtitulos: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ItemBuscadorGlobal {
    pub titulo: String,
    pub detalle: String,
    pub formato: String,
    pub calidad: String,
    #[serde(default)]
    pub audios: String,
    #[serde(default)]
    pub canales: String,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub subtitulos: String,
    pub tamano: String,
    pub ruta: String,
    #[serde(default)]
    pub episodios: Vec<ItemBuscadorGlobal>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ResumenDisco {
    pub id_disco: String,
    pub letra_limpia: String,
    pub etiqueta: String,
    pub archivo_html: String,
    pub total_videos: usize,
    pub tamano_total_mb: f64,
    pub stats: EstadisticasGraficos,
    #[serde(skip)]
    pub novedades: Vec<VideoInfo>,
    #[serde(skip)]
    pub es_primer_escaneo: bool,
    #[serde(default)]
    pub conectado: bool,
    #[serde(default)]
    pub fecha_escaneo: String,
    #[serde(default)]
    pub items_busqueda: Vec<ItemBuscadorGlobal>,
    #[serde(default)]
    pub es_peliculas: bool,
    #[serde(default)]
    pub total_musica: usize,
    #[serde(default)]
    pub total_documentos: usize,
}

#[derive(Clone)]
pub struct ObjetivoEscaneo {
    pub id_limpio: String,
    pub titulo: String,
    pub etiqueta: String,
    pub ruta: PathBuf,
    pub carpetas_excluidas: HashSet<PathBuf>,
    pub es_peliculas: bool,
    pub categorias: Vec<(PathBuf, String)>,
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

/// Categorias de carpeta para video: (clave interna, texto del desplegable)
pub const CATEGORIAS_VIDEO: &[(&str, &str)] = &[
    ("Series", "Series"),
    ("Peliculas", "Pel\u{ED}culas"),
    ("Multilogias", "Multilog\u{ED}as de pel\u{ED}culas"),
    ("Documentales", "Documentales"),
    ("Musica", "M\u{FA}sica"),
    ("Documentos", "Documentos / c\u{F3}mics"),
];

pub fn etiqueta_categoria(clave: &str) -> &'static str {
    match clave {
        "Peliculas" => "Pel\u{ED}culas",
        "Multilogias" => "Multilog\u{ED}as",
        "Documentales" => "Documentales",
        "Musica" => "M\u{FA}sica",
        "Documentos" => "Documentos / c\u{F3}mics",
        _ => "Series",
    }
}
