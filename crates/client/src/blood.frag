#version 300 es
// Draws one sentence in blood. Lengths are CSS pixels, y goes down.
precision highp float;

uniform sampler2D letters; // softened cover, distance to the edge, when written, when drained
uniform vec2 size;
uniform float em, now, sharp;
uniform int count;
uniform vec4 drops[24]; // x, tail, head, seed
uniform vec2 shapes[24]; // radius of the head, of the trail
in vec2 at;
out vec4 colour;

const vec3 PALE = vec3(.937, .902, .824);

// The larger of two, with a fillet between them, as surfaces in a liquid have.
float join(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.) / k;
  return max(a, b) + h * h * k * .25;
}

// How deep inside the blood in a letter this is. It runs along the strokes with
// a round front, swells a little, and sinks away from the top.
float stroke(vec4 l) {
  float age = now - l.b;
  float front = age * em * 3.4;
  float swell = smoothstep(0., .16, age) * (1. - .75 * smoothstep(.16, .6, age));
  float s = l.g + em * .009 * swell;
  return -join(-s, -front, em * .07);
}

float run(vec2 p, int i) {
  vec4 d = drops[i];
  vec2 r = shapes[i] * em;
  if (r.x < .05 || abs(p.x - d.x) > em * .35) return -9.;
  // Nobody runs in a straight line.
  float sway = (sin(p.y / em * 2.3 + d.w * 40.) + .5 * sin(p.y / em * 5.1 + d.w * 90.)) * em * .016;
  float x = p.x - d.x - sway * smoothstep(0., em * .5, p.y - d.y);
  if (abs(x) > em * .3) return -9.;
  float y = clamp(p.y, d.y, d.z);
  float along = (y - d.y) / max(d.z - d.y, 1.);
  float trail = r.y * mix(.5, 1.1, along * along) - length(vec2(x, p.y - y));
  vec2 q = vec2(x, p.y - d.z);
  if (q.y < 0.) q.y *= .3;
  return join(trail, r.x - length(q), em * .08);
}

float runs(vec2 p) {
  float f = -9.;
  for (int i = 0; i < count; i++) f = join(f, run(p, i), em * .07);
  return f;
}

float letter(vec4 l) {
  // Above this line it is already empty.
  return -join(-stroke(l), -(l.a - now) * em * 1.5, em * .06);
}

float dome(float f) {
  float r = em * .06;
  f = clamp(f, 0., r);
  return sqrt(f * (2. * r - f));
}

// The surface. Over a letter it is as round as the softened letter is, so that
// it has no ridge in the middle.
float height(vec2 p) {
  vec4 l = texture(letters, p / size);
  float a = l.r * em * .1 * smoothstep(0., em * .06, letter(l) + em * .02);
  float wave = sin(p.x / em * 7. - now * 6. + 3. * sin(p.y / em * 4. + now * 3.));
  return join(a * (1. + .1 * wave), dome(runs(p)), em * .07);
}

void main() {
  vec4 l = texture(letters, at / size);
  float soft = .7 / sharp;
  float inked = letter(l), run = runs(at);
  float f = join(inked, run, em * .07);
  float wet = smoothstep(-soft, soft, f);

  // What the blood leaves behind: a stain first, and white soon after.
  float gone = now - l.a;
  float drawn = smoothstep(-soft, soft, l.g) * step(l.b, now);
  vec3 stain = mix(vec3(.78, .10, .12), vec3(.93, .55, .48), smoothstep(-.02, .22, gone));
  stain = mix(stain, PALE, smoothstep(.12, .6, gone));

  vec3 blood = vec3(0.);
  if (wet > 0.) {
    float e = .75;
    vec2 slope = vec2(height(at + vec2(e, 0.)) - height(at - vec2(e, 0.)),
                      height(at + vec2(0., e)) - height(at - vec2(0., e))) / (2. * e);
    vec3 n = normalize(vec3(-slope * .8, 1.));
    // It comes out bright and darkens in the air, and thin blood lets the light
    // through again.
    float still = smoothstep(-.05 * em, .03 * em, inked - run);
    float old = mix(.55, smoothstep(.0, .9, now - l.b), still);
    float thin = smoothstep(.22, 0., l.a - now) * still;
    blood = mix(vec3(.86, .03, .05), vec3(.56, .0, .03), old);
    blood = mix(blood, vec3(.80, .09, .11), thin);
    // The moon stands on the right.
    vec3 moon = normalize(vec3(.55, -.6, .75));
    blood *= .72 + .42 * max(dot(n, moon), 0.);
    float shine = pow(max(dot(n, normalize(moon + vec3(0., 0., 1.))), 0.), 46.);
    blood += vec3(1., .80, .72) * shine * .38 * (1. - thin);
  }

  float a = mix(drawn, 1., wet);
  colour = vec4(mix(stain * drawn, blood, wet), a);
}
