pub fn ejecutar_escaneo(
    objetivos: Vec<ObjetivoEscaneo>,
    minimo_videos: usize,
    estado: Arc<Mutex<EstadoCompartido>>,
    ctx: egui::Context,
) {
    let archivo_indice = "index_videos.html";
    let mut historial = crate::config::cargar_historial_discos();

    // Marcar todos los del historial como desconectados antes de empezar
    for item in historial.values_mut() {
        item.conectado = false;
        item.novedades.clear();
        item.es_primer_escaneo = false;
    }

    let mut cache = CacheVideos::cargar();
    let cache_estaba_vacia = cache.entradas.is_empty();
    let mut hubo_nuevos_en_cache = false;
    let mut algun_escaneo_exitoso = false;

    for (idx, obj) in objetivos.iter().enumerate() {
        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].estado = "Buscando archivos de vídeo...".to_string();
        }
        ctx.request_repaint();

        let mut rutas_videos: Vec<PathBuf> = Vec::new();
        let walker = WalkDir::new(&obj.ruta)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| debe_entrar_en_carpeta(e, &obj.carpetas_excluidas));

        for entry in walker.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_file() && es_video_valido(path) {
                rutas_videos.push(path.to_path_buf());
                if rutas_videos.len() % 50 == 0 {
                    let mut st = estado.lock().unwrap();
                    st.progresos[idx].estado =
                        format!("Buscando... ({} encontrados)", rutas_videos.len());
                    ctx.request_repaint();
                }
            }
        }

        if rutas_videos.len() < minimo_videos {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].estado = format!(
                "Omitido ({} vídeos encontrados, mínimo: {})",
                rutas_videos.len(),
                minimo_videos
            );
            st.progresos[idx].terminado = true;
            ctx.request_repaint();
            continue;
        }

        let total = rutas_videos.len();
        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].total = total;
            st.progresos[idx].estado = "Comprobando caché y analizando nuevos...".to_string();
        }
        ctx.request_repaint();

        let contador = AtomicUsize::new(0);
        let desde_cache = AtomicUsize::new(0);
        let nuevas_entradas: Mutex<Vec<(String, EntradaCache)>> = Mutex::new(Vec::new());

        let videos_encontrados: Vec<VideoInfo> = rutas_videos
            .par_iter()
            .map(|path| {
                let nombre = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let extension = path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let ruta = path.to_string_lossy().to_string();
                let (tamano_bytes, modificado_seg) = CacheVideos::obtener_metadatos_archivo(path);
                let tamano_mb = tamano_bytes as f64 / (1024.0 * 1024.0);

                let datos_video = if let Some(entry) = cache.entradas.get(&ruta) {
                    if entry.tamano_bytes == tamano_bytes && entry.modificado_seg == modificado_seg
                    {
                        desde_cache.fetch_add(1, Ordering::Relaxed);
                        Some((
                            entry.resolucion.clone(),
                            entry.pixeles_totales,
                            entry.ancho,
                            entry.alto,
                        ))
                    } else {
                        None
                    }
                } else {
                    None
                };

                let (resolucion, pixeles_totales, ancho, alto, es_nuevo) = match datos_video {
                    Some(cached) => (cached.0, cached.1, cached.2, cached.3, false),
                    None => {
                        let analizado = obtener_resolucion(path);
                        if analizado.2 > 0 && analizado.3 > 0 {
                            nuevas_entradas.lock().unwrap().push((
                                ruta.clone(),
                                EntradaCache {
                                    tamano_bytes,
                                    modificado_seg,
                                    resolucion: analizado.0.clone(),
                                    pixeles_totales: analizado.1,
                                    ancho: analizado.2,
                                    alto: analizado.3,
                                },
                            ));
                        }
                        (analizado.0, analizado.1, analizado.2, analizado.3, true)
                    }
                };

                let procesados = contador.fetch_add(1, Ordering::Relaxed) + 1;
                if procesados % 20 == 0 || procesados == total {
                    let mut st = estado.lock().unwrap();
                    st.progresos[idx].actual = procesados;
                    st.progresos[idx].estado = format!("Procesando: {}", nombre);
                    ctx.request_repaint();
                }

                VideoInfo {
                    ruta,
                    nombre,
                    extension,
                    resolucion,
                    pixeles_totales,
                    tamano_mb,
                    ancho,
                    alto,
                    es_nuevo,
                }
            })
            .collect();

        let lista_nuevos = nuevas_entradas.into_inner().unwrap();
        let num_nuevos = lista_nuevos.len();
        if num_nuevos > 0 {
            hubo_nuevos_en_cache = true;
            for (k, v) in lista_nuevos {
                cache.entradas.insert(k, v);
            }
        }

        let num_cacheados = desde_cache.load(Ordering::Relaxed);
        let tamano_total_mb: f64 = videos_encontrados.iter().map(|v| v.tamano_mb).sum();
        let stats = calcular_estadisticas(&videos_encontrados);
        let archivo_html = format!("reporte_{}.html", obj.id_limpio);

        let novedades: Vec<VideoInfo> = if cache_estaba_vacia {
            Vec::new()
        } else {
            videos_encontrados
                .iter()
                .filter(|v| v.es_nuevo)
                .cloned()
                .collect()
        };

        let resumen = ResumenDisco {
            id_disco: obj.id_limpio.clone(),
            letra_limpia: obj.titulo.clone(),
            etiqueta: obj.etiqueta.clone(),
            archivo_html: archivo_html.clone(),
            total_videos: videos_encontrados.len(),
            tamano_total_mb,
            stats,
            novedades,
            es_primer_escaneo: cache_estaba_vacia,
            conectado: true,
            fecha_escaneo: "Actualizado hoy".to_string(),
        };

        let estado_final = match generar_html_disco(&resumen, &videos_encontrados, archivo_indice) {
            Ok(_) => {
                algun_escaneo_exitoso = true;
                historial.insert(obj.id_limpio.clone(), resumen.clone());
                format!(
                    "Completado: {} vídeos ({} de caché, {} nuevos) -> {}",
                    resumen.total_videos, num_cacheados, num_nuevos, archivo_html
                )
            }
            Err(e) => format!("Error al guardar HTML: {}", e),
        };

        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].actual = total;
            st.progresos[idx].estado = estado_final;
            st.progresos[idx].terminado = true;
        }
        ctx.request_repaint();
    }

    if hubo_nuevos_en_cache {
        cache.guardar();
    }

    // Ordenar historial: primero los conectados, luego los desconectados (alfabéticamente)
    let mut todos_los_discos: Vec<ResumenDisco> = historial.values().cloned().collect();
    todos_los_discos.sort_by(|a, b| {
        b.conectado
            .cmp(&a.conectado)
            .then_with(|| a.letra_limpia.to_lowercase().cmp(&b.letra_limpia.to_lowercase()))
    });

    if algun_escaneo_exitoso {
        crate::config::guardar_historial_discos(&historial);
    }

    let mut st = estado.lock().unwrap();
    st.en_ejecucion = false;
    if todos_los_discos.is_empty() {
        st.mensaje_final = Some(
            "Ningún disco alcanzó el mínimo de vídeos requerido. No se generó índice."
                .to_string(),
        );
        st.indice_generado = false;
    } else {
        match generar_indice(&todos_los_discos, archivo_indice) {
            Ok(_) => {
                st.mensaje_final = Some(format!(
                    "¡Proceso finalizado! Índice maestro guardado en '{}'.",
                    archivo_indice
                ));
                st.indice_generado = true;
            }
            Err(e) => {
                st.mensaje_final = Some(format!("Error al generar el índice maestro: {}", e));
                st.indice_generado = false;
            }
        }
    }
    ctx.request_repaint();
}

