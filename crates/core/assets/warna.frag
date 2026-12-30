#version 440
// Warna lanjutan di pratinjau. Tabelnya dibuat mesin yang sama dengan render.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float area;
};
layout(binding = 1) uniform sampler2D gambar;
layout(binding = 2) uniform sampler2D tabel;
layout(binding = 3) uniform sampler2D luas;

const float N = 33.0;

vec3 ambil(vec3 i, float k) {
    vec2 p = vec2(i.r + i.b * N, i.g + k * N) + 0.5;
    return texture(tabel, p / vec2(N * N, N * 4.0)).rgb;
}

// Interpolasi tetrahedral, sama seperti lut3d di FFmpeg.
vec3 cari(vec3 c, float k) {
    vec3 s = clamp(c, 0.0, 1.0) * (N - 1.0);
    vec3 a = min(floor(s), N - 2.0), d = s - a;
    vec3 g = step(d.yzx, d.xyz), l = 1.0 - g;
    vec3 i1 = min(g, l.zxy), i2 = max(g, l.zxy);
    float hi = max(d.r, max(d.g, d.b)), lo = min(d.r, min(d.g, d.b)), mid = d.r + d.g + d.b - hi - lo;
    return ambil(a, k) * (1.0 - hi) + ambil(a + i1, k) * (hi - mid) + ambil(a + i2, k) * (mid - lo) + ambil(a + 1.0, k) * lo;
}

void main() {
    vec4 t = texture(gambar, qt_TexCoord0);
    vec3 c = cari(t.a > 0.0 ? t.rgb / t.a : vec3(0.0), 0.0);
    vec3 m = texture(luas, qt_TexCoord0).rgb;
    if (area > 0.5) c = mix(c, cari(c, 1.0), m.r);
    if (area > 1.5) c = mix(c, cari(c, 2.0), m.g);
    if (area > 2.5) c = mix(c, cari(c, 3.0), m.b);
    fragColor = vec4(c * t.a, t.a) * qt_Opacity;
}
