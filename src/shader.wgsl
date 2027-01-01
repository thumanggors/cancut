// Shader satu lapisan gambar. Baris yang diawali //# dibaca `src/susun.rs`, yang hanya memasukkan bagian yang dipakai:
// //#bila A B = ada A atau B, //#tanpa A = tidak ada A, //#akhir = tutupnya, //#jenis = buang nomor efek yang tidak dipakai.
struct U {
  m0: vec4f, m1: vec4f, crop: vec4f, stab0: vec4f, stab1: vec4f,
  c1: vec4f, c2: vec4f, c3: vec4f, chroma: vec4f, chroma2: vec4f,
  mask: vec4f, mask2: vec4f, wipe: vec4f, info: vec4f, texel: vec4f,
  // jenis, kekuatan, kecepatan, waktu
  fx: array<vec4f, 5>,
  // campuran, kulit, mode orang (1 hapus latar, 2 buramkan latar), kekuatan buram latar
  ext: vec4f,
  outline: vec4f,
  // lebar dan tinggi kanvas (piksel), tinggi lapisan / tinggi kanvas, usap di ruang klip
  canvas: vec4f,
  // kecerahan, brilian, rona, pudar
  tone1: vec4f,
  // butiran, HDR, waktu, balik tegak
  tone2: vec4f,
  // cahaya buatan: x, y, kekuatan, lebar
  lamp: vec4f,
  // warna cahaya, peredup sekeliling
  lamp2: vec4f,
  // cerah kulit, warna kulit, ada peta rupa, hapus noda
  skin: vec4f,
  // otot, kuas potong (1 hanya yang disapu, 2 semua kecuali yang dihapus), sensor (minus = kotak), bayangan kunci warna
  extra: vec4f,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var tex_uv: texture_2d<f32>;
@group(0) @binding(3) var matte: texture_2d<f32>;
@group(0) @binding(4) var lut: texture_3d<f32>;
@group(0) @binding(5) var samp: sampler;
@group(0) @binding(6) var back: texture_2d<f32>;
@group(0) @binding(7) var warp: texture_2d<f32>;
@group(0) @binding(8) var tint: texture_2d<f32>;
@group(0) @binding(9) var touch: texture_2d<f32>;

//#bila FX
/// Titik klip sebelum digeser efek.
var<private> uv0: vec2f;

//#akhir
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) canvas: vec2f };

const TAU: f32 = 6.2831853;

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
  // Teks yang diburamkan butuh ruang lebih di luar kotaknya.
  let q = vec2f(f32(i & 1u), f32(i >> 1u)) * (1.0 + 2.0 * u.wipe.z) - u.wipe.z;
  let p = vec2f(dot(u.m0.xyz, vec3f(q, 1.0)), dot(u.m1.xyz, vec3f(q, 1.0)));
  var o: V;
  o.pos = vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
  o.uv = q;
  o.canvas = p;
  return o;
}

fn fetch(p: vec2f) -> vec4f {
  if (u.info.x < 0.5) {
    let c = textureSampleLevel(tex, samp, p, 0.0);
    return vec4f(c.rgb / max(c.a, 0.0001), c.a);
  }
  // NV12 BT.709 rentang terbatas, croma rata kiri.
  let y = (textureSampleLevel(tex, samp, p, 0.0).r * 255.0 - 16.0) / 219.0;
  let c = (textureSampleLevel(tex_uv, samp, p + vec2f(0.5 * u.texel.x, 0.0), 0.0).rg * 255.0 - 128.0) / 224.0;
  return vec4f(clamp(vec3f(y + 1.5748 * c.y, y - 0.1873 * c.x - 0.4681 * c.y, y + 1.8556 * c.x), vec3f(0.0), vec3f(1.0)), 1.0);
}
fn area(p: vec2f, foot: vec2f, n: i32) -> vec4f {
  if (n <= 1) { return fetch(p); }
  var s = vec4f(0.0);
  for (var j = 0; j < n; j++) {
    for (var i = 0; i < n; i++) {
      let c = fetch(p + ((vec2f(f32(i), f32(j)) + 0.5) / f32(n) - 0.5) * foot);
      s += vec4f(c.rgb * c.a, c.a);
    }
  }
  s /= f32(n * n);
  return vec4f(s.rgb / max(s.a, 0.0001), s.a);
}
fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
//#bila ORANG
fn cbcr(c: vec3f) -> vec2f {
  return vec2f(dot(c, vec3f(-0.1687, -0.3313, 0.5)), dot(c, vec3f(0.5, -0.4187, -0.0813)));
}
//#akhir
//#bila FX WARNA USAP
fn hash(p: vec2f) -> f32 {
  var q = fract(p * vec2f(0.1031, 0.1030));
  q += dot(q, q.yx + 33.33);
  return fract((q.x + q.y) * q.x);
}
//#akhir
//#bila FX WARNA USAP
fn rot(v: vec2f, a: f32) -> vec2f {
  let c = cos(a); let s = sin(a);
  return vec2f(v.x * c - v.y * s, v.x * s + v.y * c);
}
//#akhir

// ---------- Ruang klip ----------