pub fn generar_indice(resumenes: &[ResumenDisco], archivo_indice: &str) -> io::Result<()> {
    let total_global_videos: usize = resumenes.iter().map(|r| r.total_videos).sum();
    let total_global_mb: f64 = resumenes.iter().map(|r| r.tamano_total_mb).sum();
    let es_primer_global = resumenes.iter().all(|r| r.es_primer_escaneo);

    let mut stats_globales = EstadisticasGraficos::default();
    let mut novedades_globales: Vec<(&str, &VideoInfo)> = Vec::new();

    for r in resumenes {
        stats_globales.sumar(&r.stats);
        for nov in &r.novedades {
            novedades_globales.push((r.letra_limpia.as_str(), nov));
        }
    }

    let mut html = format!(
        r##"<!DOCTYPE html>
<html lang="es">
<head>
    <meta charset="UTF-8">
    <title>Índice General de Vídeos</title>
    <style>
        body {{ font-family: 'Segoe UI', system-ui, sans-serif; margin: 2rem; background: #f8fafc; color: #1e293b; max-width: 1150px; }}
        h1 {{ color: #0f172a; margin-bottom: 0.6rem; }}
        .resumen-global {{ background: #0f172a; color: white; padding: 1.2rem 1.5rem; border-radius: 8px; margin-bottom: 1.5rem; display: flex; gap: 3rem; }}
        .resumen-item span {{ display: block; font-size: 0.85rem; color: #94a3b8; }}
        .resumen-item strong {{ font-size: 1.5rem; }}
        .grid {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(290px, 1fr)); gap: 1.2rem; }}
        .card {{ background: white; border: 1px solid #e2e8f0; border-radius: 8px; padding: 1.4rem; box-shadow: 0 2px 5px rgba(0,0,0,0.04); text-decoration: none; color: inherit; display: block; }}
        .card:hover {{ border-color: #0f172a; box-shadow: 0 6px 14px rgba(0,0,0,0.08); }}
        .card-offline {{ background: #f8fafc; border: 1px dashed #94a3b8; }}
        .disco-titulo {{ font-size: 1.2rem; font-weight: 700; color: #0f172a; margin-bottom: 0.3rem; }}
        .disco-etiqueta {{ font-size: 0.9rem; color: #64748b; margin-bottom: 1rem; }}
        .disco-datos {{ display: flex; justify-content: space-between; border-top: 1px solid #f1f5f9; padding-top: 0.8rem; font-size: 0.95rem; }}
        .badge {{ padding: 0.2rem 0.5rem; border-radius: 4px; font-size: 0.8em; font-weight: 600; background: #e2e8f0; color: #334155; }}
        .badge-offline {{ background: #e2e8f0; color: #475569; padding: 0.15rem 0.45rem; border-radius: 4px; font-size: 0.72em; font-weight: 700; margin-left: 0.4rem; }}
        .ruta {{ font-size: 0.82rem; color: #64748b; word-break: break-all; }}
{}
    </style>
</head>
<body>
    <h1>Inventario General de Vídeos</h1>
    <div class="resumen-global">
        <div class="resumen-item">
            <span>Discos en Catálogo</span>
            <strong>{}</strong>
        </div>
        <div class="resumen-item">
            <span>Total de Vídeos</span>
            <strong>{}</strong>
        </div>
        <div class="resumen-item">
            <span>Espacio Total en Vídeos</span>
            <strong>{}</strong>
        </div>
    </div>
"##,
        CSS_COMUN,
        resumenes.len(),
        total_global_videos,
        formatear_tamano(total_global_mb)
    );

    html.push_str(&bloque_quesitos_html(&stats_globales));
    html.push_str(&bloque_novedades_html(
        &novedades_globales,
        es_primer_global,
    ));
    html.push_str("    <div class=\"grid\">\n");

    for r in resumenes {
        let etiqueta_texto = if r.etiqueta.is_empty() {
            "Sin etiqueta".to_string()
        } else {
            r.etiqueta.clone()
        };

        let clase_card = if r.conectado { "card" } else { "card card-offline" };

        let badge_estado = if !r.conectado {
            "<span class=\"badge-offline\">DESCONECTADO</span>".to_string()
        } else if !r.novedades.is_empty() {
            format!("<span class=\"badge-nuevo\">+{}</span>", r.novedades.len())
        } else {
            String::new()
        };

        html.push_str(&format!(
            "<a href=\"{}\" class=\"{}\">\n",
            encode_text(&r.archivo_html),
            clase_card
        ));
        html.push_str(&format!(
            "<div class=\"disco-titulo\">{}{}</div>\n",
            encode_text(&r.letra_limpia),
            badge_estado
        ));
        html.push_str(&format!(
            "<div class=\"disco-etiqueta\">{}</div>\n",
            encode_text(&etiqueta_texto)
        ));
        html.push_str(&format!(
            "<div class=\"disco-datos\"><span><strong>{}</strong> vídeos</span><span><strong>{}</strong></span></div>\n",
            r.total_videos,
            formatear_tamano(r.tamano_total_mb)
        ));
        html.push_str("</a>\n");
    }

    html.push_str("    </div>\n</body>\n</html>");

    fs::write(archivo_indice, html)?;
    Ok(())
}
