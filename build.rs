use std::env;
use std::fs;
use std::path::PathBuf;

fn generar_rgba_claqueta(size: usize) -> Vec<u8> {
    let mut rgba = vec![0_u8; size * size * 4];
    let s = size as f32;
    let escala = s / 64.0;

    let mut set_pixel = |x: usize, y: usize, r: u8, g: u8, b: u8, a: u8| {
        if x < size && y < size {
            let idx = (y * size + x) * 4;
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = a;
        }
    };

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 / escala;
            let fy = y as f32 / escala;

            // Fondo cuadrado redondeado proporcional a 64x64
            let dx = (fx - 31.5).abs() - 18.0;
            let dy = (fy - 31.5).abs() - 18.0;
            let dist_borde = dx.max(0.0).hypot(dy.max(0.0)) + dx.min(0.0).max(dy.min(0.0));
            if dist_borde > 13.5 {
                continue;
            }

            // Fondo azul pizarra oscuro (#0F172A)
            set_pixel(x, y, 15, 23, 42, 255);

            // Cuerpo de la claqueta
            if (14.0..50.0).contains(&fx) && (24.0..50.0).contains(&fy) {
                set_pixel(x, y, 37, 99, 235, 255);
            }
            // Barra superior con franjas diagonales
            if (14.0..50.0).contains(&fx) && (15.0..23.0).contains(&fy) {
                if (((fx + fy) / 6.0).floor() as i32) % 2 == 0 {
                    set_pixel(x, y, 248, 250, 252, 255);
                } else {
                    set_pixel(x, y, 59, 130, 246, 255);
                }
            }
            // Triángulo Play blanco en el centro
            if (27.0..41.0).contains(&fx) && (30.0..44.0).contains(&fy) {
                let rel_x = fx - 27.0;
                let rel_y = (fy - 36.5).abs();
                if rel_y <= (13.0 - rel_x) * 0.55 {
                    set_pixel(x, y, 255, 255, 255, 255);
                }
            }
        }
    }
    rgba
}

fn construir_entrada_bmp(size: u32, rgba: &[u8]) -> Vec<u8> {
    let mut dib = Vec::new();
    let xor_size = size * size * 4;
    let and_row_bytes = ((size + 31) / 32) * 4;
    let and_size = and_row_bytes * size;

    // BITMAPINFOHEADER (40 bytes)
    dib.extend_from_slice(&40_u32.to_le_bytes());
    dib.extend_from_slice(&(size as i32).to_le_bytes());
    dib.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    dib.extend_from_slice(&1_u16.to_le_bytes());
    dib.extend_from_slice(&32_u16.to_le_bytes());
    dib.extend_from_slice(&0_u32.to_le_bytes());
    dib.extend_from_slice(&(xor_size + and_size).to_le_bytes());
    dib.extend_from_slice(&0_i32.to_le_bytes());
    dib.extend_from_slice(&0_i32.to_le_bytes());
    dib.extend_from_slice(&0_u32.to_le_bytes());
    dib.extend_from_slice(&0_u32.to_le_bytes());

    // Píxeles BGRA de abajo hacia arriba
    for y in (0..size as usize).rev() {
        for x in 0..size as usize {
            let idx = (y * size as usize + x) * 4;
            dib.push(rgba[idx + 2]); // B
            dib.push(rgba[idx + 1]); // G
            dib.push(rgba[idx]);     // R
            dib.push(rgba[idx + 3]); // A
        }
    }

    // Máscara AND vacía
    dib.resize(dib.len() + and_size as usize, 0);
    dib
}

fn construir_ico_multires(tamanos: &[u32]) -> Vec<u8> {
    let count = tamanos.len() as u16;
    let mut ico = Vec::new();

    // Cabecera ICONDIR (6 bytes)
    ico.extend_from_slice(&0_u16.to_le_bytes());
    ico.extend_from_slice(&1_u16.to_le_bytes());
    ico.extend_from_slice(&count.to_le_bytes());

    let mut imagenes_dib: Vec<Vec<u8>> = Vec::with_capacity(tamanos.len());
    for &sz in tamanos {
        let rgba = generar_rgba_claqueta(sz as usize);
        imagenes_dib.push(construir_entrada_bmp(sz, &rgba));
    }

    let mut offset_actual = 6_u32 + (16_u32 * tamanos.len() as u32);

    // Directorio de entradas (16 bytes por tamaño)
    for (i, &sz) in tamanos.iter().enumerate() {
        let dim_byte = if sz >= 256 { 0_u8 } else { sz as u8 };
        let bytes_len = imagenes_dib[i].len() as u32;

        ico.push(dim_byte);
        ico.push(dim_byte);
        ico.push(0);
        ico.push(0);
        ico.extend_from_slice(&1_u16.to_le_bytes());
        ico.extend_from_slice(&32_u16.to_le_bytes());
        ico.extend_from_slice(&bytes_len.to_le_bytes());
        ico.extend_from_slice(&offset_actual.to_le_bytes());

        offset_actual += bytes_len;
    }

    // Datos de cada imagen
    for dib in imagenes_dib {
        ico.extend_from_slice(&dib);
    }

    ico
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
        let ico_path = out_dir.join("claqueta.ico");

        // Incluir 16, 32, 48, 64 y 256 px para que Windows lo muestre grande en todas las vistas
        let ico_bytes = construir_ico_multires(&[16, 32, 48, 64, 256]);
        fs::write(&ico_path, ico_bytes).expect("No se pudo escribir claqueta.ico");

        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico_path.to_str().unwrap());
        res.compile().expect("Error al incrustar el icono en Windows");
    }
}
