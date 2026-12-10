function toggleSerie(id) {
    const filaDet = document.getElementById("det_" + id);
    const btn = document.getElementById("btn_" + id);
    if (!filaDet || !btn) return;
    const oculto = filaDet.style.display === "none";
    filaDet.style.display = oculto ? "table-row" : "none";
    btn.innerText = oculto ? "-" : "+";
}

function toggleTodasSeries(abrir) {
    document.querySelectorAll(".fila-detalles").forEach(det => {
        const id = det.id.replace("det_", "");
        const filaPrincipal = document.querySelector(`tr[data-grupo="${id}"]`);
        if (filaPrincipal && filaPrincipal.style.display !== "none") {
            det.style.display = abrir ? "table-row" : "none";
            const btn = document.getElementById("btn_" + id);
            if (btn) btn.innerText = abrir ? "-" : "+";
        }
    });
}

function cumpleFiltros(texto, calidadStr, audioStr, qTexto, qCalidad, qAudio) {
    if (qTexto.length > 0 && !texto.includes(qTexto)) {
        return false;
    }
    if (qCalidad !== "" && !calidadStr.includes(qCalidad)) {
        return false;
    }
    if (qAudio !== "") {
        const idiomas = audioStr.split(" / ").map(s => s.trim().toLowerCase());
        if (!idiomas.includes(qAudio)) {
            return false;
        }
    }
    return true;
}

function filtrar() {
    const qTexto = document.getElementById("buscador").value.trim().toLowerCase();
    const qCalidad = document.getElementById("filtroCalidad").value.toLowerCase();
    const qAudio = document.getElementById("filtroAudio").value.toLowerCase();
    const hayFiltroActivo = qTexto.length > 0 || qCalidad !== "" || qAudio !== "";

    const filasPrincipales = document.querySelectorAll("#tabla > tbody > tr.fila-principal");

    filasPrincipales.forEach(fila => {
        const grupo = fila.getAttribute("data-grupo");
        const filaDet = document.getElementById("det_" + grupo);

        const textoPrincipal = fila.innerText.toLowerCase();
        const calPrincipal = (fila.getAttribute("data-calidad") || "").toLowerCase();
        const audPrincipal = (fila.getAttribute("data-audio") || "").toLowerCase();

        const coincidePrincipal = cumpleFiltros(
            textoPrincipal,
            calPrincipal,
            audPrincipal,
            qTexto,
            qCalidad,
            qAudio
        );

        let algunEpCoincide = false;
        if (filaDet) {
            const subfilas = filaDet.querySelectorAll("tbody > tr");
            subfilas.forEach(sf => {
                const sfTexto = sf.innerText.toLowerCase();
                const sfCal = (sf.getAttribute("data-calidad") || "").toLowerCase();
                const sfAud = (sf.getAttribute("data-audio") || "").toLowerCase();
                const ok = cumpleFiltros(sfTexto, sfCal, sfAud, qTexto, qCalidad, qAudio);
                sf.style.display = ok ? "" : "none";
                if (ok) algunEpCoincide = true;
            });
        }

        const mostrarSerie = filaDet ? (coincidePrincipal && algunEpCoincide) || (!coincidePrincipal && algunEpCoincide) : coincidePrincipal;

        fila.style.display = mostrarSerie ? "" : "none";

        if (filaDet) {
            const btn = document.getElementById("btn_" + grupo);
            if (!mostrarSerie) {
                filaDet.style.display = "none";
                if (btn) btn.innerText = "+";
            } else if (hayFiltroActivo && !coincidePrincipal && algunEpCoincide) {
                filaDet.style.display = "table-row";
                if (btn) btn.innerText = "-";
            }
        }
    });
}

function limpiarFiltrosDisco() {
    document.getElementById("buscador").value = "";
    document.getElementById("filtroCalidad").value = "";
    document.getElementById("filtroAudio").value = "";
    filtrar();
}