/// Titik di klip (0..1) ke titik di gambar sumber.
fn place(q0: vec2f) -> vec2f {
  var q = q0;
  if (u.info.z > 0.5) { q.x = 1.0 - q.x; }
  if (u.tone2.w > 0.5) { q.y = 1.0 - q.y; }
  let c = mix(u.crop.xy, u.crop.zw, q) - 0.5;
  let p = vec2f(dot(u.stab0.xyz, vec3f(c, 1.0)), dot(u.stab1.xyz, vec3f(c, 1.0))) + 0.5;
//#tanpa ORANG
  return p;
//#akhir
//#bila ORANG
  if (u.skin.z < 0.5 || any(p < vec2f(0.0)) || any(p > vec2f(1.0))) { return p; }
  return clamp(p + textureSampleLevel(warp, samp, p, 0.0).xy, vec2f(0.0), vec2f(1.0));
//#akhir
}
/// Ukuran klip dalam satuan tinggi kanvas.
fn size() -> vec2f { return vec2f(u.texel.z, 1.0) * u.canvas.z; }
/// Contoh warna premultiplied; di luar tepi video dilipat, teks menjadi kosong.
fn shot(q0: vec2f, foot: vec2f, n: i32) -> vec4f {
  var q = q0;
  if (u.wipe.z > 0.0) {
    if (any(q < vec2f(0.0)) || any(q > vec2f(1.0))) { return vec4f(0.0); }
  } else {
    q = 1.0 - abs(1.0 - abs(q) % 2.0);
  }
  let p = place(q);
  if (any(p < vec2f(0.0)) || any(p > vec2f(1.0))) { return vec4f(0.0); }
  let c = area(p, foot, n);
  return vec4f(c.rgb * c.a, c.a);
}
//#bila FX WARNA ORANG
/// Satu contoh saja, tanpa rata-rata.
fn pick(q0: vec2f) -> vec4f {
  var q = q0;
  if (u.wipe.z > 0.0) {
    if (any(q < vec2f(0.0)) || any(q > vec2f(1.0))) { return vec4f(0.0); }
  } else {
    q = 1.0 - abs(1.0 - abs(q) % 2.0);
  }
  let p = place(q);
  if (any(p < vec2f(0.0)) || any(p > vec2f(1.0))) { return vec4f(0.0); }
  let c = fetch(p);
  return vec4f(c.rgb * c.a, c.a);
}
fn disk(q: vec2f, r: f32, n: i32) -> vec4f {
  var s = vec4f(0.0);
  var w = 0.0;
  let k = r / size();
  for (var i = 0; i < n; i++) {
    let d = sqrt((f32(i) + 0.5) / f32(n));
    let a = f32(i) * 2.3999632;
    let g = exp(-2.2 * d * d);
    s += pick(q + vec2f(cos(a), sin(a)) * d * k) * g;
    w += g;
  }
  return s / w;
}
//#akhir
//#bila ORANG
/// Orang di titik gambar sumber, sudah termasuk sapuan kuas potong latar.
fn person(p: vec2f) -> f32 {
  var m = 1.0;
  if (u.info.y > 0.5) { m = smoothstep(0.15, 0.85, textureSampleLevel(matte, samp, p, 0.0).r); }
  let k = i32(u.extra.y);
  if (k > 0) {
    if (k == 1 && u.info.y < 0.5) { m = 0.0; }
    let c = textureSampleLevel(warp, samp, p, 0.0).z;
    m = mix(m, 1.0, smoothstep(0.15, 0.7, c));
    m *= 1.0 - smoothstep(0.15, 0.7, -c);
  }
  return m;
}
//#akhir
//#bila FX
fn amount(kind: i32) -> f32 {
  for (var i = 0; i < 5; i++) {
    if (i32(u.fx[i].x) == kind) { return u.fx[i].y; }
  }
  return 0.0;
}
/// Gambar dengan buram pilihan (paling banyak satu jenis buram).
/// Semua jenis memakai satu putaran yang sama supaya shader cepat disiapkan GPU.
fn soft(q: vec2f, foot: vec2f, n: i32) -> vec4f {
  var m = 0;
  var cnt = 1;
  var r = 0.0;
  var c = q;
  var gain = 1.0;
  let sz = size();
  if (u.fx[0].x > 0.0) {
    for (var i = 0; i < 5; i++) {
      let k = i32(u.fx[i].x);
      if (k == 0) { break; }
      let a = u.fx[i].y;
      if (a <= 0.0) { continue; }
      let t = u.fx[i].w * u.fx[i].z;
//#jenis
      switch (k) {
        case 1: { m = 1; cnt = 56; r = pow(a, 1.5) * 0.1; }
        case 2, 27: { m = k; cnt = 32; r = a * 0.3; }
        case 3: { m = 3; cnt = 32; r = a * 0.45; }
        case 28: { m = 28; cnt = 36; r = a * 0.7; }
        case 29: { m = 1; cnt = 48; r = 0.0005 + a * 0.05 * smoothstep(0.08, 0.42, abs(q.y - 0.52)); }
        case 30: { m = 1; cnt = 48; r = 0.0005 + a * 0.06 * smoothstep(0.2, 0.62, length(q - 0.5)); }
        case 31: { m = 1; cnt = 48; r = 0.0005 + a * 0.05 * (0.15 + 0.85 * pow(0.5 + 0.5 * cos(t * 2.4), 2.0)); }
        case 66: { if (any(q < vec2f(0.0)) || any(q > vec2f(1.0))) { m = 1; cnt = 56; r = 0.07; c = uv0; gain = 0.75; } }
        case 89, 102: { return paint2(k, a, q, foot); }
        default: {}
      }
      if (m > 0) { break; }
    }
  }
  var taps = n;
  if (m > 0) { taps = min(n, 2); }
  var s = vec4f(0.0);
  var w = 0.0;
  for (var i = 0; i < cnt; i++) {
    var p = c;
    var g = 1.0;
    let f = f32(i) / f32(max(cnt - 1, 1));
    switch (m) {
      case 1: {
        let d = sqrt((f32(i) + 0.5) / f32(cnt));
        let an = f32(i) * 2.3999632;
        g = exp(-2.2 * d * d);
        p += vec2f(cos(an), sin(an)) * d * r / sz;
      }
      case 2: { p.x += (f - 0.5) * r / sz.x; }
      case 27: { p.y += (f - 0.5) * r / sz.y; }
      case 3: { p = 0.5 + (q - 0.5) * (1.0 - f * r); }
      case 28: { p = 0.5 + rot((q - 0.5) * sz, (f - 0.5) * r) / sz; }
      default: {}
    }
    s += shot(p, foot, taps) * g;
    w += g;
  }
  s /= w;
  return vec4f(s.rgb * gain, s.a);
}

