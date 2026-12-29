#version 100
precision mediump float;
varying lowp vec2 uv;
uniform sampler2D Texture;
uniform vec2 u_texel_size;
void main() {
    vec2 t = u_texel_size * 10.0;
    vec3 c = texture2D(Texture, uv).rgb * 0.24;
    c += texture2D(Texture, uv + vec2( t.x,  0.0)).rgb * 0.12;
    c += texture2D(Texture, uv + vec2(-t.x,  0.0)).rgb * 0.12;
    c += texture2D(Texture, uv + vec2( 0.0,  t.y)).rgb * 0.12;
    c += texture2D(Texture, uv + vec2( 0.0, -t.y)).rgb * 0.12;
    c += texture2D(Texture, uv + vec2( t.x,  t.y)).rgb * 0.07;
    c += texture2D(Texture, uv + vec2(-t.x,  t.y)).rgb * 0.07;
    c += texture2D(Texture, uv + vec2( t.x, -t.y)).rgb * 0.07;
    c += texture2D(Texture, uv + vec2(-t.x, -t.y)).rgb * 0.07;
    vec2 p = uv - 0.5;
    float vig = clamp(1.0 - 0.65 * dot(p, p), 0.35, 1.0);
    gl_FragColor = vec4(c * 0.34 * vig, 1.0);
}
