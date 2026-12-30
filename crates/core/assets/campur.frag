#version 440
// Mode campuran overlay di pratinjau. Rumusnya sama dengan filter `blend` FFmpeg yang dipakai saat render.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float cara;
    float sudut;
    vec2 pusat;
    vec2 ukuran;
    vec2 kanvas;
};
layout(binding = 1) uniform sampler2D atas;
layout(binding = 2) uniform sampler2D bawah;

vec3 campur(vec3 a, vec3 b) {
    int m = int(cara + 0.5);
    if (m == 1) return 1.0 - (1.0 - a) * (1.0 - b);
    if (m == 2) return a * b;
    if (m == 3) return mix(2.0 * a * b, 1.0 - 2.0 * (1.0 - a) * (1.0 - b), step(0.5, a));
    if (m == 4) return min(a + b, 1.0);
    if (m == 5) return max(a, b);
    if (m == 6) return min(a, b);
    if (m == 7) return mix(2.0 * a * b, 1.0 - 2.0 * (1.0 - a) * (1.0 - b), step(0.5, b));
    if (m == 8) return abs(a - b);
    return b;
}

void main() {
    vec4 t = texture(atas, qt_TexCoord0);
    vec3 warna = t.a > 0.0 ? t.rgb / t.a : vec3(0.0);
    vec2 d = (qt_TexCoord0 - 0.5) * ukuran;
    vec2 p = pusat + vec2(cos(sudut) * d.x - sin(sudut) * d.y, sin(sudut) * d.x + cos(sudut) * d.y);
    vec3 dasar = texture(bawah, p / kanvas).rgb;
    fragColor = vec4(campur(dasar, warna) * t.a, t.a) * qt_Opacity;
}
