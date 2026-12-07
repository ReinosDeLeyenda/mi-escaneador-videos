use std::env;
use std::fs;
use std::path::PathBuf;

fn generar_rgba_claqueta(size: usize) -> Vec<u8> {
    let mut rgba = vec![0_u8; size * size * 4];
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
            let fx = x as f32;
            let fy = y as f32;
            let dx = (fx - 31.5).abs() - 18.0;
            let dy = (fy - 31.5).abs() - 18.0;
            let dist_borde = dx.max(0.0).hypot(dy.max(0.0)) + dx.min(0.0).max(dy.min(0.0));
            if dist_borde > 13.5 {
                continue;
            }

            // Fondo azul pizarra oscuro (#0F172A)
            set_pixel(x, y, 15, 23, 42, 255);

            // Cuerpo de la claqueta
            if (14..50).contains(&x) && (24..50).contains(&y) {
                set_pixel(x, y, 37, 99, 235, 255);
            }
            // Barra superior con franjas diagonales
            if (14..50).contains(&x) && (15..23).contains(&y) {
                if ((x + y) / 6) % 2 == 0 {
                    set_pixel(x, y, 248, 250, 252, 255);
                } else {
                    set_pixel(x, y, 59, 130, 246, 255);
                }
            }
            // Triángulo Play blanco en el centro
            if (27..41).contains(&x) && (30..44).contains(&y) {
                let rel_x = (x - 27) as f32;
                let rel_y = (y as f32 - 36.5).abs();
                if rel_y <= (13.0 - rel_x) * 0.55 {
                    set_pixel(x, y, 255, 255, 255, 255);
                }
            }
        }
    }
    rgba
}

fn construir_ico_bmp(size: u32, rgba: &[u8]) -> Vec<u8> {
    let mut ico = Vec::new();
    // Cabecera ICONDIR (6 bytes)
    ico.extend_from_slice(&0_u16.to_le_bytes()); // Reservado
    ico.extend_from_slice(&1_u16.to_le_bytes()); // Tipo: 1 = ICO
    ico.extend_from_slice(&1_u16.to_le_bytes()); // 1 imagen

    let xor_size = size * size * 4;
    let and_row_bytes = ((size + 31) / 32) * 4;
    let and_size = and_row_bytes * size;
    let dib_size = 40 + xor_size + and_size;

    // Entrada ICONDIRENTRY (16 bytes)
    ico.push(size as u8);
    ico.push(size as u8);
    ico.push(0); // Paleta
    ico.push(0); // Reservado
    ico.extend_from_slice(&1_u16.to_le_bytes()); // Planos de color
    ico.extend_from_slice(&32_u16.to_le_bytes()); // 32 bpp
    ico.extend_from_slice(&dib_size.to_le_bytes());
    ico.extend_from_slice(&22_u32.to_le_bytes()); // Offset de datos (6 + 16)

    // Cabecera BITMAPINFOHEADER (40 bytes)
    ico.extend_from_slice(&40_u32.to_le_bytes());
    ico.extend_from_slice(&(size as i32).to_le_bytes());
    ico.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // Alto * 2 en ICO
    ico.extend_from_slice(&1_u16.to_le_bytes());
    ico.extend_from_slice(&32_u16.to_le_bytes());
    ico.extend_from_slice(&0_u32.to_le_bytes()); // BI_RGB
    ico.extend_from_slice(&(xor_size + and_size).to_le_bytes());
    ico.extend_from_slice(&0_i32.to_le_bytes());
    ico.extend_from_slice(&0_i32.to_le_bytes());
    ico.extend_from_slice(&0_u32.to_le_bytes());
    ico.extend_from_slice(&0_u32.to_le_bytes());

    // Píxeles BGRA de abajo hacia arriba
    for y in (0..size as usize).rev() {
        for x in 0..size as usize {
            let idx = (y * size as usize + x) * 4;
            ico.push(rgba[idx + 2]); // B
            ico.push(rgba[idx + 1]); // G
            ico.push(rgba[idx]);     // R
            ico.push(rgba[idx + 3]); // A
        }
    }

    // Máscara AND vacía (ceros)
    ico.resize(ico.len() + and_size as usize, 0);
    ico
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
        let ico_path = out_dir.join("claqueta.ico");

        let rgba = generar_rgba_claqueta(64);
        let ico_bytes = construir_ico_bmp(64, &rgba);
        fs::write(&ico_path, ico_bytes).expect("No se pudo escribir claqueta.ico");

        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico_path.to_str().unwrap());
        res.compile().expect("Error al incrustar el icono en Windows");
    }
}