/// Efek yang menggeser gambar.
fn distort(q0: vec2f) -> vec2f {
  if (u.fx[0].x <= 0.0) { return q0; }
  var q = q0;
  let sz = size();
  for (var i = 0; i < 5; i++) {
    let k = i32(u.fx[i].x);
    if (k == 0) { break; }
    let a = u.fx[i].y;
    let t = u.fx[i].w * u.fx[i].z;
//#jenis
    switch (k) {
      case 6: {
        let step = floor(t * 12.0);
        let row = floor(q.y * 18.0 + hash(vec2f(step, 3.0)) * 5.0);
        if (hash(vec2f(row, step)) > 1.0 - a * 0.55) { q.x += (hash(vec2f(step, row + 7.0)) - 0.5) * 0.35 * a; }
      }
      case 7: {
        let cell = (0.004 + a * a * 0.12) / sz;
        q = (floor(q / cell) + 0.5) * cell;
      }
      case 10: { q.x += (hash(vec2f(floor(q.y * 240.0), floor(t * 24.0))) - 0.5) * 0.008 * a + sin(q.y * 9.0 + t * 3.0) * 0.004 * a; }
      case 11: {
        q = (q - 0.5) * (1.0 - a * 0.08) + 0.5;
        q += vec2f(sin(t * 31.0) + sin(t * 17.3), cos(t * 37.0) + sin(t * 23.1)) * a * 0.02;
      }
      case 12: { q = (q - 0.5) / (1.0 + exp(-fract(t * 2.0) * 4.0) * a * 0.35) + 0.5; }
      case 14: {
        // Kecepatan negatif = seberapa jauh gambarnya sudah berubah; dipakai transisi supaya kedua ujungnya mulus.
        let m = select(1.0, -u.fx[i].z, u.fx[i].z < 0.0);
        q.x = mix(q.x, 0.5 - abs(q.x - 0.5), m);
        if (a > 0.66) { q.y = mix(q.y, 0.5 - abs(q.y - 0.5), m); }
      }
      case 15: {
        let m = select(1.0, -u.fx[i].z, u.fx[i].z < 0.0);
        let n = floor(3.0 + a * 6.0);
        let v = (q - 0.5) * sz;
        let w = TAU / n;
        let g = abs((atan2(v.y, v.x) + max(t, 0.0) * 0.3 + TAU) % w - w * 0.5);
        q = mix(q, 0.5 + vec2f(cos(g), sin(g)) * length(v) / sz, m);
      }
      case 16: { q += vec2f(sin(q.y * 22.0 + t * 4.0), cos(q.x * 18.0 + t * 3.2)) * a * 0.03; }
      case 17: {
        let c = q - 0.5;
        q = 0.5 + c * mix(1.0, 0.35 + dot(c, c) * 1.5, a);
      }
      default: { if (k >= 27) { q = distort2(k, a, t, q); } }
    }
  }
  return q;
}

fn hue(h: f32) -> vec3f { return clamp(abs((h * 6.0 + vec3f(0.0, 4.0, 2.0)) % 6.0 - 3.0) - 1.0, vec3f(0.0), vec3f(1.0)); }

