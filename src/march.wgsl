// The view's ray march, on the graphics card: what `Scene::shade` in
// render.rs does on the processor, line for line. A change to one belongs in
// the other; a test compares the two pictures.

struct View {
    pos: vec4f,
    fwd: vec4f,   // w: tan of half the field of view
    right: vec4f, // w: aspect
    up: vec4f,    // w: a pixel's size at one metre
    sun: vec4f,   // w: the highest ground
    size: vec4u,  // width, height, first sample, samples
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var heights: texture_2d<f32>;
@group(0) @binding(2) var<storage, read> tops: array<f32>;
@group(0) @binding(3) var<storage, read> clouds: array<vec4f>;
@group(0) @binding(4) var<storage, read> cloud_bins: array<u32>;
@group(0) @binding(5) var<storage, read_write> picture: array<vec4f>;

const N: i32 = 2048;
const CELL: f32 = 12.0;
const SIZE: f32 = 24576.0;
const NB: i32 = 64;
const BS: f32 = 384.0;
const BINS: i32 = 32;
const BIN: f32 = 768.0;
const WATER: f32 = 430.0;
const SNOW: f32 = 1950.0;
const CLOUD_BASE: f32 = 2900.0;
const FAR: f32 = 34000.0;
const NEVER: f32 = 1e30;
const TAU: f32 = 6.2831853;
const AIRFIELD: vec2f = vec2f(0.555, 0.47);
const STRIP: vec2f = vec2f(45.0, 520.0);
const SUN: vec3f = vec3f(2.05, 1.95, 1.75);
const ZENITH: vec3f = vec3f(0.07, 0.19, 0.58);
const HORIZON: vec3f = vec3f(0.52, 0.66, 0.88);

fn smooth_(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    var h = (u32(x) * 0x8da6b343u) ^ (u32(y) * 0xd8163841u) ^ (seed * 0xcb1ab31fu);
    h ^= h >> 15u;
    h *= 0x2c1b3c6du;
    h ^= h >> 12u;
    h *= 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h) / 4294967296.0;
}

fn noise(u: f32, v: f32, seed: u32) -> f32 {
    let c = vec2f(floor(u), floor(v));
    let f = vec2f(u, v) - c;
    let s = f * f * (3.0 - 2.0 * f);
    let i = vec2i(c);
    let top = mix(hash(i.x, i.y, seed), hash(i.x + 1, i.y, seed), s.x);
    let bot = mix(hash(i.x, i.y + 1, seed), hash(i.x + 1, i.y + 1, seed), s.x);
    return mix(top, bot, s.y);
}

fn wrap(a: f32) -> f32 {
    return a - floor(a / SIZE + 0.5) * SIZE;
}

fn height(x: f32, z: f32) -> f32 {
    let g = vec2f(x, z) / CELL;
    let c = floor(g);
    let f = g - c;
    let i = vec2i(c) & vec2i(N - 1);
    let j = (i + 1) & vec2i(N - 1);
    let a = textureLoad(heights, i, 0).x;
    let b = textureLoad(heights, vec2i(j.x, i.y), 0).x;
    let d = textureLoad(heights, vec2i(i.x, j.y), 0).x;
    let e = textureLoad(heights, j, 0).x;
    return mix(mix(a, b, f.x), mix(d, e, f.x), f.y);
}

fn normal(x: f32, z: f32) -> vec3f {
    let gx = (height(x + CELL, z) - height(x - CELL, z)) / (2.0 * CELL);
    let gz = (height(x, z + CELL) - height(x, z - CELL)) / (2.0 * CELL);
    return normalize(vec3f(-gx, 1.0, -gz));
}

fn block_max(p: vec3f) -> f32 {
    let b = vec2i(floor(p.xz / BS)) & vec2i(NB - 1);
    return tops[b.y * NB + b.x];
}

fn edge(p: f32, d: f32) -> f32 {
    if d > 1e-7 {
        return ((floor(p / BS) + 1.0) * BS - p) / d;
    }
    if d < -1e-7 {
        return (p - floor(p / BS) * BS) / -d;
    }
    return NEVER;
}

// Distance to the ground along the ray, or -1.
fn march(o: vec3f, d: vec3f, tmax: f32, pix: f32) -> f32 {
    var t = 0.3;
    var prev = t;
    // (the count only guards against a hang)
    for (var i = 0; i < 3000 && t < tmax; i++) {
        let p = o + d * t;
        if p.y > view.sun.w && d.y >= 0.0 {
            return -1.0;
        }
        let bh = block_max(p);
        if p.y > bh + 0.5 {
            var s = min(edge(p.x, d.x), edge(p.z, d.z)) + 0.05;
            if d.y < 0.0 {
                s = min(s, (p.y - bh) / -d.y);
            }
            prev = t;
            t += max(s, 0.3);
            continue;
        }
        let dh = p.y - height(p.x, p.z);
        if dh < 0.0 {
            var a = prev;
            var b = t;
            for (var k = 0; k < 7; k++) {
                let m = 0.5 * (a + b);
                let q = o + d * m;
                if q.y < height(q.x, q.z) {
                    b = m;
                } else {
                    a = m;
                }
            }
            return 0.5 * (a + b);
        }
        prev = t;
        t += max(max(dh * 0.45, t * pix * 0.7), 0.25);
    }
    return -1.0;
}

