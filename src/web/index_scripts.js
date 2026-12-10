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

// === BUSCADOR GLOBAL RAPIDO v2 (filtros previos: disco, formato, codec y subtitulos) ===
const LIMITE_FILAS_GLOBAL = 250;
let _idxGlobal = null;
let _tGlobal = null;
let _principalesOtros = { canales: [], codec: [], calidad: [] };

function _lista(v) {
    return (v || "").toLowerCase().split(" / ").map(s => s.trim()).filter(s => s !== "");
}

function _okLista(arr, q, principales) {
    if (q === "") return true;
    if (q === "__otros__") return arr.some(t => t !== "-" && !principales.includes(t));
    return arr.includes(q);
}

function _valGlobal(id) {
    const el = document.getElementById(id);
    return el ? el.value : "";
}

function _prepararGlobal(o, disco) {
    return {
        t: ((o.titulo || "") + " " + (disco || "") + " " + (o.formato || "") + " " + (o.ruta || "")).toLowerCase(),
        cal: (o.calidad || "").toLowerCase(),
        aud: _lista(o.audios),
        can: _lista(o.canales),
        cod: _lista(o.codec),
        sub: _lista(o.subtitulos),
        fmt: (o.formato || "").toLowerCase(),
        anioTxt: (o.titulo || "") + " " + (o.ruta || "")
    };
}

function construirIndiceGlobal() {
    const datos = window.CATALOGO_GLOBAL || [];
    const idx = [];
    for (const item of datos) {
        const f = _prepararGlobal(item, item.disco);
        f.item = item;
        f.eps = [];
        if (Array.isArray(item.episodios)) {
            for (const ep of item.episodios) {
                const e = _prepararGlobal(ep, item.disco);
                e.ep = ep;
                f.eps.push(e);
            }
        }
        idx.push(f);
    }
    return idx;
}

const ETIQUETAS_CALIDAD = ["uhd (4k)", "fhd (1080p)", "hd (720p)", "sd (576p)", "sd (480p)", "sd (<480p)", "sd / otras"];

function _okCalidad(cal, q) {
    if (q === "") return true;
    if (q === "__otros__") {
        const principales = _principalesOtros.calidad;
        return ETIQUETAS_CALIDAD.some(function (e) { return cal.includes(e) && !principales.includes(e); });
    }
    return cal.includes(q);
}

function _cumpleGlobal(o, q) {
    if (q.texto !== "" && !o.t.includes(q.texto)) return false;
    if (!_okCalidad(o.cal, q.cal)) return false;
    if (q.aud !== "" && !o.aud.includes(q.aud)) return false;
    if (!_okLista(o.can, q.can, _principalesOtros.canales)) return false;
    if (!_okLista(o.cod, q.cod, _principalesOtros.codec)) return false;
    if (!_okLista(o.sub, q.sub, [])) return false;
    if (q.fmt !== "") {
        const esOtros = !(o.fmt.includes("mkv") || o.fmt.includes("mp4") || o.fmt.includes("avi"));
        if (q.fmt === "otros" ? !esOtros : !o.fmt.includes(q.fmt)) return false;
    }
    if (q.anio !== "" && !cumpleRangoAnioGlobal(o.anioTxt, q.anio)) return false;
    return true;
}

