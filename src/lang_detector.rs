use std::collections::BTreeSet;

pub fn normalizar_codigo_idioma(codigo: &str) -> String {
    let limpio = codigo.trim().to_lowercase();
    if limpio.is_empty() || limpio == "und" {
        return "Sin idioma".to_string();
    }

    // Si trae etiquetas técnicas como "1.[SPA][640KBPS...]" o "2.AVI AUDIO #1"
    if let Some(deducido) = deducir_desde_titulo_pista(&limpio) {
        return deducido;
    }

    match limpio.as_str() {
        "spa" | "es" | "esp" | "cas" | "spanish" | "castellano" | "español" | "espanol" => {
            "ESP".to_string()
        }
        "lat" | "es-419" | "spa-419" | "latino" => "LAT".to_string(),
        "eng" | "en" | "en-us" | "en-gb" | "english" | "inglés" | "ingles" => "ENG".to_string(),
        "jpn" | "ja" | "jap" | "ja-jp" | "japanese" | "japonés" | "japones" => "JAP".to_string(),
        "eus" | "baq" | "eu" | "euskera" | "euskara" | "basque" | "vasco" => "EUS".to_string(),
        "cat" | "ca" | "catala" | "català" | "catalan" => "CAT".to_string(),
        "glg" | "gl" | "galego" | "gallego" => "GAL".to_string(),
        "fre" | "fra" | "fr" | "fr-fr" | "french" | "francés" | "frances" => "FRA".to_string(),
        "ger" | "deu" | "de" | "german" | "alemán" | "aleman" => "ALE".to_string(),
        "ita" | "it" | "it-it" | "italian" | "italiano" => "ITA".to_string(),
        "por" | "pt" | "pt-br" | "portuguese" | "portugués" | "portugues" => "POR".to_string(),
        "kor" | "ko" | "korean" | "coreano" => "COR".to_string(),
        "chi" | "zho" | "zh" | "chinese" | "chino" => "CHI".to_string(),
        "rus" | "ru" | "russian" | "ruso" => "RUS".to_string(),
        _ => "Sin idioma".to_string(),
    }
}

pub fn deducir_desde_titulo_pista(titulo_pista: &str) -> Option<String> {
    let lower = titulo_pista.trim().to_lowercase();
    if lower.is_empty() {
        return None;
    }

    // Extraer tokens limpios para detectar "[SPA]", "[ENG]", "[JPN]", etc. sin confundir "48,0KHZ" o "AC3"
    let tokens = extraer_tokens(&lower);

    if lower.contains("latino") || lower.contains("419") || tokens.iter().any(|t| t == "lat") {
        return Some("LAT".to_string());
    }
    if lower.contains("castellano")
        || lower.contains("español")
        || lower.contains("espanol")
        || lower.contains("spanish")
        || tokens.iter().any(|t| matches!(t.as_str(), "spa" | "esp" | "cas"))
    {
        return Some("ESP".to_string());
    }
    if lower.contains("english")
        || lower.contains("inglés")
        || lower.contains("ingles")
        || tokens.iter().any(|t| matches!(t.as_str(), "eng"))
    {
        return Some("ENG".to_string());
    }
    if lower.contains("japanese")
        || lower.contains("japonés")
        || lower.contains("japones")
        || tokens.iter().any(|t| matches!(t.as_str(), "jpn" | "jap"))
    {
        return Some("JAP".to_string());
    }
    if lower.contains("euskera")
        || lower.contains("euskara")
        || lower.contains("basque")
        || tokens.iter().any(|t| matches!(t.as_str(), "eus" | "eusk" | "baq"))
    {
        return Some("EUS".to_string());
    }
    if lower.contains("catal") || tokens.iter().any(|t| t == "cat") {
        return Some("CAT".to_string());
    }
    if lower.contains("galego") || lower.contains("gallego") || tokens.iter().any(|t| t == "gal" || t == "glg") {
        return Some("GAL".to_string());
    }
    if lower.contains("french")
        || lower.contains("francés")
        || lower.contains("frances")
        || tokens.iter().any(|t| matches!(t.as_str(), "fra" | "fre"))
    {
        return Some("FRA".to_string());
    }
    if lower.contains("german")
        || lower.contains("alemán")
        || lower.contains("aleman")
        || tokens.iter().any(|t| matches!(t.as_str(), "ger" | "deu"))
    {
        return Some("ALE".to_string());
    }
    if lower.contains("italian") || lower.contains("italiano") || tokens.iter().any(|t| t == "ita") {
        return Some("ITA".to_string());
    }
    if lower.contains("portugu") || tokens.iter().any(|t| t == "por") {
        return Some("POR".to_string());
    }
    if lower.contains("korean") || lower.contains("coreano") || tokens.iter().any(|t| t == "kor") {
        return Some("COR".to_string());
    }
    if lower.contains("chinese") || lower.contains("chino") || tokens.iter().any(|t| matches!(t.as_str(), "chi" | "zho")) {
        return Some("CHI".to_string());
    }
    if lower.contains("russian") || lower.contains("ruso") || tokens.iter().any(|t| t == "rus") {
        return Some("RUS".to_string());
    }
    None
}

