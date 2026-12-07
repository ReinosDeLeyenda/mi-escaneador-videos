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

function filtrar() {
    const filtro = document.getElementById("buscador").value.toLowerCase();
    const filasPrincipales = document.querySelectorAll("#tabla > tbody > tr.fila-principal");
    filasPrincipales.forEach(fila => {
        const grupo = fila.getAttribute("data-grupo");
        const filaDet = document.getElementById("det_" + grupo);
        const textoPrincipal = fila.innerText.toLowerCase();
        const textoDet = filaDet ? filaDet.innerText.toLowerCase() : "";
        const coincide = textoPrincipal.includes(filtro) || textoDet.includes(filtro);

        fila.style.display = coincide ? "" : "none";
        if (filaDet) {
            if (!coincide) {
                filaDet.style.display = "none";
                const btn = document.getElementById("btn_" + grupo);
                if (btn) btn.innerText = "+";
            } else if (filtro.length > 0 && !textoPrincipal.includes(filtro)) {
                filaDet.style.display = "table-row";
                const btn = document.getElementById("btn_" + grupo);
                if (btn) btn.innerText = "-";
            }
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
