#version 300 es
// Draws what has flowed together. Lengths are CSS pixels, y goes down.
precision highp float;

uniform sampler2D letters; // softened cover, distance to the edge, when formed, when drained
uniform sampler2D flow; // the grains, added up
uniform vec2 size;
uniform float em, now, sharp;
uniform int count;
uniform vec4 drops[24]; // x, tail, head, seed
uniform vec2 shapes[24]; // radius of the head, of the trail
in vec2 at;
out vec4 colour;

const vec3 PALE = vec3(.937, .902, .824);
const float SKIN = .36;

// The larger of two, with a fillet between them, as surfaces in a liquid have.
float join(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.) / k;
  return max(a, b) + h * h * k * .25;
}

float run(vec2 p, int i) {
  vec4 d = drops[i];
  vec2 r = shapes[i] * em;
  if (r.x < .05 || abs(p.x - d.x) > em * .35) return -9.;
  // Nobody runs in a straight line.
  float sway = (sin(p.y / em * 2.3 + d.w * 40.) + .5 * sin(p.y / em * 5.1 + d.w * 90.)) * em * .016;
  float x = p.x - d.x - sway * smoothstep(0., em * .5, p.y - d.y);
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

// The real letter takes over from the grains that have arrived in it, and then
// empties from the top.
float letter(vec4 l) {
  float grown = smoothstep(-.22, .2, now - l.b);
  float s = min(l.g, em * .05) - (1. - grown) * em * .075;
  return -join(-s, -(l.a - now) * em * 1.5, em * .06);
}

float loose(vec2 p) {
  return (min(texture(flow, p / size).r, 1.3) - SKIN) * em * .09;
}

float skin(vec2 p) {
  return join(join(loose(p), letter(texture(letters, p / size)), em * .05), runs(p), em * .07);
}

float dome(float f) {
  float r = em * .06;
  f = clamp(f, 0., r);
  return sqrt(f * (2. * r - f));
}

// The surface: round over what is loose, and as round as the softened letter
// over a letter, so that it has no ridge in the middle.
float height(vec2 p) {
  vec4 l = texture(letters, p / size);
  float a = l.r * em * .1 * smoothstep(0., em * .06, letter(l) + em * .02);
  float w = max(texture(flow, p / size).r - SKIN * .7, 0.);
  float b = em * .13 * (1. - exp(-w * 1.5));
  return join(join(a, b, em * .05), dome(runs(p)), em * .07);
}

void main() {
  vec4 l = texture(letters, at / size);
  float inked = letter(l), run = runs(at);
  float f = skin(at);
  float wet = 0.;
  const float e = .6;
  if (f > -em * .05) {
    vec2 g = vec2(skin(at + vec2(e, 0.)) - skin(at - vec2(e, 0.)),
                  skin(at + vec2(0., e)) - skin(at - vec2(0., e))) / (2. * e);
    wet = smoothstep(-.7, .7, f * sharp / max(length(g), .12));
  }

  // What the blood leaves behind: a stain first, and white soon after.
  float soft = .7 / sharp;
  float gone = now - l.a;
  float drawn = smoothstep(-soft, soft, l.g) * smoothstep(-.06, .02, gone);
  vec3 stain = mix(vec3(.78, .10, .12), vec3(.93, .55, .48), smoothstep(-.02, .22, gone));
  stain = mix(stain, PALE, smoothstep(.12, .6, gone));

  vec3 blood = vec3(0.);
  if (wet > 0.) {
    const float d = 1.1;
    vec2 slope = vec2(height(at + vec2(d, 0.)) - height(at - vec2(d, 0.)),
                      height(at + vec2(0., d)) - height(at - vec2(0., d))) / (2. * d);
    vec3 n = normalize(vec3(-slope * .85, 1.));
    vec2 w = texture(flow, at / size).rg;
    float fresh = w.r > .01 ? clamp(w.g / w.r, 0., 1.) : 0.;
    fresh = mix(fresh, .25, smoothstep(.3, 0., w.r));
    // Thin blood lets the light through again.
    float still = smoothstep(-.05 * em, .03 * em, inked - max(run, loose(at)));
    float thin = smoothstep(.22, 0., l.a - now) * still;
    blood = mix(vec3(.42, .0, .022), vec3(.84, .025, .045), fresh);
    blood = mix(blood, vec3(.80, .09, .11), thin);
    // The moon stands on the right.
    vec3 moon = normalize(vec3(.55, -.6, .75));
    blood *= .72 + .42 * max(dot(n, moon), 0.);
    float shine = pow(max(dot(n, normalize(moon + vec3(0., 0., 1.))), 0.), 46.);
    // A thread of a pixel or two has no room for a highlight.
    float room = max(still, smoothstep(.45, 1., w.r));
    blood += vec3(1., .80, .72) * shine * .42 * (1. - thin) * room;
  }

  colour = vec4(mix(stain * drawn, blood, wet), mix(drawn, 1., wet));
}
