//! The Helix pixel-art sunset of openhelix.dev, ported from `packages/shared/src/sunset.ts`
//! (itself the website's `pixel-sunset.ts`), and drawn as a texture with crisp pixels.
//! The Sunset theme keeps the website's colours; the others repaint the scene with theirs.

use crate::theme::{self, Tint};
use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};

type Rgb = [u8; 3];

const fn hex(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}
/// The scene's colours: the sky from top to horizon, the sun from top to bottom, and the
/// hills from far to near.
pub struct Colors {
    pub sky: [Rgb; 6],
    sun: [Rgb; 4],
    hills: [Rgb; 3],
}

const CREAM: Rgb = hex(0xfaf6ed);
const SUNSET: Colors = Colors {
    sky: [
        hex(0x322921),
        hex(0x5c3223),
        hex(0x863b24),
        hex(0x9c452a),
        hex(0xb24e30),
        hex(0xdcafa2),
    ],
    sun: [CREAM, CREAM, hex(0xecd3cb), hex(0xdcafa2)],
    hills: [hex(0x583122), hex(0x432d22), hex(0x322921)],
};

impl Colors {
    pub fn of(tint: Tint) -> Colors {
        if tint == Tint::Sunset {
            return SUNSET;
        }
        let [dark, light] = tint.palettes();
        let rgb = |c: Color32| [c.r(), c.g(), c.b()];
        let (night, deep) = (rgb(dark.panel), rgb(dark.selected));
        let (hover, accent) = (rgb(dark.accent_hover), rgb(dark.accent));
        let pale = rgb(light.selected);
        // The theme's own "blush": the glow along the horizon.
        let glow = mix(rgb(dark.highlight), pale, 0.4);
        Colors {
            sky: [night, deep, hover, mix(hover, accent, 0.5), accent, glow],
            sun: [CREAM, CREAM, pale, glow],
            hills: [mix(deep, night, 0.1), mix(deep, night, 0.55), night],
        }
    }
}

const STARS: [Rgb; 2] = [hex(0x918f89), hex(0xfaf6ed)];
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
/// Clouds: height (0..1), width (share of the scene), speed (pixels a second), start.
const CLOUDS: [(f64, f64, f64, f64); 4] = [
    (0.42, 0.22, 1.2, 0.1),
    (0.55, 0.16, 2.0, 0.55),
    (0.66, 0.26, 3.0, 0.8),
    (0.3, 0.12, 0.8, 0.35),
];

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    std::array::from_fn(|i| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * t).round() as u8)
}
fn at<T: Copy>(list: &[T], i: i64) -> T {
    list[i.clamp(0, list.len() as i64 - 1) as usize]
}
fn noise1(x: f64, seed: f64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let hash = |n: f64| {
        let v = ((n + seed) * 127.1).sin() * 43758.5453;
        v - v.floor()
    };
    let u = f * f * (3.0 - 2.0 * f);
    hash(i) * (1.0 - u) + hash(i + 1.0) * u
}

#[derive(Clone, Copy)]
pub struct Options {
    pub horizon: f64,
    pub sun_x: f64,
    pub sun_r: f64,
    pub stars: f64,
}

/// Where the sun sits at this local hour: rising on the left at 6:00, setting on the right
/// at 20:00, with more stars at night (`sunForHour` of the shared package).
pub fn for_hour(hour: u32, horizon: f64, sun_r: f64) -> Options {
    let day = ((hour as f64 - 6.0) / 14.0).clamp(0.0, 1.0);
    let night = !(6..20).contains(&hour);
    Options {
        horizon,
        sun_x: 0.12 + day * 0.76,
        sun_r,
        stars: if night { 0.003 } else { 0.0006 },
    }
}