function buscarGlobalRapido() {
    if (!_idxGlobal) _idxGlobal = construirIndiceGlobal();

    const texto = _valGlobal("buscadorGlobal").trim().toLowerCase();
    const q = {
        texto: texto.length >= 2 ? texto : "",
        cal: _valGlobal("filtroGlobalCalidad").trim().toLowerCase(),
        aud: _valGlobal("filtroGlobalAudio").trim().toLowerCase(),
        can: _valGlobal("filtroGlobalCanales").trim().toLowerCase(),
        cod: _valGlobal("filtroGlobalCodec").trim().toLowerCase(),
        sub: _valGlobal("filtroGlobalSubs").trim().toLowerCase(),
        anio: _valGlobal("filtroGlobalAnio"),
        fmt: _valGlobal("filtroGlobalFormato").trim().toLowerCase()
    };
    const qDisco = _valGlobal("filtroGlobalDisco");
    const hayAtributo = q.cal !== "" || q.aud !== "" || q.can !== "" || q.cod !== "" || q.sub !== "" || q.anio !== "" || q.fmt !== "";

    const cont = document.getElementById("contenedorResultados");
    const cuerpo = document.getElementById("cuerpoResultados");
    const info = document.getElementById("infoBusquedaGlobal");
    const btnCopiar = document.getElementById("btnCopiarGlobal");

    if (q.texto === "" && !hayAtributo && qDisco === "") {
        cont.style.display = "none";
        btnCopiar.style.display = "none";
        info.innerText = "";
        window.ULTIMOS_RESULTADOS = [];
        return;
    }

    const out = [];
    for (const f of _idxGlobal) {
        const it = f.item;
        if (qDisco !== "" && it.disco !== qDisco) continue;

        if (f.eps.length > 0) {
            const oks = [];
            for (const e of f.eps) {
                if (_cumpleGlobal(e, q)) oks.push(e.ep);
            }
            if (oks.length === 0) continue;

            if (hayAtributo || oks.length < f.eps.length) {
                out.push({
                    disco: it.disco, archivo: it.archivo, conectado: it.conectado,
                    titulo: it.titulo, detalle: oks.length + " de " + it.detalle,
                    formato: it.formato,
                    calidad: (q.cal !== "" && q.cal !== "__otros__") ? q.cal.toUpperCase() : it.calidad,
                    audios: q.aud !== "" ? q.aud.toUpperCase() : it.audios,
                    tamano: it.tamano, ruta: it.ruta, esCabecera: true
                });
                for (const ep of oks) {
                    out.push({
                        disco: it.disco, archivo: it.archivo, conectado: it.conectado,
                        titulo: "   \u21B3 " + ep.titulo, detalle: ep.detalle,
                        formato: ep.formato, calidad: ep.calidad, audios: ep.audios,
                        canales: ep.canales, tamano: ep.tamano, ruta: ep.ruta, esSubitem: true
                    });
                }
            } else {
                out.push(it);
            }
        } else if (_cumpleGlobal(f, q)) {
            out.push(it);
        }
    }

    window.ULTIMOS_RESULTADOS = out;
    cont.style.display = "block";

    if (out.length === 0) {
        btnCopiar.style.display = "none";
        info.innerText = "No se encontraron coincidencias con esa combinaci\u00F3n de filtros.";
        cuerpo.innerHTML = "";
        return;
    }

    btnCopiar.style.display = "inline-block";
    const mostrados = out.slice(0, LIMITE_FILAS_GLOBAL);
    info.innerText = out.length > LIMITE_FILAS_GLOBAL
        ? `Mostrando las primeras ${LIMITE_FILAS_GLOBAL} l\u00EDneas de ${out.length} (el bot\u00F3n Copiar incluye todas):`
        : `Se encontraron ${out.length} resultados (con desglose exacto por cap\u00EDtulo):`;

    const filas = [];
    for (const it of mostrados) {
        const cls = it.conectado ? "link-disco-res" : "link-disco-res link-disco-off";
        const tagOff = it.conectado ? "" : " (Off)";
        const estiloFila = it.esSubitem ? ' style="background:#f8fafc; font-size:0.86rem;"' : "";
        filas.push(`<tr${estiloFila}>
            <td><a href="${escaparHtml(it.archivo)}" class="${cls}">${escaparHtml(it.disco)}${tagOff}</a></td>
            <td><strong>${escaparHtml(it.titulo)}</strong></td>
            <td>${escaparHtml(it.detalle)} \u00B7 <span class="badge">${escaparHtml(it.formato)}</span></td>
            <td>${escaparHtml(it.calidad)}</td>
            <td><span class="badge">${escaparHtml(it.audios || "-")}</span></td>
            <td>${escaparHtml(it.tamano)}</td>
            <td class="ruta">${escaparHtml(it.ruta)}</td>
        </tr>`);
    }
    cuerpo.innerHTML = filas.join("");
}

function principalesDeQuesito(tipo) {
    return Array.from(document.querySelectorAll('.grafico-card[data-tipo="' + tipo + '"] .leyenda-item span:nth-child(2)'))
        .map(el => el.textContent.trim().toLowerCase())
        .filter(t => t !== "" && t !== "otros");
}

function asegurarOpcionOtros(sel) {
    if (!Array.from(sel.options).some(o => o.value === "__otros__")) {
        const op = document.createElement("option");
        op.value = "__otros__";
        op.textContent = "Otros (agrupado)";
        sel.appendChild(op);
    }
}

function activarQuesitoLista(tipo, selId, valor) {
    const sel = document.getElementById(selId);
    if (!sel) return;
    if (valor === "Otros") {
        _principalesOtros[tipo] = principalesDeQuesito(tipo);
        asegurarOpcionOtros(sel);
        sel.value = (sel.value === "__otros__") ? "" : "__otros__";
    } else {
        sel.value = (sel.value === valor) ? "" : valor;
    }
}