/// Efek yang mewarnai hasil akhir.
fn stylize(c0: vec3f, a0: f32, q: vec2f, foot: vec2f) -> vec4f {
  var c = c0;
  var al = a0;
  let sz = size();
  let g = q * sz;
  for (var i = 0; i < 5; i++) {
    let k = i32(u.fx[i].x);
    let a = u.fx[i].y;
    let sp = u.fx[i].z;
    let t = u.fx[i].w * sp;
//#jenis
    switch (k) {
      case 4: {
        let b = disk(q, 0.02 + a * 0.05, 32).rgb;
        let e = max(b - 0.35, vec3f(0.0)) * a * 1.6;
        c = 1.0 - (1.0 - c) * (1.0 - clamp(e, vec3f(0.0), vec3f(1.0)));
      }
      case 8: { c += (hash(floor(g * 620.0) + floor(t * 24.0) * 17.0) - 0.5) * a * 0.4; }
      case 9: {
        let f = floor(t * 14.0);
        let l = luma(c) * (0.9 + 0.16 * hash(vec2f(f, 1.0)));
        var o = l * vec3f(1.08, 0.94, 0.74) + 0.03;
        let line = hash(vec2f(f, 5.0));
        if (abs(q.x - line) < 0.0012 && hash(vec2f(f, 9.0)) > 0.4) { o += 0.25; }
        if (hash(floor(g * 60.0) + f * 3.0) > 0.9985) { o *= 0.2; }
        o += (hash(floor(g * 420.0) + f * 11.0) - 0.5) * 0.14;
        o *= 1.0 - 0.55 * smoothstep(0.35, 0.78, length(q - 0.5));
        c = mix(c, o, a);
      }
      case 10: {
        c = mix(c, vec3f(luma(c)), 0.25 * a);
        c *= 1.0 - 0.22 * a * step(0.5, fract(g.y * 240.0));
        c += (hash(floor(g * vec2f(120.0, 480.0)) + floor(t * 24.0) * 7.0) - 0.5) * 0.14 * a;
        let band = fract(q.y - t * 0.25);
        c += smoothstep(0.03, 0.0, abs(band - 0.5)) * 0.12 * a;
      }
      case 13: {
        var f = a;
        if (sp > 0.0) { f *= pow(0.5 + 0.5 * cos(t * TAU), 8.0); }
        c = mix(c, vec3f(1.0), clamp(f, 0.0, 1.0));
      }
      case 18: {
        let cell = 0.006 + 0.014 * a;
        let r = rot(g, 0.785);
        let d = length((fract(r / cell) - 0.5));
        let ink = smoothstep(0.06, -0.06, d - sqrt(1.0 - clamp(luma(c), 0.0, 1.0)) * 0.72);
        c = mix(vec3f(0.98, 0.96, 0.9), mix(c, c * 0.45, 0.6), ink);
      }
      case 19: {
        let e = vec2f(0.0022) / sz;
        let gx = luma(pick(q + vec2f(e.x, 0.0)).rgb) - luma(pick(q - vec2f(e.x, 0.0)).rgb);
        let gy = luma(pick(q + vec2f(0.0, e.y)).rgb) - luma(pick(q - vec2f(0.0, e.y)).rgb);
        let s = clamp(length(vec2f(gx, gy)) * 4.0, 0.0, 1.0);
        c = mix(c, c * 0.12 + hue(fract(q.x * 0.6 + q.y * 0.4 + t * 0.1)) * s * 1.3, a);
      }
      case 20: { c = mix(c, 1.0 - c, a); }
      case 21: {
        let n = mix(14.0, 2.0, sqrt(a));
        c = floor(c * n + 0.5) / n;
      }
      case 22: {
        let p1 = vec2f(0.1 + 0.25 * sin(t * 0.7), 0.3 + 0.3 * cos(t * 0.5));
        let p2 = vec2f(0.95 + 0.15 * sin(t * 0.4 + 2.0), 0.7 + 0.2 * sin(t * 0.9));
        let l = exp(-dot(q - p1, q - p1) * 6.0) * vec3f(1.0, 0.42, 0.12) + exp(-dot(q - p2, q - p2) * 9.0) * vec3f(1.0, 0.18, 0.35);
        c = 1.0 - (1.0 - c) * (1.0 - clamp(l * a, vec3f(0.0), vec3f(1.0)));
      }
      case 23: {
        if (abs(q.y - 0.5) > 0.5 - a * 0.25) { c = vec3f(0.0); al = 1.0; }
      }
      case 24: {
        var s = 0.0;
        for (var j = 1; j <= 4; j++) {
          let z = f32(j);
          let w = g * (4.0 + z * 4.0) + vec2f(sin(t * 0.6 + z) * 0.6, -t * (1.6 + 0.5 * z));
          let id = floor(w);
          let o = vec2f(hash(id + z * 13.0), hash(id + z * 29.0)) * 0.6 + 0.2;
          let on = step(1.0 - 0.75 * a, hash(id + z * 41.0));
          s += on * smoothstep(0.16, 0.04, length(fract(w) - o)) * (1.0 - z * 0.14);
        }
        c = mix(c, vec3f(1.0), clamp(s, 0.0, 0.95));
      }
      case 25: {
        c *= 1.0 - a * 0.45 * (0.5 + 0.5 * cos(g.y * 360.0 * TAU * 0.5));
        c *= 1.0 + a * 0.25 * vec3f(cos(g.x * 900.0), cos(g.x * 900.0 + 2.1), cos(g.x * 900.0 + 4.2));
        c *= 1.0 + a * 0.2;
        c *= 1.0 - a * 0.5 * smoothstep(0.3, 0.75, length(q - 0.5));
      }
      case 26: {
        let l = luma(c);
        let b = luma(disk(q, 0.012, 20).rgb);
        let s = clamp(l / max(b, 0.02), 0.0, 1.0);
        c = mix(c, vec3f(pow(s, 3.0)) * mix(0.75, 1.0, smoothstep(0.0, 0.5, l)), a);
      }
      default: {
        if (k >= 27) {
          let r = stylize2(k, a, t, clamp(c, vec3f(0.0), vec3f(1.0)), al, q, foot);
          c = r.rgb;
          al = r.a;
        }
      }
    }
  }
  return vec4f(clamp(c, vec3f(0.0), vec3f(1.0)), al);
}

