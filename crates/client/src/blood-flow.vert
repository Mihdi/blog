#version 300 es
// Moves one grain of blood. First it is part of a scrawl that never holds still,
// then it flows to its place in the real letters. Lengths are sizes of a letter.
precision highp float;

layout(location = 0) in vec4 way; // from, to
layout(location = 1) in vec4 life; // when written, when it leaves, size, where on the thread
uniform vec2 size; // of the canvas
uniform float now, grain; // grain: pixels in one size of a letter
out vec4 blood;

float hash(vec2 p) {
  p = fract(p * vec2(.1031, .1030));
  p += dot(p, p.yx + 33.33);
  return fract((p.x + p.y) * p.x * 7.13 + p.y);
}
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * f * (f * (f * 6. - 15.) + 10.);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x),
             mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float stream(vec2 p, float t) {
  return noise(p + vec2(t, -t * .6)) + .45 * noise(p * 2.1 - vec2(t * 1.3, t * .4) + 17.);
}
// A current without sources: what flows into a spot flows out of it again.
vec2 current(vec2 p, float t) {
  const float e = .08;
  return vec2(stream(p + vec2(0, e), t) - stream(p - vec2(0, e), t),
              stream(p - vec2(e, 0), t) - stream(p + vec2(e, 0), t)) / (2. * e);
}

void main() {
  float age = now - life.x;
  float t = clamp((now - life.y) / 1.05, 0., 1.);
  float e = t * t * t * (t * (t * 6. - 15.) + 10.);
  float off = sin(3.14159 * t);

  // The scrawl lives: it drifts, sinks, and waves run along it.
  vec2 p = way.xy;
  float loose = smoothstep(0., 1.8, age);
  p += current(p * 1.05 + 5., now * .55) * (.015 + .1 * loose);
  p.y += .17 * loose * noise(vec2(way.x * 2.7, 3. + way.y)) ;
  p.x += .03 * sin(life.w * 2.4 - now * 5.);
  // On its way it is carried by one larger current.
  vec2 at = mix(p, way.zw, e);
  at += current(at * .8 + 31., now * .7) * .24 * off;
  at.y += .16 * off * off;

  // Swellings travel along the thread, as in something that is being pumped.
  float pulse = .5 + .5 * sin(life.w * 1.9 - now * 7.);
  float wide = life.z * mix(.84, 1.28, pulse * pulse);
  wide *= mix(.55, 1., smoothstep(0., .14, age)) * (1. + .7 * exp(-age * 7.) * smoothstep(0., .08, age));
  wide = mix(wide, .9, e) * 1.;
  float left = 1. - smoothstep(.93, 1.25, (now - life.y) / 1.05);
  // In flight it pools: wider, flatter, and without a trace of the thread.
  float pool = 1. + .95 * smoothstep(0., .8, off);
  float r = .062 * wide * pool;
  // Thin parts of the thread have to hold together too.
  float much = .235 * clamp(1. / wide, .75, 1.7) / pow(pool, 1.6);

  float fresh = exp(-age * 1.6) + .22 * off + .22 * pulse;
  blood = vec4(left * much, clamp(fresh, 0., 1.), 0., 0.);
  gl_PointSize = 2. * r * grain;
  gl_Position = vec4(at / size * 2. - 1., 0., 1.);
  if (age < 0. || left <= 0.) gl_Position = vec4(9., 9., 9., 1.);
}
