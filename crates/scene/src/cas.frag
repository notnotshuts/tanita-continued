#version 100
precision mediump float;
varying lowp vec2 uv;
uniform sampler2D Texture;
uniform vec2 u_texel_size;
uniform float u_sharpness;
uniform float u_warm;
void main() {
    vec3 c = texture2D(Texture, uv).rgb;
    if (u_sharpness > 0.0) {
        vec3 n = texture2D(Texture, uv + vec2(0.0, -u_texel_size.y)).rgb;
        vec3 s = texture2D(Texture, uv + vec2(0.0,  u_texel_size.y)).rgb;
        vec3 w = texture2D(Texture, uv + vec2(-u_texel_size.x, 0.0)).rgb;
        vec3 e = texture2D(Texture, uv + vec2( u_texel_size.x, 0.0)).rgb;
        vec3 mn = min(min(min(n, s), min(w, e)), c);
        vec3 mx = max(max(max(n, s), max(w, e)), c);
        vec3 amp = clamp(min(mn, 1.0 - mx) / max(mx, vec3(0.001)), 0.0, 1.0);
        vec3 k = -sqrt(amp) * mix(0.04, 0.14, clamp(u_sharpness, 0.0, 1.0));
        c = clamp((c + (n + s + w + e) * k) / (1.0 + 4.0 * k), 0.0, 1.0);
    }
    if (u_warm > 0.0) {
        vec3 graded = c * vec3(1.04, 1.01, 0.96);
        vec2 p = uv - 0.5;
        graded *= 1.03 - 0.18 * dot(p, p);
        c = clamp(mix(c, graded, clamp(u_warm, 0.0, 1.0)), 0.0, 1.0);
    }
    gl_FragColor = vec4(c, 1.0);
}