function copiarResultadosDisco() {
    const filasPrincipales = document.querySelectorAll("#tabla > tbody > tr.fila-principal");
    const lineas = ["Serie / Título\tFormato\tCalidad / Resolución\tAudio\tTamaño\tRuta"];

    filasPrincipales.forEach(fila => {
        if (fila.style.display === "none") return;

        const cols = fila.children;
        const titulo = cols[0].innerText.replace(/^[+-]\s*/, "").replace(/\s+NUEVOS?$/, "").trim();
        const formato = cols[1].innerText.trim();
        const calidad = cols[2].innerText.trim();
        const audio = cols[3].innerText.trim();
        const tamano = cols[4].innerText.trim();
        const ruta = cols[5].innerText.trim();

        lineas.push(`${titulo}\t${formato}\t${calidad}\t${audio}\t${tamano}\t${ruta}`);

        const grupo = fila.getAttribute("data-grupo");
        const filaDet = document.getElementById("det_" + grupo);
        if (filaDet && filaDet.style.display !== "none") {
            filaDet.querySelectorAll("tbody > tr").forEach(sf => {
                if (sf.style.display === "none") return;
                const sc = sf.children;
                lineas.push(`   ↳ ${sc[0].innerText.trim()}\t${sc[1].innerText.trim()}\t${sc[2].innerText.trim()}\t${sc[3].innerText.trim()}\t${sc[4].innerText.trim()}\t${sc[5].innerText.trim()}`);
            });
        }
    });

    if (lineas.length <= 1) return;

    navigator.clipboard.writeText(lineas.join("\n")).then(() => {
        const btn = document.getElementById("btnCopiarDisco");
        if (btn) {
            const orig = btn.innerText;
            btn.innerText = "✅ ¡Copiado!";
            setTimeout(() => { btn.innerText = orig; }, 1800);
        }
    });
}