//#akhir
// ---------- Bentuk ----------

//#bila BENTUK EFEK
fn heart(p0: vec2f) -> f32 {
  let p = vec2f(abs(p0.x), p0.y);
  if (p.x + p.y > 1.0) { return length(p - vec2f(0.25, 0.75)) - 0.35355; }
  let m = 0.5 * max(p.x + p.y, 0.0);
  return sqrt(min(dot(p - vec2f(0.0, 1.0), p - vec2f(0.0, 1.0)), dot(p - m, p - m))) * sign(p.x - p.y);
}
fn star(p0: vec2f, r: f32) -> f32 {
  let k1 = vec2f(0.809017, -0.587785);
  let k2 = vec2f(-k1.x, k1.y);
  var p = vec2f(abs(p0.x), -p0.y);
  p -= 2.0 * max(dot(k1, p), 0.0) * k1;
  p -= 2.0 * max(dot(k2, p), 0.0) * k2;
  p.x = abs(p.x);
  p.y -= r;
  let ba = 0.45 * vec2f(-k1.y, k1.x) - vec2f(0.0, 1.0);
  let h = clamp(dot(p, ba) / dot(ba, ba), 0.0, r);
  return length(p - ba * h) * sign(p.y * ba.x - p.x * ba.y);
}

//#akhir
//#bila BENTUK
fn blend1(b: f32, s: f32, k: i32) -> f32 {
  switch (k) {
    case 1: { return min(b, s); }
    case 2: { return b * s; }
    case 3: { if (s <= 0.0) { return 0.0; } return 1.0 - min(1.0, (1.0 - b) / s); }
    case 4: { return max(b, s); }
    case 5: { return b + s - b * s; }
    case 6: { return min(b + s, 1.0); }
    case 7: { if (b < 0.5) { return 2.0 * b * s; } return 1.0 - 2.0 * (1.0 - b) * (1.0 - s); }
    case 8: {
      if (s <= 0.5) { return b - (1.0 - 2.0 * s) * b * (1.0 - b); }
      var d = sqrt(b);
      if (b <= 0.25) { d = ((16.0 * b - 12.0) * b + 4.0) * b; }
      return b + (2.0 * s - 1.0) * (d - b);
    }
    case 9: { if (s < 0.5) { return 2.0 * b * s; } return 1.0 - 2.0 * (1.0 - b) * (1.0 - s); }
    case 10: { return abs(b - s); }
    default: { return s; }
  }
}