/// The scene, `w` × `h` logical pixels (`sunsetPixels` of the shared package).
/// The scene at animation `step` (8 steps a second; 0 for a still picture).
pub fn pixels(w: usize, h: usize, o: Options, step: u64, colors: &Colors) -> Vec<Rgb> {
    let Colors { sky, sun, hills } = colors;
    let mut data = vec![[0u8; 3]; w * h];
    if w == 0 || h == 0 {
        return data;
    }
    let (wi, hi) = (w as i64, h as i64);
    let horizon = (h as f64 * o.horizon).floor() as i64;
    let sun_x = (w as f64 * o.sun_x).floor() as i64;
    let sun_r = ((w.min(h) as f64 * o.sun_r).floor() as i64).max(4);
    let mut put = |x: i64, y: i64, c: Rgb| {
        if x >= 0 && y >= 0 && x < wi && y < hi {
            data[(y * wi + x) as usize] = c;
        }
    };
    // 1. Sky: a gradient in 4 quantised steps per band, Bayer-dithered.
    for y in 0..hi {
        for x in 0..wi {
            let t = ((y as f64 / horizon as f64 - 0.32) / 0.68).clamp(0.0, 1.0)
                * (sky.len() - 1) as f64;
            let i = (t.floor() as i64).min(sky.len() as i64 - 2);
            let f = t - i as f64;
            let dither = (BAYER[(y % 4) as usize][(x % 4) as usize] as f64 + 0.5) / 16.0;
            let q = ((f * 4.0 + dither).floor()).clamp(0.0, 4.0) / 4.0;
            put(x, y, mix(at(sky, i), at(sky, i + 1), q));
        }
    }
    // 2. Stars: sparse, mostly dim, a few warm.
    let mut s: i64 = 3;
    let mut random = || {
        s = (s * 48271) % 2147483647;
        s as f64 / 2147483647.0
    };
    let count = (w * h) as f64 * o.stars;
    let mut k = 0.0;
    while k < count {
        let x = (random() * w as f64).floor() as i64;
        let y = (random() * horizon as f64 * 0.6).floor() as i64;
        let warm = random() > 0.9;
        // Each star dims now and then, on its own rhythm.
        let twinkle = noise1(step as f64 / 5.0 + k * 7.3, 17.0) > 0.72;
        if !twinkle {
            put(x, y, STARS[warm as usize]);
        }
        k += 1.0;
    }
    // 3. Sun: a half disc, its horizontal cuts thickening toward the bottom.
    for y in horizon - sun_r..horizon + (sun_r as f64 * 0.35).floor() as i64 {
        let dy = (y - horizon) as f64;
        let r = sun_r as f64;
        let rr = (r * r
            - if dy < 0.0 {
                dy * dy
            } else {
                (dy * 0.6).powi(2)
            })
        .max(0.0)
        .sqrt();
        let rel = (y - (horizon - sun_r)) as f64 / (r * 1.35);
        let gap = ((6.0 - rel * 4.0).round() as i64).max(3);
        // The cuts across the sun rise slowly, one pixel every few steps.
        if rel > 0.55 && (y + (step / 3) as i64).rem_euclid(gap) == 0 {
            continue;
        }
        let color = at(sun, (rel * 4.0).floor() as i64);
        let mut x = (sun_x as f64 - rr).floor() as i64;
        while x as f64 <= sun_x as f64 + rr {
            put(x, y, color);
            x += 1;
        }
    }
    // 4. Clouds: rounded pixel puffs on two layers, the far one slower, looping around.
    for (n, &(cy, cw, speed, seed)) in CLOUDS.iter().enumerate() {
        let cloud_w = (w as f64 * cw).max(14.0);
        let travel = w as f64 + cloud_w * 2.0;
        let x0 = ((seed * travel + step as f64 * speed / 8.0) % travel - cloud_w).floor() as i64;
        let y0 = (h as f64 * cy).floor() as i64;
        let height = (cloud_w * 0.4).max(4.0) as i64;
        for dx in 0..cloud_w as i64 {
            // Height of the puff over this column: three bumps, a flat bottom.
            let u = dx as f64 / cloud_w;
            let bump = [(0.28, 0.55), (0.55, 1.0), (0.78, 0.7)]
                .iter()
                .map(|(c, a)| a * (1.0 - ((u - c) / 0.26).powi(2)).max(0.0).sqrt())
                .fold(0.0, f64::max);
            let top = (height as f64 * bump).round() as i64;
            for dy in 0..top {
                let y = y0 - dy;
                let shade = if dy == top - 1 {
                    mix(sun[2], sky[5], 0.3)
                } else if dy == 0 {
                    mix(sky[3], sky[2], 0.5)
                } else {
                    mix(sky[4], sky[5], 0.35 + 0.1 * n as f64)
                };
                put(x0 + dx, y, shade);
            }
        }
    }
    // 5. Hills: three stepped-noise silhouettes, small trees on the nearest one.
    for (layer, color) in hills.iter().enumerate() {
        let l = layer as i64;
        let base = horizon + (h as f64 * (0.02 + layer as f64 * 0.07)).floor() as i64;
        let amplitude = h as f64 * (0.06 + layer as f64 * 0.03);
        for x in 0..wi {
            let step = (x / (3 + l)) * (3 + l);
            let top = (base as f64
                - noise1(
                    step as f64 / (14.0 + layer as f64 * 6.0),
                    layer as f64 * 11.0,
                ) * amplitude)
                .floor() as i64;
            for y in top.max(0)..hi {
                put(x, y, *color);
            }
            if layer == 2 && noise1(x as f64 / 3.0, 99.0) > 0.92 {
                for y in top - 6..top {
                    put(x, y, *color);
                }
                put(x - 1, top - 4, *color);
                put(x + 1, top - 4, *color);
            }
        }
    }
    data
}

