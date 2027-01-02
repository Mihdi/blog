#version 300 es
precision highp float;
in vec4 blood;
out vec4 field; // how much there is, and how much of it is fresh
void main() {
  vec2 p = gl_PointCoord * 2. - 1.;
  float k = max(1. - dot(p, p), 0.);
  k *= k * blood.x;
  field = vec4(k, k * blood.y, 0., 0.);
}