fn extraer_tokens(texto: &str) -> Vec<String> {
    texto
        .to_lowercase()
        .split(|c: char| {
            !c.is_alphanumeric()
                && c != 'ñ'
                && c != 'á'
                && c != 'é'
                && c != 'í'
                && c != 'ó'
                && c != 'ú'
                && c != 'à'
                && c != 'ü'
        })
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

pub fn deducir_idiomas_por_ruta(
    ruta: &str,
    etiqueta_disco: &str,
    es_peliculas: bool,
    num_pistas_sin_idioma: usize,
) -> Option<String> {
    let ruta_sin_raiz = if ruta.len() > 3 && ruta.as_bytes()[1] == b':' {
        let resto = &ruta[3..];
        if let Some(pos) = resto.find('\\') {
            if pos <= 2 {
                &resto[pos + 1..]
            } else {
                resto
            }
        } else {
            resto
        }
    } else {
        ruta
    };

    let lower = ruta_sin_raiz.to_lowercase();

    // Limpiar etiquetas de subtítulos (ej. "sub-spa", "sub.esp", "sub_castellano", "subspanish")
    // para que no se confundan con pistas de audio
    let palabras_raw = extraer_tokens(&lower);
    let mut tokens: Vec<String> = Vec::with_capacity(palabras_raw.len());
    let mut saltar_siguiente = false;

    for t in palabras_raw {
        if saltar_siguiente {
            saltar_siguiente = false;
            continue;
        }
        if t == "sub" || t == "subs" || t == "subt" || t == "subtitulo" || t == "subtitulos" || t == "subtítulo" || t == "subtítulos" {
            saltar_siguiente = true;
            continue;
        }
        if t.starts_with("sub") && t.len() > 3 {
            let resto_sub = &t[3..];
            if matches!(
                resto_sub,
                "spa" | "esp" | "spanish" | "castellano" | "cast" | "español" | "espanol"

                    | "eng" | "english" | "ingles" | "inglés"
                    | "eus" | "eusk" | "euskera" | "cat" | "catala" | "gal" | "galego"
                    | "lat" | "latino" | "fra" | "fre" | "french" | "ger" | "deu" | "ita"
            ) {
                continue;
            }
        }
        tokens.push(t);
    }

    let mut detectados: BTreeSet<&'static str> = BTreeSet::new();

    let etiq_lower = etiqueta_disco.to_lowercase();
    if etiq_lower.contains("euskera") || etiq_lower.contains("euskara") {
        detectados.insert("EUS");
    }

    let mut es_dual = false;
    let mut es_triaudio = false;

    for t in &tokens {
        match t.as_str() {
            "spanish" | "castellano" | "cast" | "español" | "espanol" | "esp" | "spa" => {
                detectados.insert("ESP");
            }
            "latino" | "lat" => {
                detectados.insert("LAT");
            }
            "english" | "ingles" | "inglés" | "eng" => {
                detectados.insert("ENG");
            }
            "euskera" | "euskara" | "eusk" | "eus" | "basque" | "vasco" => {
                detectados.insert("EUS");
            }
            "catala" | "català" | "catalan" | "cat" => {
                detectados.insert("CAT");
            }
            "galego" | "gallego" | "gal" => {
                detectados.insert("GAL");
            }
            "japanese" | "japones" | "japonés" | "jap" | "jpn" => {
                detectados.insert("JAP");
            }
            "french" | "frances" | "francés" | "fra" | "fre" => {
                detectados.insert("FRA");
            }
            "german" | "aleman" | "alemán" | "ger" | "deu" => {
                detectados.insert("ALE");
            }
            "italian" | "italiano" | "ita" => {
                detectados.insert("ITA");
            }
            "korean" | "coreano" | "kor" => {
                detectados.insert("COR");
            }
            "chinese" | "chino" | "chi" => {
                detectados.insert("CHI");
            }
            "russian" | "ruso" | "rus" => {
                detectados.insert("RUS");
            }
            "portuguese" | "portugues" | "portugués" | "por" => {
                detectados.insert("POR");
            }
            "dual" | "multi" => {
                es_dual = true;
            }
            "triaudio" => {
                es_triaudio = true;
            }
            _ => {}
        }
    }

    if es_triaudio || lower.contains("tri-audio") || lower.contains("tri audio") {
        detectados.insert("ESP");
        detectados.insert("LAT");
        detectados.insert("JAP");
    } else if es_dual {
        detectados.insert("ESP");
        if detectados.len() == 1 && num_pistas_sin_idioma >= 2 {
            let es_anime = lower.contains("anime")
                || tokens.iter().any(|t| {
                    matches!(
                        t.as_str(),
                        "ova" | "ovas" | "no" | "wa" | "wo" | "shoujo" | "isekai" | "mahou"
                    )
                });
            if es_anime {
                detectados.insert("JAP");
            } else {
                detectados.insert("ENG");
            }
        }
    }

    if !detectados.is_empty() {
        return Some(detectados.into_iter().collect::<Vec<_>>().join(" / "));
    }
    let palabras_eus = [
        "eta", "abenturak", "erregea", "bikingoa", "legioa", "txiki", "handia", "mundua",
        "ehiztaria", "gaueko", "mutikotan", "lasterketa", "ilargia", "hotela", "maltzurren",
        "hergerena", "helmuga", "iruzurtiak",
    ];
    if tokens.iter().any(|t| {
        palabras_eus.contains(&t.as_str())
            || (t.len() >= 7
                && (t.ends_with("sauroak")
                    || t.ends_with("doiak")
                    || t.ends_with("tiak")
                    || t.ends_with("koak")))
    }) {
        return Some("EUS".to_string());
    }

    if es_peliculas && !lower.contains("\\screener\\") {
        return Some("ESP".to_string());
    }

    let rippers_esp = [
        "animealma", "elpiratadvd", "tusdivx", "zeratul", "exploradoresp2p", "nocturniap2p",
        "hispashare", "emulesonic", "grupots", "totsrucs", "pctmix", "pctfenix", "pctreload",
        "elitetorrent", "descargas2020", "mataromorir", "filibusteros", "cineclubclasico",
        "tiosinnombre", "charlytongf",
    ];
    let palabras_esp = [
        "el", "la", "los", "las", "lo", "del", "de", "en", "al", "un", "una", "unos", "unas",
        "y", "por", "para", "con", "sin", "sobre", "entre", "hasta", "desde", "contra", "que",
        "hay", "arriba", "abajo", "parte", "todo", "todos", "toda", "todas", "algo", "nada",
        "siempre", "nunca", "donde", "cuando", "como", "quien", "episodio", "capitulo",
        "capítulo", "temporada", "documental", "documentales", "aventuras", "sangre", "agencia",
        "museo", "inspector", "desafío", "desafio", "límite", "limite", "muerte", "amor",
        "guerra", "mundo", "noche", "día", "dia", "casa", "hombre", "mujer", "niño", "niña",
        "rey", "reina", "feliz", "boda", "explosion", "explosión", "submarina", "transmutante",
        "plataformas", "flotantes", "venganza", "misterio", "secreto", "peligro", "regreso",
        "rescate", "destino", "ataque", "batalla", "historia", "leyenda", "tesoro", "isla",
        "ciudad", "planeta", "espacio", "tierra", "fuego", "agua", "cielo", "infierno", "sombra",
        "luz", "oro", "plata", "hierro", "acero", "corazón", "corazon", "alma", "viaje",
        "misión", "mision", "operación", "operacion", "proyecto", "poder", "fuerza", "tiempo",
        "vida", "fin", "nuevo", "nueva", "viejo", "vieja", "gran", "grande", "pequeño",
        "pequeña", "último", "ultimo", "primero", "primer", "segundo", "tercero", "perdido",
        "perdida", "oculto", "oculta", "maldito", "maldita", "oscuro", "oscura", "blanco",
        "blanca", "negro", "negra", "rojo", "roja", "azul", "verde", "dorado", "salvaje",
        "eterno", "megaestructuras", "megapuentes", "deseos",
    ];
    let sufijos_esp = [
        "cion", "ción", "sion", "sión", "miento", "mente", "anza", "encia", "ancia", "ible",
        "able",
    ];

    let tiene_tildes_esp = lower.contains('ñ')
        || lower.contains('á')
        || lower.contains('é')
        || lower.contains('í')
        || lower.contains('ó')
        || lower.contains('ú')
        || lower.contains('¿')
        || lower.contains('¡')
        || lower.contains("ã¡")
        || lower.contains("ã©")
        || lower.contains("ã­")
        || lower.contains("ã³")
        || lower.contains("ãº")
        || lower.contains("ã±");

    if tiene_tildes_esp
        || rippers_esp.iter().any(|r| lower.contains(r))
        || tokens.iter().any(|t| {
            palabras_esp.contains(&t.as_str())
                || (t.len() >= 6 && sufijos_esp.iter().any(|suf| t.ends_with(suf)))
        })
    {
        return Some("ESP".to_string());
    }

    let palabras_jap = [
        "no", "wa", "wo", "ni", "ga", "na", "to", "ka", "mo", "ya", "yo", "kara", "made", "hen",
        "shoujo", "isekai", "mahou", "yuusha", "maou", "sekai", "sensei", "densetsu", "monogatari",
        "gakuen", "kyoukai", "senki", "tensei", "kizoku", "akuyaku", "reijou", "shoukanshi",
        "boukensha", "rurouni", "kenshin", "zenki", "godannar", "gundam", "macross", "gintama",
        "inuyasha", "ranma", "slayers", "evangelion", "urusei", "yatsura", "sailor", "seiya",
        "hokuto", "fushigi", "yuugi", "escaflowne", "cowboy", "bebop", "trigun", "hellsing",
        "berserk", "claymore", "bleach", "naruto", "touken", "ranbu", "beelzebub", "tatakau",
        "shisho", "jiating", "reborn", "bullbuster", "shin", "chou", "dai", "kyou", "ryuu",
        "kami", "akuma", "tenshi", "uchuu", "senkan", "yamato", "kunoichi", "kawaii", "hime",
        "sama", "kun", "chan", "san", "keroro", "saiyuuki", "diabolik", "munou", "nana",
        "hazurewaku", "shirohiyo", "edomae", "denki", "mokuroku", "kochikame", "toriko",
        "blazblue", "norn9", "ragna", "aparida", "tasuuketsu", "shouwa", "genroku", "rakugo",
        "shinjuu", "bucchigire", "yuri", "kuma", "arashi", "aquarion", "fansub", "soanime",
        "ninjinanime", "rayzero", "ktf", "marthanimex",
    ];
    let sufijos_jap = [
        "jutsushi", "tsukai", "goroshi", "musume", "senshi", "ouji", "kishi",
    ];

    let nombre_archivo = ruta_sin_raiz.rsplit('\\').next().unwrap_or("");
    let empieza_con_fansub = nombre_archivo.starts_with('[') && nombre_archivo.contains(']');

    if empieza_con_fansub
        || lower.contains("multiple subtitle")
        || lower.contains("japan-paw")
        || tokens.iter().any(|t| {
            palabras_jap.contains(&t.as_str())
                || (t.len() >= 7 && sufijos_jap.iter().any(|suf| t.ends_with(suf)))
        })
    {
        return Some("JAP".to_string());
    }

    let palabras_eng = [
        "the", "of", "and", "for", "with", "from", "into", "over", "under", "after", "before",
        "take", "make", "get", "go", "come", "back", "out", "up", "down", "off", "away", "home",
        "day", "way", "life", "game", "fire", "ice", "sky", "red", "blue", "black", "white",
        "bear", "punishment", "blood", "shadow", "dark", "night", "world", "war", "star", "stars",
        "super", "captain", "man", "men", "woman", "girl", "boy", "king", "queen", "prince",
        "princess", "knight", "dragon", "magic", "hunter", "ghost", "space", "battle", "force",
        "power", "time", "love", "death", "dead", "last", "first", "new", "old", "big", "little",
        "gear", "creators", "project", "wildcats", "beast", "wars", "cybertron", "victory",
        "silver", "quest", "puppet", "master", "angel", "beats", "alter", "memory", "strike",
        "witches", "suspect",
    ];
    if tokens.iter().any(|t| palabras_eng.contains(&t.as_str())) {
        return Some("ENG".to_string());
    }

    None
}
