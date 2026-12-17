//! Icône de l'application, dessinée par code.
//!
//! Aucun fichier image n'est nécessaire au lancement : la même fonction sert
//! pour l'icône de la fenêtre, celle de la zone de notification et le logo de
//! la barre latérale. Le rendu se fait par échantillonnage (distance signée +
//! suréchantillonnage) pour des bords nets à toutes les tailles.

/// Icône en pixels RGBA (alpha non prémultiplié).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconRgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

fn sd_rounded_rect(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) -> f32 {
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let hx = (x1 - x0) * 0.5 - radius;
    let hy = (y1 - y0) * 0.5 - radius;
    let qx = (px - cx).abs() - hx;
    let qy = (py - cy).abs() - hy;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - radius
}

fn dist_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let abx = bx - ax;
    let aby = by - ay;
    let len2 = abx * abx + aby * aby;
    let t = if len2 <= f32::EPSILON {
        0.0
    } else {
        (((px - ax) * abx + (py - ay) * aby) / len2).clamp(0.0, 1.0)
    };
    let qx = ax + abx * t;
    let qy = ay + aby * t;
    ((px - qx).powi(2) + (py - qy).powi(2)).sqrt()
}

/// Distance signée à un polygone (négative à l'intérieur).
fn sd_polygon(px: f32, py: f32, points: &[(f32, f32)]) -> f32 {
    let mut inside = false;
    let mut min_dist = f32::MAX;
    let n = points.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = points[i];
        let (xj, yj) = points[j];
        let crosses = (yi > py) != (yj > py);
        if crosses {
            let x_at = (xj - xi) * (py - yi) / (yj - yi) + xi;
            if px < x_at {
                inside = !inside;
            }
        }
        min_dist = min_dist.min(dist_segment(px, py, xi, yi, xj, yj));
        j = i;
    }
    if inside { -min_dist } else { min_dist }
}

fn dist_polyline(px: f32, py: f32, points: &[(f32, f32)]) -> f32 {
    let mut best = f32::MAX;
    for pair in points.windows(2) {
        let (ax, ay) = pair[0];
        let (bx, by) = pair[1];
        best = best.min(dist_segment(px, py, ax, ay, bx, by));
    }
    best
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn over(dst: &mut [f32; 4], color: [f32; 3], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let out_a = a + dst[3] * (1.0 - a);
    if out_a <= 0.0 {
        return;
    }
    for channel in 0..3 {
        dst[channel] = (color[channel] * a + dst[channel] * dst[3] * (1.0 - a)) / out_a;
    }
    dst[3] = out_a;
}

fn bezier(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), steps: usize) -> Vec<(f32, f32)> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            (
                u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0,
                u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1,
            )
        })
        .collect()
}

/// Couleur d'un point échantillonné (coordonnées normalisées 0..1).
fn sample(u: f32, v: f32) -> [f32; 4] {
    let mut color = [0.0f32, 0.0, 0.0, 0.0];

    // 1. Fond : carré arrondi avec dégradé indigo → violet.
    let inside_bg = sd_rounded_rect(u, v, 0.035, 0.035, 0.965, 0.965, 0.215);
    if inside_bg <= 0.0 {
        let t = ((u + v) * 0.5 - 0.1).clamp(0.0, 1.0);
        let mut base = mix([0.298, 0.302, 0.863], [0.478, 0.243, 0.867], t);
        // Halo turquoise discret en bas à droite.
        let dn = dist_segment(u, v, 0.70, 0.84, 1.0, 0.84);
        let glow = (1.0 - (dn / 0.42).clamp(0.0, 1.0)).powf(2.0) * 0.42;
        base = mix(base, [0.051, 0.580, 0.533], glow);
        // Léger éclaircissement en haut à gauche.
        let dl = ((u - 0.18).powi(2) + (v - 0.14).powi(2)).sqrt();
        let light = (1.0 - (dl / 0.45).clamp(0.0, 1.0)).powf(2.0) * 0.20;
        base = mix(base, [0.56, 0.58, 1.0], light);
        over(&mut color, base, 1.0);
    }

    // 2. Haut-parleur blanc.
    let white = [1.0, 1.0, 1.0];
    let body = sd_rounded_rect(u, v, 0.155, 0.415, 0.265, 0.585, 0.028);
    let cone = sd_polygon(
        u,
        v,
        &[
            (0.25, 0.43),
            (0.415, 0.265),
            (0.415, 0.735),
            (0.25, 0.57),
        ],
    );
    if body.min(cone) <= 0.0 {
        over(&mut color, white, 1.0);
    }

    // 3. Deux chemins audio qui se séparent vers deux appareils.
    let line_half = 0.023;
    let top_path = bezier((0.40, 0.44), (0.555, 0.44), (0.575, 0.325), (0.745, 0.325), 28);
    let bottom_path = bezier((0.40, 0.56), (0.555, 0.56), (0.575, 0.675), (0.745, 0.675), 28);
    if dist_polyline(u, v, &top_path) <= line_half || dist_polyline(u, v, &bottom_path) <= line_half {
        over(&mut color, white, 1.0);
    }

    // 4. Pastilles aux extrémités : turquoise en haut, lavande en bas.
    let dot_top = ((u - 0.765).powi(2) + (v - 0.325).powi(2)).sqrt();
    let dot_bottom = ((u - 0.765).powi(2) + (v - 0.675).powi(2)).sqrt();
    if dot_top <= 0.098 || dot_bottom <= 0.098 {
        over(&mut color, white, 1.0);
    }
    if dot_top <= 0.068 {
        over(&mut color, [0.176, 0.831, 0.749], 1.0);
    }
    if dot_bottom <= 0.068 {
        over(&mut color, [0.765, 0.714, 0.992], 1.0);
    }

    color
}

/// Rend l'icône de l'application à la taille demandée (pixels RGBA non prémultipliés).
pub fn render_icon(size: u32) -> IconRgba {
    let size = size.max(1);
    let mut pixels = vec![0u8; (size as usize) * (size as usize) * 4];
    let samples = if size >= 96 { 3 } else { 4 };
    let inv = 1.0 / (size as f32);
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..samples {
                for sx in 0..samples {
                    let u = (x as f32 + (sx as f32 + 0.5) / samples as f32) * inv;
                    let v = (y as f32 + (sy as f32 + 0.5) / samples as f32) * inv;
                    let c = sample(u, v);
                    // Accumulation en alpha prémultiplié.
                    for ch in 0..3 {
                        acc[ch] += c[ch] * c[3];
                    }
                    acc[3] += c[3];
                }
            }
            let total = (samples * samples) as f32;
            let alpha = acc[3] / total;
            let idx = ((y as usize) * (size as usize) + (x as usize)) * 4;
            if alpha > 0.0 {
                for ch in 0..3 {
                    pixels[idx + ch] = ((acc[ch] / acc[3]).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                pixels[idx + 3] = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    IconRgba {
        width: size,
        height: size,
        pixels,
    }
}
