use crate::models::{ResumenDisco, VideoInfo};
use html_escape::encode_text;
use std::fs;
use std::io;

pub fn formatear_tamano(mb: f64) -> String {
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{:.2} MB", mb)
    }
}

pub fn generar_html_disco(
    resumen: &ResumenDisco,
    videos: &[VideoInfo],
    archivo_indice: &str,
) -> io::Result<()> {
    let mut html = String::from(
        r##"<!DOCTYPE html>
<html lang="es">
<head>
    <meta charset="UTF-8">
    <title>Vídeos en "##,
    );

    html.push_str(&encode_text(&resumen.letra_limpia));
    html.push_str(
        r##"</title>
    <style>
        body { font-family: 'Segoe UI', system-ui, sans-serif; margin: 2rem; background: #f8fafc; color: #1e293b; }
        .top-bar { display: flex; justify-content: space-between; align-items: center; margin-bottom: 1rem; }
        .btn-volver { display: inline-block; padding: 0.6rem 1.1rem; background: #0f172a; color: white; text-decoration: none; border-radius: 6px; font-weight: 600; font-size: 0.9rem; }
        .btn-volver:hover { background: #334155; }
        h1 { color: #0f172a; margin: 0.2rem 0; }
        .stats { margin-bottom: 1.5rem; font-size: 1.05rem; color: #475569; }
        input { padding: 0.6rem 1rem; width: 380px; margin-bottom: 1.2rem; border: 1px solid #cbd5e1; border-radius: 6px; font-size: 0.95rem; }
        table { width: 100%; border-collapse: collapse; background: white; box-shadow: 0 2px 6px rgba(0,0,0,0.06); border-radius: 8px; overflow: hidden; }
        th, td { padding: 0.85rem 1rem; text-align: left; border-bottom: 1px solid #e2e8f0; }
        th { background: #0f172a; color: white; cursor: pointer; user-select: none; }
        th:hover { background: #1e293b; }
        th::after { content: ' ⇅'; font-size: 0.8em; opacity: 0.6; }
        tr:hover { background: #f1f5f9; }
        .badge { padding: 0.25rem 0.6rem; border-radius: 4px; font-size: 0.8em; font-weight: 600; background: #e2e8f0; color: #334155; }
        .ruta { font-size: 0.85rem; color: #64748b; word-break: break-all; }
    </style>
</head>
<body>
    <div class="top-bar">
        <div>
            <h1>"##,
    );

    html.push_str(&encode_text(&resumen.letra_limpia));
    if !resumen.etiqueta.is_empty() {
        html.push_str(&format!(" ({})", encode_text(&resumen.etiqueta)));
    }
    html.push_str(&format!(
        r##"</h1>
            <div class="stats">Vídeos encontrados: <strong>{}</strong> | Espacio total: <strong>{}</strong></div>
        </div>
        <a href="{}" class="btn-volver">← Volver al Índice</a>
    </div>
    <input type="text" id="buscador" onkeyup="filtrar()" placeholder="Filtrar por nombre, formato, resolución o ruta...">
    <table id="tabla">
        <thead>
            <tr>
                <th onclick="ordenarTabla(0, 'texto')">Nombre</th>
                <th onclick="ordenarTabla(1, 'texto')">Formato</th>
                <th onclick="ordenarTabla(2, 'numero')">Resolución</th>
                <th onclick="ordenarTabla(3, 'numero')">Tamaño (MB)</th>
                <th onclick="ordenarTabla(4, 'texto')">Ruta Completa</th>
            </tr>
        </thead>
        <tbody>
"##,
        resumen.total_videos,
        formatear_tamano(resumen.tamano_total_mb),
        encode_text(archivo_indice)
    ));

    for v in videos {
        html.push_str(&format!(
            "<tr>
                <td><strong>{}</strong></td>
                <td><span class=\"badge\">{}</span></td>
                <td data-valor=\"{}\">{}</td>
                <td data-valor=\"{:.4}\">{:.2} MB</td>
                <td class=\"ruta\">{}</td>
            </tr>\n",
            encode_text(&v.nombre),
            encode_text(&v.extension.to_uppercase()),
            v.pixeles_totales,
            encode_text(&v.resolucion),
            v.tamano_mb,
            v.tamano_mb,
            encode_text(&v.ruta)
        ));
    }

    html.push_str(
        r##"        </tbody>
    </table>
    <script>
        function filtrar() {
            const filtro = document.getElementById("buscador").value.toLowerCase();
            const filas = document.querySelectorAll("#tabla tbody tr");
            filas.forEach(fila => {
                const texto = fila.innerText.toLowerCase();
                fila.style.display = texto.includes(filtro) ? "" : "none";
            });
        }

        let ordenAscendente = true;
        function ordenarTabla(columna, tipo) {
            const tabla = document.getElementById("tabla");
            const tbody = tabla.querySelector("tbody");
            const filas = Array.from(tbody.querySelectorAll("tr"));

            filas.sort((a, b) => {
                const celdaA = a.children[columna];
                const celdaB = b.children[columna];

                let valA = tipo === 'numero' ? parseFloat(celdaA.getAttribute('data-valor')) || 0 : celdaA.innerText.toLowerCase();
                let valB = tipo === 'numero' ? parseFloat(celdaB.getAttribute('data-valor')) || 0 : celdaB.innerText.toLowerCase();

                if (valA < valB) return ordenAscendente ? -1 : 1;
                if (valA > valB) return ordenAscendente ? 1 : -1;
                return 0;
            });

            ordenAscendente = !ordenAscendente;
            filas.forEach(fila => tbody.appendChild(fila));
        }
    </script>
</body>
</html>"##,
    );

    fs::write(&resumen.archivo_html, html)?;
    Ok(())
}

pub fn generar_indice(resumenes: &[ResumenDisco], archivo_indice: &str) -> io::Result<()> {
    let total_global_videos: usize = resumenes.iter().map(|r| r.total_videos).sum();
    let total_global_mb: f64 = resumenes.iter().map(|r| r.tamano_total_mb).sum();

    let mut html = format!(
        r##"<!DOCTYPE html>
<html lang="es">
<head>
    <meta charset="UTF-8">
    <title>Índice General de Vídeos</title>
    <style>
        body {{ font-family: 'Segoe UI', system-ui, sans-serif; margin: 2rem; background: #f8fafc; color: #1e293b; max-width: 1000px; }}
        h1 {{ color: #0f172a; margin-bottom: 0.4rem; }}
        .resumen-global {{ background: #0f172a; color: white; padding: 1.2rem 1.5rem; border-radius: 8px; margin-bottom: 2rem; display: flex; gap: 3rem; }}
        .resumen-item span {{ display: block; font-size: 0.85rem; color: #94a3b8; }}
        .resumen-item strong {{ font-size: 1.5rem; }}
        .grid {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 1.2rem; }}
        .card {{ background: white; border: 1px solid #e2e8f0; border-radius: 8px; padding: 1.4rem; box-shadow: 0 2px 5px rgba(0,0,0,0.04); text-decoration: none; color: inherit; display: block; }}
        .card:hover {{ border-color: #0f172a; box-shadow: 0 6px 14px rgba(0,0,0,0.08); }}
        .disco-titulo {{ font-size: 1.25rem; font-weight: 700; color: #0f172a; margin-bottom: 0.3rem; }}
        .disco-etiqueta {{ font-size: 0.9rem; color: #64748b; margin-bottom: 1rem; }}
        .disco-datos {{ display: flex; justify-content: space-between; border-top: 1px solid #f1f5f9; padding-top: 0.8rem; font-size: 0.95rem; }}
    </style>
</head>
<body>
    <h1>Inventario General de Vídeos</h1>
    <div class="resumen-global">
        <div class="resumen-item">
            <span>Ubicaciones Analizadas</span>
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
    <div class="grid">
"##,
        resumenes.len(),
        total_global_videos,
        formatear_tamano(total_global_mb)
    );

    for r in resumenes {
        let etiqueta_texto = if r.etiqueta.is_empty() {
            "Sin etiqueta".to_string()
        } else {
            r.etiqueta.clone()
        };

        html.push_str(&format!(
            "<a href=\"{}\" class=\"card\">\n",
            encode_text(&r.archivo_html)
        ));
        html.push_str(&format!(
            "<div class=\"disco-titulo\">{}</div>\n",
            encode_text(&r.letra_limpia)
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