//#akhir
@fragment fn fs(v: V) -> @location(0) vec4f {
  let foot = vec2f(length(vec2f(dpdx(v.uv.x), dpdy(v.uv.x))), length(vec2f(dpdx(v.uv.y), dpdy(v.uv.y)))) * (u.crop.zw - u.crop.xy);
  let taps = i32(u.info.w);
//#bila FX
  uv0 = v.uv;
  let q = distort(v.uv);
  dq = q;
//#akhir
//#tanpa FX
  let q = v.uv;
//#akhir
  let p = place(q);
//#bila FX
  // Pisah warna: sendiri, atau bagian dari glitch dan VHS.
  let split = amount(5) * 0.03 + amount(6) * 0.018 + amount(10) * 0.006;
  var cs = vec4f(0.0);
  for (var i = 0; i < 3; i++) {
    // Hijau di tempat, merah bergeser maju, biru bergeser mundur.
    var o = vec2f(0.0);
    if (i == 1) { o.x = split / size().x; }
    if (i == 2) { o.x = -split / size().x; }
    let x = soft(q + o, foot, taps);
    if (split <= 0.0) { cs = x; break; }
    if (i == 0) { cs.g = x.g; } else if (i == 1) { cs.r = x.r; } else { cs.b = x.b; }
    cs.a = max(cs.a, x.a);
  }
//#akhir
//#tanpa FX
  let cs = shot(q, foot, taps);
//#akhir
  var a = cs.a;
  var c = cs.rgb / max(cs.a, 0.0001);
//#bila WARNA ORANG
  let t = max(u.texel.xy, foot * 0.5);
//#akhir

//#bila ORANG
  let dn = u.c3.y;
  if (dn > 0.0) {
    // Penghalus yang menjaga tepi (bilateral 5x5).
    var s = vec3f(0.0);
    var w = 0.0;
    let sig = 0.02 + dn * 0.16;
    // Acuan dirata-rata dulu supaya bintik di tengah tidak dianggap tepi.
    let base = (c * 2.0 + fetch(p + vec2f(t.x, t.y)).rgb + fetch(p + vec2f(-t.x, t.y)).rgb + fetch(p + vec2f(t.x, -t.y)).rgb + fetch(p - vec2f(t.x, t.y)).rgb) / 6.0;
    let center = mix(c, base, dn);
    for (var j = -2; j <= 2; j++) {
      for (var i = -2; i <= 2; i++) {
        let d = fetch(p + vec2f(f32(i), f32(j)) * t).rgb;
        let e = d - center;
        let k = exp(-f32(i * i + j * j) / 5.0 - dot(e, e) / (2.0 * sig * sig));
        s += d * k;
        w += k;
      }
    }
    c = s / w;
  }
  var hands = vec4f(0.0);
  if (u.skin.z > 0.5) { hands = textureSampleLevel(touch, samp, p, 0.0); }
  if (u.ext.y > 0.0 || hands.b > 0.0 || u.skin.x != 0.0 || u.skin.y != 0.0) {
    // Haluskan hanya warna kulit, tepi wajah dan mata tetap tajam.
    let k = cbcr(c);
    let tone = smoothstep(0.11, 0.05, distance(k, vec2f(-0.09, 0.1))) * smoothstep(0.12, 0.3, luma(c));
    let much = max(tone * u.ext.y, hands.b);
    if (much > 0.0) {
      var s = c;
      var w = 1.0;
      // Noda dan jerawat lebih kontras: jangkauan dan toleransinya dilebarkan.
      let blot = u.skin.w * step(0.001, hands.b);
      let r = vec2f(0.012 + 0.008 * blot) / size();
      for (var i = 0; i < 28; i++) {
        let d = sqrt((f32(i) + 0.5) / 28.0);
        let an = f32(i) * 2.3999632;
        let e = pick(q + vec2f(cos(an), sin(an)) * d * r).rgb;
        let df = e - c;
        let g = exp(-dot(df, df) / (0.012 + 0.07 * blot) - d * d);
        s += e * g;
        w += g;
      }
      c = mix(c, s / w, much);
    }
    let b = u.skin.x * tone;
    if (b > 0.0) { c = 1.0 - (1.0 - c) * (1.0 - 0.35 * b * (0.4 + 0.6 * c)); } else { c *= 1.0 + 0.35 * b; }
    c *= mix(vec3f(1.0), vec3f(1.0 + 0.05 * u.skin.y, 1.0 - 0.01 * abs(u.skin.y), 1.0 - 0.16 * u.skin.y), tone);
  }
  if (hands.g > 0.0) {
    // Bawah mata: terangkan yang gelap dan kurangi birunya.
    let l = luma(c);
    let up = pow(max(c, vec3f(0.0)), vec3f(0.72)) * vec3f(1.02, 1.0, 0.97);
    c = mix(c, mix(vec3f(luma(up)), up, 0.9), hands.g * (1.0 - smoothstep(0.55, 0.95, l)));
  }
  if (hands.r > 0.0) {
    // Hanya yang terang dan hampir tidak berwarna yang dianggap gigi.
    let l = luma(c);
    let far = max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b));
    let k = hands.r * smoothstep(0.22, 0.45, l) * smoothstep(0.42, 0.2, far);
    c = mix(c, mix(vec3f(pow(l, 0.72)), c, 0.25), k);
  }
  if (u.skin.z > 0.5) {
    let t = textureSampleLevel(tint, samp, p, 0.0);
    if (t.a > 0.0) {
      // Warna riasan mengikuti terang gelap aslinya.
      let l = luma(c);
      let m = clamp(t.rgb * (0.35 + 1.25 * l) + pow(l, 4.0) * 0.25, vec3f(0.0), vec3f(1.0));
      c = mix(c, m, t.a * 0.85);
    }
  }
  if (hands.a > 0.0) {
    var h = vec4f(0.0);
    if (u.extra.z < 0.0) {
      let cell = (0.008 - u.extra.z * 0.045) / size();
      let o = (floor(q / cell) + 0.5) * cell;
      h = (pick(o) + pick(o + cell * 0.25) + pick(o - cell * 0.25)) / 3.0;
    } else {
      h = disk(q, 0.01 + u.extra.z * 0.09, 40);
    }
    c = mix(c, h.rgb / max(h.a, 0.0001), smoothstep(0.1, 0.6, hands.a));
  }
//#akhir
//#bila WARNA
  let sh = u.c3.x;
  if (sh != 0.0) {
    let b = (fetch(p + vec2f(t.x, 0.0)).rgb + fetch(p - vec2f(t.x, 0.0)).rgb + fetch(p + vec2f(0.0, t.y)).rgb + fetch(p - vec2f(0.0, t.y)).rgb) * 0.25;
    c = clamp(c + (c - b) * sh * 2.0, vec3f(0.0), vec3f(1.0));
  }
//#akhir

//#bila ORANG
  if (u.chroma.w > 0.5) {
    let kc = cbcr(u.chroma.rgb);
    let pc = cbcr(c);
    let lo = u.chroma2.x * 0.6;
    let keep = smoothstep(lo, lo + max(u.chroma2.y * 0.5, 0.004), distance(pc, kc));
    // Bagian latar yang lebih gelap dari warna kuncinya adalah bayangan.
    let dark = clamp((luma(u.chroma.rgb) - luma(c)) / max(luma(u.chroma.rgb), 0.05) - 0.12, 0.0, 1.0) * u.extra.w;
    c = mix(c * step(0.0001, keep), c, keep);
    a *= max(keep, dark * 0.9);
    // Tarik balik pantulan warna kunci.
    let dir = normalize(kc + vec2f(0.00001));
    let r = pc - dir * (max(dot(pc, dir), 0.0) * u.chroma2.z);
    let y = dot(c, vec3f(0.299, 0.587, 0.114));
    c = clamp(vec3f(y + 1.402 * r.y, y - 0.34414 * r.x - 0.71414 * r.y, y + 1.772 * r.x), vec3f(0.0), vec3f(1.0));
  }
  let mode = i32(u.ext.z);
  var edge = 0.0;
  if (mode > 0) {
    let m = person(p);
    if (mode == 2) {
      let b = disk(q, 0.01 + u.ext.w * 0.05, 48);
      c = mix(b.rgb / max(b.a, 0.0001), c, m);
    } else {
      if (u.outline.w > 0.0) {
        var far = 0.0;
        for (var i = 0; i < 24; i++) {
          let an = f32(i) * TAU / 24.0;
          let o = place(q + vec2f(cos(an), sin(an)) * u.outline.w / size());
          far = max(far, smoothstep(0.25, 0.6, person(o)));
        }
        edge = far * (1.0 - m);
      }
      a *= m;
    }
  }
