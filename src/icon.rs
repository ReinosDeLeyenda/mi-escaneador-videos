use eframe::egui::IconData;

pub fn generar_icono_claqueta() -> IconData {
    let size = 64_usize;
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

            set_pixel(x, y, 15, 23, 42, 255);

            if (14..50).contains(&x) && (24..50).contains(&y) {
                set_pixel(x, y, 37, 99, 235, 255);
            }
            if (14..50).contains(&x) && (15..23).contains(&y) {
                if ((x + y) / 6) % 2 == 0 {
                    set_pixel(x, y, 248, 250, 252, 255);
                } else {
                    set_pixel(x, y, 59, 130, 246, 255);
                }
            }
            if (27..41).contains(&x) && (30..44).contains(&y) {
                let rel_x = (x - 27) as f32;
                let rel_y = (y as f32 - 36.5).abs();
                if rel_y <= (13.0 - rel_x) * 0.55 {
                    set_pixel(x, y, 255, 255, 255, 255);
                }
            }
        }
    }

    IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}