fn sunlight(p: vec3f) -> f32 {
    var res = 1.0;
    var t = 2.0;
    for (var i = 0; i < 40; i++) {
        let q = p + view.sun.xyz * t;
        if q.y > view.sun.w {
            break;
        }
        let dh = q.y - height(q.x, q.z);
        if dh < 0.0 {
            return 0.0;
        }
        res = min(res, 10.0 * dh / t);
        t += max(max(dh * 0.6, t * 0.08), 2.0);
        if t > 9000.0 {
            break;
        }
    }
    return smooth_(0.0, 1.0, res);
}

fn cloud(x: f32, z: f32) -> f32 {
    let b = vec2i(floor(vec2f(x, z) / BIN)) & vec2i(BINS - 1);
    let k = b.y * BINS + b.x;
    var c = 0.0;
    for (var i = cloud_bins[k]; i < cloud_bins[k + 1]; i++) {
        let th = clouds[cloud_bins[i]];
        let dx = wrap(x - th.x);
        let dz = wrap(z - th.y);
        c = max(c, (1.0 - (dx * dx + dz * dz) / (th.z * th.z)) * th.w);
    }
    if c <= 0.0 {
        return 0.0;
    }
    let n = noise(x / 180.0, z / 180.0, 5u) * 0.6 + noise(x / 60.0, z / 60.0, 6u) * 0.4;
    return smooth_(0.25, 0.6, c * (0.55 + 0.9 * n));
}

fn sky(d: vec3f) -> vec3f {
    let k = pow(1.0 - max(d.y, 0.0), 5.0);
    let s = max(dot(d, view.sun.xyz), 0.0);
    var c = mix(ZENITH, HORIZON, k) + vec3f(1.0, 0.85, 0.6) * (0.5 * pow(s, 24.0) + 0.25 * pow(s, 4.0) * k);
    if s > 0.99955 {
        c += vec3f(30.0, 27.0, 20.0);
    }
    return c;
}

fn fog(c: vec3f, oy: f32, d: vec3f, t: f32, py: f32) -> vec3f {
    let dens = 0.000052 * exp(-(0.5 * (oy + py) - 400.0) / 2400.0);
    let s = max(dot(d, view.sun.xyz), 0.0);
    let haze = HORIZON * 1.05 + vec3f(0.9, 0.7, 0.45) * (0.35 * pow(s, 6.0));
    return mix(c, haze, 1.0 - exp(-t * dens));
}

fn on_strip(x: f32, z: f32) -> bool {
    return abs(wrap(x - AIRFIELD.x * SIZE)) < STRIP.x && abs(wrap(z - AIRFIELD.y * SIZE)) < STRIP.y;
}

fn material(p: vec3f, slope: f32) -> vec3f {
    let x = p.x;
    let z = p.z;
    let n1 = noise(x / 53.0, z / 53.0, 101u);
    let n2 = noise(x / 11.0, z / 11.0, 102u);
    let n3 = noise(x / 430.0, z / 430.0, 103u);
    // tussock, gold to brown
    var c = mix(vec3f(0.34, 0.25, 0.11), vec3f(0.52, 0.41, 0.19), n1) * (0.85 + 0.3 * n2);
    // pasture
    let g = smooth_(600.0, 505.0, p.y) * smooth_(0.42, 0.62, n3);
    c = mix(c, vec3f(0.13, 0.24, 0.06) * (0.85 + 0.3 * n2), g);
    // beech forest
    let forest = smooth_(0.47, 0.55, n3 * 0.7 + n1 * 0.3) * smooth_(1280.0, 1120.0, p.y) * smooth_(WATER + 20.0, WATER + 70.0, p.y) * smooth_(0.5, 0.68, slope) * smooth_(0.995, 0.96, slope);
    c = mix(c, vec3f(0.035, 0.085, 0.03) * (0.7 + 0.6 * n2), forest);
    // rock
    let rock = min(smooth_(0.8, 0.6, slope + 0.12 * (n1 - 0.5)) + smooth_(1800.0, 2400.0, p.y) * smooth_(0.92, 0.75, slope), 1.0);
    c = mix(c, vec3f(0.22, 0.21, 0.205) * (0.7 + 0.6 * n2), rock);
    // snow
    let line = SNOW + 280.0 * (n1 - 0.5) - 200.0 * (n3 - 0.5);
    c = mix(c, vec3f(0.86, 0.88, 0.93), smooth_(line, line + 90.0, p.y) * smooth_(0.5, 0.66, slope));
    // the braided river
    if p.y < 540.0 {
        let v = z / SIZE;
        let rx = (0.525 + 0.018 * sin(TAU * 3.0 * v + 0.7) + 0.008 * sin(TAU * 7.0 * v)) * SIZE;
        let dx = abs(wrap(x - rx));
        if dx < 230.0 {
            let bed = smooth_(230.0, 150.0, dx) * smooth_(540.0, 500.0, p.y);
            c = mix(c, vec3f(0.27, 0.27, 0.255) * (0.85 + 0.3 * n2), bed);
            let wob = noise(x / 120.0, z / 380.0, 104u) * 9.0;
            let ch = abs(sin(dx / 22.0 + wob) * cos(z / 260.0 + wob * 0.5));
            if ch > 0.86 && dx < 170.0 {
                c = mix(c, vec3f(0.06, 0.30, 0.32), bed);
            }
        }
    }
    if on_strip(x, z) {
        let odd = (i32(floor(z / 30.0)) & 1) == 1;
        c = vec3f(0.15, 0.29, 0.07) * select(1.0, 1.18, odd);
    }
    return c;
}