/// The scene as a texture of `size` points, in logical pixels of `pixel` points, at the
/// current step of its animation (still when animations are off).
pub fn texture(
    ctx: &egui::Context,
    size: egui::Vec2,
    pixel: f32,
    horizon: f64,
    sun_r: f64,
    blur: usize,
) -> TextureHandle {
    let hour = chrono::Timelike::hour(&chrono::Local::now());
    let (w, h) = (
        (size.x / pixel).ceil().max(1.0) as usize,
        (size.y / pixel).ceil().max(1.0) as usize,
    );
    let moving = crate::motion::enabled();
    let step = if moving {
        (ctx.input(|i| i.time) * 8.0) as u64
    } else {
        0
    };
    let key = egui::Id::unique((
        "sunset",
        w,
        h,
        (horizon * 100.0) as i32,
        (sun_r * 100.0) as i32,
        blur,
    ));
    let tint = theme::tint();
    let cached = ctx.data(|d| d.get_temp::<(TextureHandle, u64, u32, Tint)>(key));
    if moving {
        ctx.request_repaint_after(std::time::Duration::from_millis(125));
    }
    if let Some((t, s, hr, last)) = &cached
        && *s == step
        && *hr == hour
        && *last == tint
    {
        return t.clone();
    }
    let mut px = pixels(
        w,
        h,
        for_hour(hour, horizon, sun_r),
        step,
        &Colors::of(tint),
    );
    blur_box(&mut px, w, h, blur);
    // Blurred, the pixels are smoothed too; sharp, they stay square.
    let filter = if blur > 0 {
        TextureOptions::LINEAR
    } else {
        TextureOptions::NEAREST
    };
    let image = ColorImage::new(
        [w, h],
        px.into_iter()
            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
            .collect(),
    );
    let t = match cached {
        Some((mut t, ..)) => {
            t.set(image, filter);
            t
        }
        None => ctx.load_texture(format!("sunset-{w}x{h}"), image, filter),
    };
    ctx.data_mut(|d| d.insert_temp(key, (t.clone(), step, hour, tint)));
    t
}

/// A box blur of radius `r` pixels, horizontal then vertical.
fn blur_box(px: &mut [Rgb], w: usize, h: usize, r: usize) {
    if r == 0 {
        return;
    }
    let pass = |px: &mut [Rgb], len: usize, lines: usize, at: &dyn Fn(usize, usize) -> usize| {
        for line in 0..lines {
            let src: Vec<Rgb> = (0..len).map(|i| px[at(line, i)]).collect();
            for i in 0..len {
                let (a, b) = (i.saturating_sub(r), (i + r).min(len - 1));
                let mut sum = [0u32; 3];
                for c in &src[a..=b] {
                    (0..3).for_each(|k| sum[k] += c[k] as u32);
                }
                let n = (b - a + 1) as u32;
                px[at(line, i)] = sum.map(|v| (v / n) as u8);
            }
        }
    };
    pass(px, w, h, &|y, x| y * w + x);
    pass(px, h, w, &|x, y| y * w + x);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paints_like_the_shared_package() {
        // Same checks as packages/shared/src/planning.test.ts.
        let (w, h) = (80, 40);
        let px = pixels(
            w,
            h,
            Options {
                horizon: 0.8,
                sun_x: 0.5,
                sun_r: 0.13,
                stars: 0.0006,
            },
            0,
            &SUNSET,
        );
        assert_eq!(px[0], hex(0x322921));
        assert_eq!(px[(32 - 4) * w + 40], hex(0xfaf6ed));
        assert_eq!(px[(h - 1) * w], hex(0x322921));
        assert!((for_hour(6, 0.8, 0.1).sun_x - 0.12).abs() < 1e-9);
        assert!((for_hour(20, 0.8, 0.1).sun_x - 0.88).abs() < 1e-9);
    }

    #[test]
    fn blur_keeps_flat_colour_and_softens_edges() {
        let mut px = vec![[0u8; 3]; 9];
        px[4] = [90, 90, 90];
        blur_box(&mut px, 3, 3, 1);
        assert_eq!(px[4], [10, 10, 10]);
        let mut flat = vec![[7u8; 3]; 12];
        blur_box(&mut flat, 4, 3, 2);
        assert!(flat.iter().all(|c| *c == [7; 3]));
    }

    #[test]
    fn clouds_drift() {
        let o = Options {
            horizon: 0.8,
            sun_x: 0.5,
            sun_r: 0.13,
            stars: 0.0,
        };
        assert_ne!(
            pixels(120, 60, o, 0, &SUNSET),
            pixels(120, 60, o, 40, &SUNSET)
        );
    }

    #[test]
    fn each_theme_has_its_own_sky() {
        let skies: std::collections::HashSet<_> =
            Tint::ALL.iter().map(|&t| Colors::of(t).sky).collect();
        assert_eq!(skies.len(), Tint::ALL.len());
    }
}

/// Development: writes 64 frames of the scene to `HELIX_FRAMES_DIR` (`cargo test -- --ignored frames`).
#[cfg(test)]
#[test]
#[ignore]
fn frames() {
    let dir = std::env::var("HELIX_FRAMES_DIR").unwrap();
    let (w, h) = (88, 88);
    for step in 0..64 {
        let px = pixels(w, h, for_hour(18, 0.72, 0.32), step, &SUNSET);
        let img = image::RgbImage::from_raw(w as u32, h as u32, px.concat()).unwrap();
        img.save(format!("{dir}/f{step:03}.png")).unwrap();
    }
}
