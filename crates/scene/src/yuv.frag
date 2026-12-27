#version 100
precision mediump float;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    vec3 yuv = texture2D(Texture, uv).rgb;
    float y = yuv.r - 0.0625;
    float u = yuv.g - 0.5;
    float v = yuv.b - 0.5;
    float r = clamp(1.164 * y + 1.596 * v, 0.0, 1.0);
    float g = clamp(1.164 * y - 0.391 * u - 0.813 * v, 0.0, 1.0);
    float b = clamp(1.164 * y + 2.018 * u, 0.0, 1.0);
    gl_FragColor = vec4(r, g, b, color.a);
}