fn cloud_shadow(p: vec3f) -> f32 {
    if view.sun.y <= 0.05 {
        return 1.0;
    }
    let q = p + view.sun.xyz * ((CLOUD_BASE - p.y) / view.sun.y);
    return 1.0 - 0.55 * cloud(q.x, q.z);
}

fn ground(p: vec3f) -> vec3f {
    let n = normal(p.x, p.z);
    let alb = material(p, n.y);
    let lit = max(dot(n, view.sun.xyz), 0.0);
    var sun = 0.0;
    if lit > 0.0 {
        sun = lit * sunlight(p + n * 0.6) * cloud_shadow(p);
    }
    return alb * (SUN * sun + mix(HORIZON, ZENITH, 0.5) * ((0.55 + 0.45 * n.y) * 0.62));
}

fn water(p: vec3f, d: vec3f, pix: f32) -> vec3f {
    let e = 0.04 * smooth_(0.02, 0.0, pix * 10.0);
    let nx = (noise(p.x / 7.0, p.z / 9.0, 201u) - 0.5) * e;
    let nz = (noise(p.x / 9.0 + 50.0, p.z / 7.0, 202u) - 0.5) * e;
    let n = normalize(vec3f(nx, 1.0, nz));
    let r = d - n * (2.0 * dot(d, n));
    let fres = 0.02 + 0.98 * pow(1.0 - clamp(-dot(d, n), 0.0, 1.0), 5.0);
    let o = p + vec3f(0.0, 0.5, 0.0);
    let t = march(o, r, 9000.0, pix * 2.0);
    var refl: vec3f;
    if t >= 0.0 {
        let q = p + r * t;
        refl = fog(ground(q), p.y, r, t, q.y);
    } else {
        refl = sky(r);
    }
    let body = vec3f(0.02, 0.17, 0.19) * (0.4 + 0.9 * sunlight(p) * cloud_shadow(p));
    return mix(body, refl, max(fres, 0.12));
}

// Colour, and distance in w (NEVER for the sky).
fn shade(o: vec3f, d: vec3f, pix: f32) -> vec4f {
    var tw = NEVER;
    if d.y < 0.0 && o.y > WATER {
        tw = (o.y - WATER) / -d.y;
    }
    var t = march(o, d, min(tw, FAR), pix);
    var c: vec3f;
    if t >= 0.0 {
        let p = o + d * t;
        c = fog(ground(p), o.y, d, t, p.y);
    } else if tw < FAR {
        t = tw;
        c = fog(water(o + d * tw, d, pix), o.y, d, t, WATER);
    } else {
        t = NEVER;
        c = sky(d);
    }
    // cumulus at the cloud base, in front of whatever is behind
    if o.y < CLOUD_BASE && d.y > 0.0 {
        let tc = (CLOUD_BASE - o.y) / d.y;
        if tc < t && tc < 60000.0 {
            let q = o + d * tc;
            let a = cloud(q.x, q.z);
            if a > 0.0 {
                var cc = mix(vec3f(0.78, 0.8, 0.86), vec3f(1.5, 1.48, 1.42), (1.0 - a) * 0.8 + 0.15);
                cc = fog(cc, o.y, d, tc * 0.8, CLOUD_BASE);
                c = mix(c, cc, a * exp(-tc / 45000.0));
                if t == NEVER && a > 0.5 {
                    t = tc;
                }
            }
        }
    }
    return vec4f(c, t);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= view.size.x || id.y >= view.size.y {
        return;
    }
    let size = vec2f(view.size.xy);
    var sum = vec3f(0.0);
    var depth = NEVER;
    for (var i = 0u; i < view.size.w; i++) {
        // the first sample is the pixel's middle, and gives the depth
        let k = f32(view.size.z + i);
        let j = fract(vec2f(0.5) + vec2f(0.75487767, 0.56984029) * k) - 0.5;
        let n = (vec2f(id.xy) + 0.5 + j) / size * 2.0 - 1.0;
        let d = normalize(view.fwd.xyz + view.right.xyz * (n.x * view.fwd.w * view.right.w) - view.up.xyz * (n.y * view.fwd.w));
        let s = shade(view.pos.xyz, d, view.up.w);
        sum += s.xyz;
        if i == 0u && s.w < NEVER {
            depth = s.w * dot(d, view.fwd.xyz);
        }
    }
    picture[id.y * view.size.x + id.x] = vec4f(sum / f32(view.size.w), depth);
}
