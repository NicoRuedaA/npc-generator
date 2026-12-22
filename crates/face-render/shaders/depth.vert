layout(location = 0) in vec3 aPosition;
layout(location = 1) in vec3 aNormal;  // strands: unit tangent
layout(location = 2) in vec2 aUv;      // strands: ribbon side, root-to-tip t
layout(location = 4) in vec4 aFieldB;  // skin fields; w = eyeSocket
layout(location = 8) in vec4 aSurface; // strands: half-width (m), random
// Light maps skip the eye-socket lining: it rolls behind the eyeball, where
// it would only shadow the visible lid margin from inside the eye.
// Strands (uStrand = 1) expand across the light direction to at least
// uMinHalfWidth (about a shadow-map texel); the width they lack becomes a
// stochastic coverage that the PCF kernel averages into a partial shadow.
// Hair scales its widths by uStrandWidthScale (level of detail) and its
// coverage by uCoverageScale (fibres transmit part of the light).
layout(location = 0) out float vClip;
layout(location = 1) out float vCoverage;
layout(location = 2) out float vRandom;
layout(location = 3) out float vSocket;
void main() {
  vec3 position = aPosition;
  vCoverage = 1.0;
  vRandom = 0.0;
  vSocket = uSkipSocket == 1 && uClip.z > 0.5 ? aFieldB.w : 0.0;
  if (uStrand == 1) {
    vec3 tangent = normalize(aNormal);
    vec3 side = cross(tangent, uLightDirection);
    float sideLength = length(side);
    side = sideLength > 1e-6 ? side / sideLength : normalize(cross(tangent, abs(tangent.y) < 0.9 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0)));
    float trueWidth = aSurface.x * uStrandWidthScale;
    float halfWidth = max(trueWidth, uMinHalfWidth);
    vCoverage = trueWidth / halfWidth * uCoverageScale;
    vRandom = aSurface.y;
    position += side * halfWidth * (aUv.x * 2.0 - 1.0);
  }
  vClip = uClip.z > 0.5 ? position.y + 0.12 * (position.z - uClip.y) - (uClip.x - 0.001) : 1.0;
  gl_Position = uLightMatrix * vec4(position, 1.0);
  gl_Position = targetClip(gl_Position);
}
