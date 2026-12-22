// Uniforms of both stages; the renderer reads this layout to place values by name.
layout(std140, set = 0, binding = 0) uniform Uniforms {
  mat4 uLightMatrix;
  vec3 uClip; // collar plane height, collar plane z, enabled (skin draws only)
  int uSkipSocket;
  int uStrand;
  vec3 uLightDirection; // world, towards the light
  float uMinHalfWidth;
  float uStrandWidthScale;
  float uCoverageScale;
};