//#akhir

//#bila WARNA
  // Warna
  let wide = max(u.tone2.y, max(u.extra.x, abs(u.tone1.y)));
  if (wide > 0.0) {
    // Terang rata-rata di sekitarnya: dasar untuk HDR, brilian, dan otot tegas.
    let l = luma(c);
    let n = luma(disk(q, 0.045, 22).rgb);
    let hdr = u.tone2.y;
    let lift = (1.0 - smoothstep(0.0, 0.55, n)) * (0.95 * hdr + 0.5 * u.tone1.y);
    let tame = smoothstep(0.55, 1.0, n) * (0.28 * hdr + 0.12 * u.tone1.y);
    c *= (1.0 + lift) * (1.0 - tame);
    var fine = (l - n) * (0.75 * hdr + 0.3 * u.tone1.y);
//#bila ORANG
    if (u.extra.x > 0.0 && u.info.y > 0.5) { let e = l - n; fine += e / (1.0 + 7.0 * abs(e)) * 1.1 * u.extra.x * person(p); }
//#akhir
    c = max(c + fine, vec3f(0.0));
    c = max(mix(vec3f(luma(c)), c, 1.0 + 0.16 * hdr), vec3f(0.0));
  }
  c *= exp2(u.c1.x * 1.5);
  if (u.tone1.x != 0.0) { c = pow(max(c, vec3f(0.0)), vec3f(exp2(-u.tone1.x * 0.9))); }
  c *= vec3f(1.0 + u.c1.w * 0.25, 1.0 - u.c2.x * 0.18, 1.0 - u.c1.w * 0.25);
  let l0 = clamp(luma(c), 0.0, 1.0);
  c += (c * 0.9 + 0.06) * u.c2.z * (1.0 - smoothstep(0.0, 0.5, l0));
  if (u.c2.y > 0.0) {
    c += (1.0 - c) * u.c2.y * 0.6 * smoothstep(0.45, 1.0, l0);
  } else {
    c += c * u.c2.y * 0.5 * smoothstep(0.45, 1.0, l0);
  }
  var con = 1.0 + u.c1.y;
  if (u.c1.y < 0.0) { con = 1.0 + u.c1.y * 0.7; }
  c = (c - 0.5) * con + 0.5;
  c = mix(vec3f(luma(c)), c, 1.0 + u.c1.z);
  if (u.tone1.z != 0.0) {
    // Putar rona pada bidang YIQ.
    let y = dot(c, vec3f(0.299, 0.587, 0.114));
    let iq = rot(vec2f(dot(c, vec3f(0.596, -0.274, -0.322)), dot(c, vec3f(0.211, -0.523, 0.312))), u.tone1.z * 3.1415927);
    c = vec3f(y + 0.956 * iq.x + 0.621 * iq.y, y - 0.272 * iq.x - 0.647 * iq.y, y - 1.106 * iq.x + 1.703 * iq.y);
  }
  c = clamp(c, vec3f(0.0), vec3f(1.0));
  if (u.c3.z > 0.0) {
    let s = u.texel.w;
    c = mix(c, textureSampleLevel(lut, samp, (c * (s - 1.0) + 0.5) / s, 0.0).rgb, u.c3.z);
  }
  if (u.tone1.w > 0.0) { c = mix(c, c * 0.72 + vec3f(0.15, 0.15, 0.165), u.tone1.w); }
  if (u.lamp.z > 0.0 || u.lamp2.w > 0.0) {
    // Cahaya buatan: jatuh dari satu titik, lebih kuat di permukaan yang menghadapnya.
    let sz = size();
    let d = (v.uv - u.lamp.xy) * sz / sz.y;
    let e = vec2f(0.014) / sz;
    let g = vec2f(luma(pick(q + vec2f(e.x, 0.0)).rgb) - luma(pick(q - vec2f(e.x, 0.0)).rgb), luma(pick(q + vec2f(0.0, e.y)).rgb) - luma(pick(q - vec2f(0.0, e.y)).rgb));
    let n = normalize(vec3f(g * -1.6, 1.0));
    let face = max(dot(n, normalize(vec3f(-d, 0.45))), 0.0);
    let fall = exp(-dot(d, d) / (2.0 * u.lamp.w * u.lamp.w));
    c *= 1.0 - 0.75 * u.lamp2.w * (1.0 - fall);
    let l = u.lamp2.rgb * u.lamp.z * fall * (0.25 + 0.95 * face);
    c = c * (1.0 + 0.95 * l) + l * 0.13;
    // Bagian yang terlalu terang dilunakkan tanpa kehilangan warnanya.
    let top = max(c.r, max(c.g, c.b));
    if (top > 0.8) { c *= (0.8 + 0.2 * (1.0 - exp(-(top - 0.8) / 0.2))) / top; }
  }
  if (u.tone2.x > 0.0) {
    let g = floor(v.uv * size() * 540.0);
    let r = hash(g + floor(u.tone2.z * 24.0) * 13.0) + hash(g + 91.0 + floor(u.tone2.z * 24.0) * 7.0) - 1.0;
    c = clamp(c + r * 0.28 * u.tone2.x * (1.0 - 0.5 * luma(c)), vec3f(0.0), vec3f(1.0));
  }
  if (u.c2.w != 0.0) {
    let k = smoothstep(0.25, 0.75, length(v.uv - 0.5));
    if (u.c2.w > 0.0) { c *= 1.0 - u.c2.w * k; } else { c += (1.0 - c) * -u.c2.w * k; }
  }
