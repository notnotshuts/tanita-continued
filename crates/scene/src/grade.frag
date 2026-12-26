#version 100
precision mediump float;
varying lowp vec2 uv;
uniform sampler2D Texture;
void main(){
 vec3 c=texture2D(Texture,uv).rgb;
 vec2 p=uv-0.5;
 gl_FragColor=vec4(c*(1.06-0.42*dot(p,p)),1.0);
}
