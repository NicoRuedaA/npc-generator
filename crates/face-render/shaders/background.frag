layout(location = 0) in vec2 vScreen;
layout(location = 0) out vec4 color;
float hash21(vec2 p) {
  vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.103, 0.0973));
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
float noise2(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), f.x), mix(hash21(i + vec2(0.0, 1.0)), hash21(i + 1.0), f.x), f.y);
}

void main() {
  vec2 p = (vScreen - vec2(0.52, 0.6)) * vec2(uAspect, 1.0);
  float pool = exp(-dot(p / vec2(0.6, 0.52), p / vec2(0.6, 0.52)) * 1.4);
  float spill = 0.22 * (1.0 - smoothstep(-0.1, 1.1, vScreen.x));
  float sweep = mix(0.72, 1.0, smoothstep(0.0, 0.6, vScreen.y));
  float mottle = 1.0 + 0.014 * (noise2(vScreen * vec2(uAspect, 1.0) * 5.0) - 0.5) + 0.008 * (noise2(vScreen * vec2(uAspect, 1.0) * 17.0) - 0.5);
  vec3 radiance = uPaper * (0.36 + 1.3 * pool + spill) * sweep * mottle;
  color = vec4(radiance, 1.0);
}
