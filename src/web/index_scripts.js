window.ULTIMOS_RESULTADOS = [];

function escaparHtml(str) {
    return String(str).replace(/[&<>"']/g, m => ({
        '&': '&amp;',
        '<': '&lt;',
        '>': '&gt;',
        '"': '&quot;',
        "'": '&#39;'
    }[m]));
}

function limpiarFiltrosGlobal() {
    document.getElementById("buscadorGlobal").value = "";
    document.getElementById("filtroGlobalCalidad").value = "";
    document.getElementById("filtroGlobalAudio").value = "";
    buscarGlobal();
}

function copiarResultadosGlobales() {
    if (!window.ULTIMOS_RESULTADOS || window.ULTIMOS_RESULTADOS.length === 0) return;
    const lineas = ["Disco\tSerie / Título\tInfo\tFormato\tCalidad\tAudio\tTamaño\tRuta"];
    for (const it of window.ULTIMOS_RESULTADOS) {
        const estado = it.conectado ? it.disco : `${it.disco} (Desconectado)`;
        lineas.push(`${estado}\t${it.titulo}\t${it.detalle}\t${it.formato}\t${it.calidad}\t${it.audios || "-"}\t${it.tamano}\t${it.ruta}`);
    }
    navigator.clipboard.writeText(lineas.join("\n")).then(() => {
        const btn = document.getElementById("btnCopiarGlobal");
        if (btn) {
            btn.innerText = "✅ ¡Copiados!";
            setTimeout(() => { btn.innerText = "📋 Copiar resultados"; }, 1800);
        }
    });
}

function buscarGlobal() {
    const q = document.getElementById("buscadorGlobal").value.trim().toLowerCase();
    const qCal = document.getElementById("filtroGlobalCalidad").value.toLowerCase();
    const qAud = document.getElementById("filtroGlobalAudio").value.toLowerCase();
    const cont = document.getElementById("contenedorResultados");
    const cuerpo = document.getElementById("cuerpoResultados");
    const info = document.getElementById("infoBusquedaGlobal");
    const btnCopiar = document.getElementById("btnCopiarGlobal");

    if (q.length < 2 && qCal === "" && qAud === "") {
        cont.style.display = "none";
        btnCopiar.style.display = "none";
        info.innerText = "";
        window.ULTIMOS_RESULTADOS = [];
        return;
    }

    const datos = window.CATALOGO_GLOBAL || [];
    const coincidencias = [];
    for (let i = 0; i < datos.length; i++) {
        const item = datos[i];
        if (qCal !== "" && !(item.calidad || "").toLowerCase().includes(qCal)) continue;
        if (qAud !== "") {
            const idiomas = (item.audios || "").split(" / ").map(s => s.trim().toLowerCase());
            if (!idiomas.includes(qAud)) continue;
        }
        if (q.length >= 2) {
            const texto = (item.titulo + " " + item.disco + " " + item.formato + " " + item.ruta).toLowerCase();
            if (!texto.includes(q)) continue;
        }
        coincidencias.push(item);
    }

    window.ULTIMOS_RESULTADOS = coincidencias;
    cont.style.display = "block";

    if (coincidencias.length === 0) {
        btnCopiar.style.display = "none";
        info.innerText = "No se encontraron coincidencias con esa combinación de filtros.";
        cuerpo.innerHTML = "";
        return;
    }

    btnCopiar.style.display = "inline-block";
    const mostrados = coincidencias.slice(0, 150);
    info.innerText = coincidencias.length > 150
        ? `Mostrando los primeros 150 de ${coincidencias.length} resultados (el botón Copiar incluye los ${coincidencias.length}):`
        : `Se encontraron ${coincidencias.length} coincidencias:`;

    let filas = "";
    for (const it of mostrados) {
        const cls = it.conectado ? "link-disco-res" : "link-disco-res link-disco-off";
        const tagOff = it.conectado ? "" : " (Off)";
        filas += `<tr>
            <td><a href="${escaparHtml(it.archivo)}" class="${cls}">${escaparHtml(it.disco)}${tagOff}</a></td>
            <td><strong>${escaparHtml(it.titulo)}</strong></td>
            <td>${escaparHtml(it.detalle)} · <span class="badge">${escaparHtml(it.formato)}</span></td>
            <td>${escaparHtml(it.calidad)}</td>
            <td><span class="badge">${escaparHtml(it.audios || "-")}</span></td>
            <td>${escaparHtml(it.tamano)}</td>
            <td class="ruta">${escaparHtml(it.ruta)}</td>
        </tr>`;
    }
    cuerpo.innerHTML = filas;
}