// Desplegables nuevos: disco, formato, codec y subtitulos
(function () {
    const barra = document.querySelector(".buscador-global-box .barra-filtros");
    if (!barra) return;
    const refLimpiar = barra.querySelector('button[onclick="limpiarFiltrosGlobal()"]');

    const crearSelect = function (id, opciones) {
        const sel = document.createElement("select");
        sel.id = id;
        sel.className = "select-filtro";
        for (const o of opciones) {
            const op = document.createElement("option");
            op.value = o[0];
            op.textContent = o[1];
            sel.appendChild(op);
        }
        sel.addEventListener("change", function () { buscarGlobal(); });
        barra.insertBefore(sel, refLimpiar);
    };

    const discos = new Map();
    const codecs = new Map();
    for (const it of (window.CATALOGO_GLOBAL || [])) {
        if (it.disco && !discos.has(it.disco)) discos.set(it.disco, !!it.conectado);
        (it.codec || "").split(" / ").forEach(function (x) {
            const t = x.trim();
            if (t && t !== "-") codecs.set(t.toLowerCase(), t);
        });
    }

    const opcDiscos = [["", "\uD83D\uDCBD Todos los discos"]];
    Array.from(discos.keys()).sort(function (a, b) { return a.localeCompare(b); }).forEach(function (d) {
        opcDiscos.push([d, d + (discos.get(d) ? "" : " (Off)")]);
    });
    crearSelect("filtroGlobalDisco", opcDiscos);
    crearSelect("filtroGlobalFormato", [
        ["", "\uD83D\uDCFC Todos los formatos"],
        ["mkv", "MKV"], ["mp4", "MP4"], ["avi", "AVI"], ["flv", "FLV"], ["mov", "MOV"], ["wmv", "WMV"], ["webm", "WEBM"], ["otros", "Otros (todos los dem\u00E1s)"]
    ]);

    const opcCodec = [["", "\uD83C\uDF9E Todos los c\u00F3decs"]];
    Array.from(codecs.values()).sort(function (a, b) { return a.localeCompare(b); }).forEach(function (c) { opcCodec.push([c, c]); });
    crearSelect("filtroGlobalCodec", opcCodec);
    crearSelect("filtroGlobalSubs", [
        ["", "\uD83D\uDCAC Todos los subt\u00EDtulos"],
        ["Integrados", "Integrados"],
        ["Separados", "Separados"],
        ["Quemados", "Quemados"],
        ["No", "Sin subt\u00EDtulos"]
    ]);
})();

buscarGlobal = buscarGlobalRapido;

limpiarFiltrosGlobal = function () {
    ["buscadorGlobal", "filtroGlobalCalidad", "filtroGlobalAudio", "filtroGlobalCanales",
     "filtroGlobalAnio", "filtroGlobalDisco", "filtroGlobalFormato", "filtroGlobalCodec", "filtroGlobalSubs"].forEach(function (id) {
        const el = document.getElementById(id);
        if (el) el.value = "";
    });
    buscarGlobal();
};

filtrarDesdeQuesito = function (tipo, valor) {
    const alternar = function (id, v) {
        const el = document.getElementById(id);
        if (el) el.value = (el.value === v) ? "" : v;
    };

    if (tipo === "calidad") {
        activarQuesitoLista("calidad", "filtroGlobalCalidad", valor);
    } else if (tipo === "idioma") {
        const selAud = document.getElementById("filtroGlobalAudio");
        if (selAud) {
            if (valor === "Otros") {
                const top = principalesDeQuesito("idioma");
                const resto = Array.from(selAud.options).map(o => o.value).filter(v => v && !top.includes(v.toLowerCase()));
                selAud.value = resto.length > 0 ? resto[0] : "";
            } else {
                alternar("filtroGlobalAudio", valor);
            }
        }
    } else if (tipo === "formato") {
        alternar("filtroGlobalFormato", valor.toLowerCase());
    } else if (tipo === "canales") {
        activarQuesitoLista("canales", "filtroGlobalCanales", valor);
    } else if (tipo === "codec") {
        activarQuesitoLista("codec", "filtroGlobalCodec", valor);
    } else if (tipo === "subtitulos") {
        alternar("filtroGlobalSubs", valor);
    }

    buscarGlobal();
    const box = document.querySelector(".buscador-global-box");
    if (box) box.scrollIntoView({ behavior: "smooth", block: "nearest" });
};

(function () {
    const inp = document.getElementById("buscadorGlobal");
    if (inp) {
        inp.removeAttribute("onkeyup");
        inp.addEventListener("input", function () {
            clearTimeout(_tGlobal);
            _tGlobal = setTimeout(function () { buscarGlobal(); }, 150);
        });
    }
})();