//#akhir
//#tanpa WARNA
  c = clamp(c, vec3f(0.0), vec3f(1.0));
//#akhir
//#bila FX
  if (u.fx[0].x > 0.0) {
    let r = stylize(c, a, v.uv, foot);
    c = r.rgb;
    a = r.a;
  }
//#akhir
//#bila ORANG
  if (edge > 0.0) {
    c = (c * a + u.outline.rgb * edge) / max(a + edge, 0.0001);
    a = min(a + edge, 1.0);
  }
//#akhir

//#bila BENTUK
  // Masker, di ruang klip dengan rasio yang benar
  let shape = i32(u.mask2.w);
  if (shape > 0) {
    let asp = u.texel.z;
    let m0 = (v.uv - 0.5 - u.mask.xy) * vec2f(asp, 1.0);
    let cs = cos(u.mask2.x);
    let sn = sin(u.mask2.x);
    let m = vec2f(m0.x * cs + m0.y * sn, -m0.x * sn + m0.y * cs);
    let hs = max(u.mask.zw * 0.5 * vec2f(asp, 1.0), vec2f(0.0005));
    let mn = min(hs.x, hs.y);
    var d = 0.0;
    if (shape == 1) {
      d = (length(m / hs) - 1.0) * mn;
    } else if (shape == 2) {
      let e = abs(m) - hs;
      d = length(max(e, vec2f(0.0))) + min(max(e.x, e.y), 0.0);
    } else if (shape == 3) {
      d = m.y;
    } else if (shape == 4) {
      d = abs(m.y) - hs.y;
    } else if (shape == 5) {
      d = heart(vec2f(m.x / hs.x * 0.6, 0.55 - m.y / hs.y * 0.55)) * mn / 0.58;
    } else {
      d = star(m / hs * vec2f(1.0, 0.95), 1.0) * mn;
    }
    let f = max(u.mask2.y * 0.5, foot.y / max(u.crop.w - u.crop.y, 0.01) * 0.5 + 0.00001);
    var ma = 1.0 - smoothstep(-f, f, d);
    if (u.mask2.z > 0.5) { ma = 1.0 - ma; }
    a *= ma;
  }
  let wk = i32(u.wipe.x);
  if (wk > 0) {
    let k = u.wipe.y;
    var w = v.canvas;
    if (u.canvas.w > 0.5) { w = v.uv; }
    let e = k * 1.02 - 0.01;
    let asp = vec2f(u.wipe.w, 1.0);
    let full = length(asp) * 0.5 + 0.01;
    var d = 0.0; // positif = terlihat
    switch (wk) {
      case 1: { d = w.x - (1.0 - e); }
      case 2: { d = w.y - (1.0 - e); }
      case 3: { d = k * full - length((w - 0.5) * asp); }
      case 4: { d = e - w.x; }
      case 5: { d = e - w.y; }
      case 6: { d = e * 0.5 - abs(w.x - 0.5); }
      case 7: { d = e - fract(atan2(w.x - 0.5, 0.5 - w.y) / TAU + 1.0); }
      case 8: { d = (e - fract(w.y * 8.0)) * 0.3; }
      case 9: { d = e - (w.x + w.y) * 0.5; }
      case 10: { d = -star((w - 0.5) * asp / max(k * full * 2.7, 0.0001), 1.0) * k * full; }
      default: { d = wipe2(wk, w, asp, k); }
    }
    if (wk == 27) {
      // Tepi yang membara.
      let b = smoothstep(0.05, 0.0, d);
      c = mix(c, mix(vec3f(0.12, 0.03, 0.0), vec3f(1.0, 0.55, 0.12), smoothstep(0.035, 0.008, d)), b);
    }
    if (wk >= 35) {
      // Pita warna di tepi, seperti grafis bergerak.
      let a1 = vec3f(1.0, 0.36, 0.42); let a2 = vec3f(1.0, 0.79, 0.23); let a3 = vec3f(0.16, 0.71, 0.96);
      let b = max(d, 0.0) / 0.035;
      if (b < 3.0 && k < 0.999) { c = select(select(a3, a2, b < 2.0), a1, b < 1.0); a = max(a, step(0.0, d)); }
    }
    a *= smoothstep(-0.008, 0.008, d);
    if (k <= 0.0) { a = 0.0; }
  }
//#akhir
  a *= u.c3.w;
//#bila BENTUK
  let bm = i32(u.ext.x);
  if (bm > 0) {
    let b = textureSampleLevel(back, samp, v.canvas, 0.0).rgb;
    c = vec3f(blend1(b.r, c.r, bm), blend1(b.g, c.g, bm), blend1(b.b, c.b, bm));
  }
//#akhir
  return vec4f(c * a, a);
}
