// Uniforms of both stages; the renderer reads this layout to place values by name.
layout(std140, set = 0, binding = 0) uniform Uniforms {
  vec3 uPaper; // linear paper tint (kit colour family)
  float uAspect;
  vec2 uPan; // camera yaw and pitch: the place turns with the camera
  float uHalfView; // tangent of half the vertical field of view
  vec4 uPlaceMap; // photographed place on, brightness, levels, unused
  int uPlace; // see Lighting in lighting.rs
};
