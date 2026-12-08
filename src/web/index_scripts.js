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

function cumpleFiltroItem(item, q, qCal, qAud) {
    if (qCal !== "" && !(item.calidad || "").toLowerCase().includes(qCal)) return false;
    if (qAud !== "") {
        const idiomas = (item.audios || "").split(" / ").map(s => s.trim().toLowerCase());
        if (!idiomas.includes(qAud)) return false;
    }
    if (q.length >= 2) {
        const texto = (item.titulo + " " + (item.disco || "") + " " + item.formato + " " + item.ruta).toLowerCase();
        if (!texto.includes(q)) return false;
    }
    return true;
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
    const hayFiltroEspecifico = qCal !== "" || qAud !== "";

    for (let i = 0; i < datos.length; i++) {
        const item = datos[i];
        const eps = Array.isArray(item.episodios) ? item.episodios : [];

        if (eps.length > 0) {
            // Filtramos capítulo a capítulo para saber exactamente cuáles cumplen
            const epsCoincidentes = [];
            for (let j = 0; j < eps.length; j++) {
                const epConDisco = Object.assign({}, eps[j], {
                    disco: item.disco,
                    archivo: item.archivo,
                    conectado: item.conectado
                });
                if (cumpleFiltroItem(epConDisco, q, qCal, qAud)) {
                    epsCoincidentes.push(epConDisco);
                }
            }

            if (epsCoincidentes.length > 0) {
                if (hayFiltroEspecifico || epsCoincidentes.length < eps.length) {
                    // Cabecera de serie indicando exactamente cuántos capítulos coinciden (ej. "1 de 5 episodios")
                    coincidencias.push({
                        disco: item.disco,
                        archivo: item.archivo,
                        conectado: item.conectado,
                        titulo: item.titulo,
                        detalle: `${epsCoincidentes.length} de ${item.detalle}`,
                        formato: item.formato,
                        calidad: qCal !== "" ? qCal.toUpperCase() : item.calidad,
                        audios: qAud !== "" ? qAud.toUpperCase() : item.audios,
                        tamano: item.tamano,
                        ruta: item.ruta,
                        esCabecera: true
                    });
                    // Desglosar los capítulos exactos debajo
                    for (const ep of epsCoincidentes) {
                        coincidencias.push(Object.assign({}, ep, {
                            titulo: `   ↳ ${ep.titulo}`,
                            esSubitem: true
                        }));
                    }
                } else {
                    coincidencias.push(item);
                }
            }
        } else {
            if (cumpleFiltroItem(item, q, qCal, qAud)) {
                coincidencias.push(item);
            }
        }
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
    const mostrados = coincidencias.slice(0, 250);
    info.innerText = coincidencias.length > 250
        ? `Mostrando las primeras 250 líneas de ${coincidencias.length} (el botón Copiar incluye todas):`
        : `Se encontraron ${coincidencias.length} resultados (con desglose exacto por capítulo):`;

    let filas = "";
    for (const it of mostrados) {
        const cls = it.conectado ? "link-disco-res" : "link-disco-res link-disco-off";
        const tagOff = it.conectado ? "" : " (Off)";
        const estiloFila = it.esSubitem ? ' style="background:#f8fafc; font-size:0.86rem;"' : '';
        filas += `<tr${estiloFila}>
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

function actualizarTextoBotonTema() {
    const btn = document.getElementById("btnTema");
    if (!btn) return;
    const esOscuro = document.body.classList.contains("dark-mode");
    btn.innerText = esOscuro ? "☀️ Modo Claro" : "🌙 Modo Oscuro";
}

function toggleTema() {
    const esOscuro = document.body.classList.toggle("dark-mode");
    try {
        localStorage.setItem("tema_videoteca", esOscuro ? "dark" : "light");
    } catch (e) {}
    actualizarTextoBotonTema();
}

(function iniciarTema() {
    let guardado = null;
    try {
        guardado = localStorage.getItem("tema_videoteca");
    } catch (e) {}
    const prefiereOscuro = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;
    if (guardado === "dark" || (!guardado && prefiereOscuro)) {
        document.body.classList.add("dark-mode");
    }
    actualizarTextoBotonTema();
})();

function filtrarDesdeQuesito(tipo, valor) {
    const inpBuscador = document.getElementById("buscadorGlobal");
    const selCal = document.getElementById("filtroGlobalCalidad");
    const selAud = document.getElementById("filtroGlobalAudio");

    if (tipo === "calidad" && selCal) {
        selCal.value = (selCal.value === valor) ? "" : valor;
    } else if (tipo === "idioma" && selAud) {
        if (valor === "Otros") {
            const top3 = Array.from(document.querySelectorAll(".grafico-card:nth-child(3) .leyenda-item span:nth-child(2)"))
                .map(el => el.innerText.trim())
                .filter(t => t !== "Otros");
            const resto = Array.from(selAud.options)
                .map(o => o.value)
                .filter(v => v && !top3.includes(v));
            selAud.value = resto.length > 0 ? resto[0] : "";
        } else {
            selAud.value = (selAud.value === valor) ? "" : valor;
        }
    } else if (tipo === "formato" && inpBuscador) {
        const tag = valor === "Otros" ? "ogm" : valor.toLowerCase();
        inpBuscador.value = (inpBuscador.value.trim().toLowerCase() === tag) ? "" : tag;
    }

    buscarGlobal();
    const box = document.querySelector(".buscador-global-box");
    if (box) box.scrollIntoView({ behavior: "smooth", block: "nearest" });
}

// === FILTRO GLOBAL POR CANALES Y 4º QUESITO ===
const cumplePrevGlobal = cumpleFiltroItem;
cumpleFiltroItem = function (item, q, qCal, qAud) {
    if (!cumplePrevGlobal(item, q, qCal, qAud)) return false;
    const selCh = document.getElementById("filtroGlobalCanales");
    const qCh = selCh ? selCh.value.toLowerCase() : "";
    if (qCh !== "") {
        const chList = (item.canales || "").split(" / ").map(s => s.trim().toLowerCase());
        if (!chList.includes(qCh)) return false;
    }
    return true;
};

const buscarPrevGlobal = buscarGlobal;
buscarGlobal = function () {
    const q = document.getElementById("buscadorGlobal").value.trim().toLowerCase();
    const qCal = document.getElementById("filtroGlobalCalidad").value.toLowerCase();
    const qAud = document.getElementById("filtroGlobalAudio").value.toLowerCase();
    const selCh = document.getElementById("filtroGlobalCanales");
    const qCh = selCh ? selCh.value.toLowerCase() : "";

    if (q.length < 2 && qCal === "" && qAud === "" && qCh === "") {
        buscarPrevGlobal();
        return;
    }
    // Forzar activación si solo se eligió canal
    if (q.length < 2 && qCal === "" && qAud === "" && qCh !== "") {
        const origVal = document.getElementById("filtroGlobalCalidad").value;
        document.getElementById("filtroGlobalCalidad").value = " ";
        buscarPrevGlobal();
        document.getElementById("filtroGlobalCalidad").value = origVal;
        return;
    }
    buscarPrevGlobal();
};

const limpiarPrevGlobal = limpiarFiltrosGlobal;
limpiarFiltrosGlobal = function () {
    const selCh = document.getElementById("filtroGlobalCanales");
    if (selCh) selCh.value = "";
    limpiarPrevGlobal();
};

const quesitoPrevGlobal = filtrarDesdeQuesito;
filtrarDesdeQuesito = function (tipo, valor) {
    if (tipo === "canales") {
        const selCh = document.getElementById("filtroGlobalCanales");
        if (selCh) selCh.value = (selCh.value === valor) ? "" : valor;
        buscarGlobal();
        const box = document.querySelector(".buscador-global-box");
        if (box) box.scrollIntoView({ behavior: "smooth", block: "nearest" });
        return;
    }
    quesitoPrevGlobal(tipo, valor);
};
// === FILTRO GLOBAL POR DÉCADAS / AÑOS ===
function cumpleRangoAnioGlobal(texto, filtroAnio) {
    if (!filtroAnio) return true;
    const coincidencias = texto.match(/(?:^|[^0-9p])(19[2-9]\d|20[0-2]\d)(?:[^0-9p]|$)/g);
    if (!coincidencias) return false;

    for (const m of coincidencias) {
        const num = parseInt(m.replace(/\D/g, ""), 10);
        if (filtroAnio === "2020" && num >= 2020 && num <= 2029) return true;
        if (filtroAnio === "2010" && num >= 2010 && num <= 2019) return true;
        if (filtroAnio === "2000" && num >= 2000 && num <= 2009) return true;
        if (filtroAnio === "1990" && num >= 1990 && num <= 1999) return true;
        if (filtroAnio === "1980" && num >= 1980 && num <= 1989) return true;
        if (filtroAnio === "clasicas" && num < 1980) return true;
    }
    return false;
}

const cumpleAnioPrevGlobal = cumpleFiltroItem;
cumpleFiltroItem = function (item, q, qCal, qAud) {
    if (!cumpleAnioPrevGlobal(item, q, qCal, qAud)) return false;
    const selAnio = document.getElementById("filtroGlobalAnio");
    const qAnio = selAnio ? selAnio.value : "";
    if (qAnio !== "") {
        if (!cumpleRangoAnioGlobal(item.titulo + " " + item.ruta, qAnio)) return false;
    }
    return true;
};

const buscarAnioPrevGlobal = buscarGlobal;
buscarGlobal = function () {
    const q = document.getElementById("buscadorGlobal").value.trim().toLowerCase();
    const qCal = document.getElementById("filtroGlobalCalidad").value.toLowerCase();
    const qAud = document.getElementById("filtroGlobalAudio").value.toLowerCase();
    const selCh = document.getElementById("filtroGlobalCanales");
    const qCh = selCh ? selCh.value.toLowerCase() : "";
    const selAnio = document.getElementById("filtroGlobalAnio");
    const qAnio = selAnio ? selAnio.value : "";

    if (q.length < 2 && qCal === "" && qAud === "" && qCh === "" && qAnio === "") {
        buscarAnioPrevGlobal();
        return;
    }
    if (q.length < 2 && qCal === "" && qAud === "" && qCh === "" && qAnio !== "") {
        const origVal = document.getElementById("filtroGlobalCalidad").value;
        document.getElementById("filtroGlobalCalidad").value = " ";
        buscarAnioPrevGlobal();
        document.getElementById("filtroGlobalCalidad").value = origVal;
        return;
    }
    buscarAnioPrevGlobal();
};

const limpiarAnioPrevGlobal = limpiarFiltrosGlobal;
limpiarFiltrosGlobal = function () {
    const selAnio = document.getElementById("filtroGlobalAnio");
    if (selAnio) selAnio.value = "";
    limpiarAnioPrevGlobal();
};