let ordenAscendente = true;
function ordenarTabla(columna, tipo) {
    const tbody = document.querySelector("#tabla > tbody");
    const filasPrincipales = Array.from(tbody.querySelectorAll("tr.fila-principal"));

    filasPrincipales.sort((a, b) => {
        const celdaA = a.children[columna];
        const celdaB = b.children[columna];

        let valA = tipo === 'numero' ? parseFloat(celdaA.getAttribute('data-valor')) || 0 : celdaA.innerText.toLowerCase();
        let valB = tipo === 'numero' ? parseFloat(celdaB.getAttribute('data-valor')) || 0 : celdaB.innerText.toLowerCase();

        if (valA < valB) return ordenAscendente ? -1 : 1;
        if (valA > valB) return ordenAscendente ? 1 : -1;
        return 0;
    });

    ordenAscendente = !ordenAscendente;
    filasPrincipales.forEach(fila => {
        const grupo = fila.getAttribute("data-grupo");
        const filaDet = document.getElementById("det_" + grupo);
        tbody.appendChild(fila);
        if (filaDet) tbody.appendChild(filaDet);
    });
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

let filtroFormatoQuesito = "";

const filtrarOriginal = filtrar;
filtrar = function () {
    filtrarOriginal();
    if (!filtroFormatoQuesito) return;

    const filasPrincipales = document.querySelectorAll("#tabla > tbody > tr.fila-principal");
    filasPrincipales.forEach(fila => {
        if (fila.style.display === "none") return;
        const fmt = fila.children[1].innerText.toLowerCase();
        const coincide = filtroFormatoQuesito === "otros"
            ? (!fmt.includes("mkv") && !fmt.includes("mp4") && !fmt.includes("avi"))
            : fmt.includes(filtroFormatoQuesito);

        if (!coincide) {
            fila.style.display = "none";
            const grupo = fila.getAttribute("data-grupo");
            const filaDet = document.getElementById("det_" + grupo);
            if (filaDet) filaDet.style.display = "none";
        }
    });
};

const limpiarOriginal = limpiarFiltrosDisco;
limpiarFiltrosDisco = function () {
    filtroFormatoQuesito = "";
    limpiarOriginal();
};

function filtrarDesdeQuesito(tipo, valor) {
    const selCal = document.getElementById("filtroCalidad");
    const selAud = document.getElementById("filtroAudio");

    if (tipo === "calidad" && selCal) {
        selCal.value = (selCal.value === valor) ? "" : valor;
    } else if (tipo === "idioma" && selAud) {
        if (valor === "Otros") {
            // Filtrar por los idiomas del desplegable que no están en el Top 3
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
    } else if (tipo === "formato") {
        const valLower = valor.toLowerCase();
        filtroFormatoQuesito = (filtroFormatoQuesito === valLower) ? "" : valLower;
    }

    filtrar();
    const barra = document.querySelector(".barra-filtros");
    if (barra) barra.scrollIntoView({ behavior: "smooth", block: "nearest" });
}

// === FILTRO POR CANALES Y 4º QUESITO ===
const filtrarConCanalesPrev = filtrar;
filtrar = function () {
    filtrarConCanalesPrev();
    const selCh = document.getElementById("filtroCanales");
    const qCh = selCh ? selCh.value.toLowerCase() : "";
    if (!qCh) return;

    document.querySelectorAll("#tabla > tbody > tr.fila-principal").forEach(fila => {
        if (fila.style.display === "none") return;
        const grupo = fila.getAttribute("data-grupo");
        const filaDet = document.getElementById("det_" + grupo);

        if (filaDet) {
            let algunEp = false;
            filaDet.querySelectorAll("tbody > tr").forEach(sf => {
                if (sf.style.display === "none") return;
                const chList = (sf.getAttribute("data-canales") || "").split(" / ").map(s => s.trim().toLowerCase());
                if (chList.includes(qCh)) {
                    algunEp = true;
                } else {
                    sf.style.display = "none";
                }
            });
            fila.style.display = algunEp ? "" : "none";
            if (!algunEp) filaDet.style.display = "none";
        } else {
            const chList = (fila.getAttribute("data-canales") || "").split(" / ").map(s => s.trim().toLowerCase());
            if (!chList.includes(qCh)) fila.style.display = "none";
        }
    });
};

const limpiarConCanalesPrev = limpiarFiltrosDisco;
limpiarFiltrosDisco = function () {
    const selCh = document.getElementById("filtroCanales");
    if (selCh) selCh.value = "";
    limpiarConCanalesPrev();
};

const quesitoPrevDisco = filtrarDesdeQuesito;
filtrarDesdeQuesito = function (tipo, valor) {
    if (tipo === "canales") {
        const selCh = document.getElementById("filtroCanales");
        if (selCh) selCh.value = (selCh.value === valor) ? "" : valor;
        filtrar();
        const barra = document.querySelector(".barra-filtros");
        if (barra) barra.scrollIntoView({ behavior: "smooth", block: "nearest" });
        return;
    }
    quesitoPrevDisco(tipo, valor);
};
// === FILTRO POR DÉCADAS / AÑOS ===
function cumpleRangoAnio(texto, filtroAnio) {
    if (!filtroAnio) return true;
    // Busca años entre 1920 y 2029 (evitando confundir 1080p, 720p, 2160p, x264, 2040 si es parte de código)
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

const filtrarConAnioPrev = filtrar;
filtrar = function () {
    filtrarConAnioPrev();
    const selAnio = document.getElementById("filtroAnio");
    const qAnio = selAnio ? selAnio.value : "";
    if (!qAnio) return;

    document.querySelectorAll("#tabla > tbody > tr.fila-principal").forEach(fila => {
        if (fila.style.display === "none") return;
        const grupo = fila.getAttribute("data-grupo");
        const filaDet = document.getElementById("det_" + grupo);

        if (filaDet) {
            let algunEp = false;
            filaDet.querySelectorAll("tbody > tr").forEach(sf => {
                if (sf.style.display === "none") return;
                if (cumpleRangoAnio(sf.innerText, qAnio)) {
                    algunEp = true;
                } else {
                    sf.style.display = "none";
                }
            });
            if (!algunEp && cumpleRangoAnio(fila.children[0].innerText + " " + fila.children[5].innerText, qAnio)) {
                algunEp = true;
                filaDet.querySelectorAll("tbody > tr").forEach(sf => sf.style.display = "");
            }
            fila.style.display = algunEp ? "" : "none";
            if (!algunEp) filaDet.style.display = "none";
        } else {
            const textoFila = fila.children[0].innerText + " " + fila.children[5].innerText;
            if (!cumpleRangoAnio(textoFila, qAnio)) fila.style.display = "none";
        }
    });
};

const limpiarConAnioPrev = limpiarFiltrosDisco;
limpiarFiltrosDisco = function () {
    const selAnio = document.getElementById("filtroAnio");
    if (selAnio) selAnio.value = "";
    limpiarConAnioPrev();
};

// === FILTRO RAPIDO v2 (indice precalculado + una sola pasada + debounce; canales, codec y subtitulos) ===
let _idxFiltro = null;
let _tFiltro = null;
let _principalesOtros = { canales: [], codec: [], calidad: [] };

function _lista(v) {
    return (v || "").toLowerCase().split(" / ").map(s => s.trim()).filter(s => s !== "");
}

function _vsel(id) {
    const el = document.getElementById(id);
    return el ? el.value.toLowerCase() : "";
}

function _okLista(arr, q, principales) {
    if (q === "") return true;
    if (q === "__otros__") return arr.some(t => t !== "-" && !principales.includes(t));
    return arr.includes(q);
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

function _preparar(el) {
    return {
        el: el,
        texto: el.textContent.toLowerCase(),
        cal: (el.getAttribute("data-calidad") || "").toLowerCase(),
        aud: _lista(el.getAttribute("data-audio")),
        can: _lista(el.getAttribute("data-canales")),
        cod: _lista(el.getAttribute("data-codec")),
        sub: _lista(el.getAttribute("data-subs"))
    };
}

function construirIndiceFiltro() {
    const filas = [];
    document.querySelectorAll("#tabla > tbody > tr.fila-principal").forEach(fila => {
        const grupo = fila.getAttribute("data-grupo");
        const det = document.getElementById("det_" + grupo);
        const c = fila.children;
        const f = _preparar(fila);
        f.det = det;
        f.btn = det ? document.getElementById("btn_" + grupo) : null;
        f.fmt = c[1].textContent.toLowerCase();
        f.textoAnio = c[0].textContent + " " + c[5].textContent;
        f.eps = [];
        if (det) {
            det.querySelectorAll("tbody > tr").forEach(sf => f.eps.push(_preparar(sf)));
        }
        filas.push(f);
    });
    return filas;
}

function setDisp(el, v) {
    if (el && el.style.display !== v) el.style.display = v;
}

function filtrarRapido() {
    if (!_idxFiltro) _idxFiltro = construirIndiceFiltro();

    const qTexto = document.getElementById("buscador").value.trim().toLowerCase();
    const qCal = _vsel("filtroCalidad");
    const qAud = _vsel("filtroAudio");
    const qCh = _vsel("filtroCanales");
    const qCod = _vsel("filtroCodec");
    const qSub = _vsel("filtroSubs");
    const selAnio = document.getElementById("filtroAnio");
    const qAnio = selAnio ? selAnio.value : "";
    const hayFiltroActivo = qTexto.length > 0 || qCal !== "" || qAud !== "";
    const prCan = _principalesOtros.canales;
    const prCod = _principalesOtros.codec;

    const cumple = (o) =>
        (qTexto === "" || o.texto.includes(qTexto)) &&
        _okCalidad(o.cal, qCal) &&
        (qAud === "" || o.aud.includes(qAud)) &&
        _okLista(o.can, qCh, prCan) &&
        _okLista(o.cod, qCod, prCod) &&
        _okLista(o.sub, qSub, []);

    for (const f of _idxFiltro) {
        const coincidePrincipal = cumple(f);
        let mostrar;

        if (f.det) {
            let anioEp = null;
            if (qAnio && f.eps.length) {
                anioEp = f.eps.map(e => cumpleRangoAnio(e.texto, qAnio));
                if (!anioEp.some(Boolean) && cumpleRangoAnio(f.textoAnio, qAnio)) {
                    anioEp = anioEp.map(() => true);
                }
            }
            let algunEp = false;
            for (let i = 0; i < f.eps.length; i++) {
                const e = f.eps[i];
                let ok = cumple(e);
                if (ok && anioEp && !anioEp[i]) ok = false;
                setDisp(e.el, ok ? "" : "none");
                if (ok) algunEp = true;
            }
            mostrar = algunEp;
        } else {
            mostrar = coincidePrincipal;
            if (mostrar && qAnio && !cumpleRangoAnio(f.textoAnio, qAnio)) mostrar = false;
        }

        if (mostrar && filtroFormatoQuesito) {
            const coincideFmt = filtroFormatoQuesito === "otros"
                ? (!f.fmt.includes("mkv") && !f.fmt.includes("mp4") && !f.fmt.includes("avi"))
                : f.fmt.includes(filtroFormatoQuesito);
            if (!coincideFmt) mostrar = false;
        }

        setDisp(f.el, mostrar ? "" : "none");

        if (f.det) {
            if (!mostrar) {
                setDisp(f.det, "none");
                if (f.btn) f.btn.innerText = "+";
            } else if (hayFiltroActivo && !coincidePrincipal) {
                setDisp(f.det, "table-row");
                if (f.btn) f.btn.innerText = "-";
            }
        }
    }
}

function filtrarDebounce() {
    clearTimeout(_tFiltro);
    _tFiltro = setTimeout(filtrarRapido, 180);
}

filtrar = filtrarRapido;

(function () {
    const inp = document.getElementById("buscador");
    if (inp) {
        inp.removeAttribute("onkeyup");
        inp.addEventListener("input", filtrarDebounce);
    }
})();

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

// Desplegables nuevos: codec y subtitulos
(function () {
    const barra = document.querySelector(".barra-filtros");
    if (!barra) return;
    const refLimpiar = barra.querySelector('button[onclick="limpiarFiltrosDisco()"]');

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
        sel.addEventListener("change", function () { filtrar(); });
        barra.insertBefore(sel, refLimpiar);
    };

    const codecs = new Map();
    document.querySelectorAll("#tabla tr[data-codec]").forEach(function (tr) {
        (tr.getAttribute("data-codec") || "").split(" / ").forEach(function (x) {
            const t = x.trim();
            if (t && t !== "-") codecs.set(t.toLowerCase(), t);
        });
    });
    const opcCodec = [["", "\uD83C\uDF9E Todos los c\u00F3decs"]];
    Array.from(codecs.values()).sort(function (a, b) { return a.localeCompare(b); }).forEach(function (c) { opcCodec.push([c, c]); });
    crearSelect("filtroCodec", opcCodec);
    crearSelect("filtroSubs", [
        ["", "\uD83D\uDCAC Todos los subt\u00EDtulos"],
        ["Integrados", "Integrados"],
        ["Separados", "Separados"],
        ["Quemados", "Quemados"],
        ["No", "Sin subt\u00EDtulos"]
    ]);
})();

limpiarFiltrosDisco = function () {
    filtroFormatoQuesito = "";
    ["buscador", "filtroCalidad", "filtroAudio", "filtroCanales", "filtroAnio", "filtroCodec", "filtroSubs"].forEach(function (id) {
        const el = document.getElementById(id);
        if (el) el.value = "";
    });
    filtrar();
};

filtrarDesdeQuesito = function (tipo, valor) {
    const alternar = function (id, v) {
        const el = document.getElementById(id);
        if (el) el.value = (el.value === v) ? "" : v;
    };

    if (tipo === "calidad") {
        activarQuesitoLista("calidad", "filtroCalidad", valor);
    } else if (tipo === "idioma") {
        const selAud = document.getElementById("filtroAudio");
        if (selAud) {
            if (valor === "Otros") {
                const top = principalesDeQuesito("idioma");
                const resto = Array.from(selAud.options).map(o => o.value).filter(v => v && !top.includes(v.toLowerCase()));
                selAud.value = resto.length > 0 ? resto[0] : "";
            } else {
                alternar("filtroAudio", valor);
            }
        }
    } else if (tipo === "formato") {
        const valLower = valor.toLowerCase();
        filtroFormatoQuesito = (filtroFormatoQuesito === valLower) ? "" : valLower;
    } else if (tipo === "canales") {
        activarQuesitoLista("canales", "filtroCanales", valor);
    } else if (tipo === "codec") {
        activarQuesitoLista("codec", "filtroCodec", valor);
    } else if (tipo === "subtitulos") {
        alternar("filtroSubs", valor);
    }

    filtrar();
    const barra = document.querySelector(".barra-filtros");
    if (barra) barra.scrollIntoView({ behavior: "smooth", block: "nearest" });
};
