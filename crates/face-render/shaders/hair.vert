layout(location = 0) in vec3 aPosition;  // centreline
layout(location = 1) in vec3 aNormal;    // unit tangent, root to tip
layout(location = 2) in vec3 aUv;        // ribbon side (0/1), t along the strand, width boost (hanging hair)
layout(location = 4) in vec4 aSurface;   // half-width (m), random, visibility in the volume, kind
layout(location = 3) in uint aRoot;      // head vertex under the root
layout(location = 0) out vec3 vObject;
layout(location = 1) out vec3 vViewPosition;
layout(location = 2) out vec3 vTangent;
layout(location = 3) out vec4 vStrand;   // t, random, kind, coverage
layout(location = 4) out float vAmbient; // root AO x visibility in the volume
void main() {
  vec3 tangent = normalize(aNormal);
  vec3 side = cross(tangent, uCameraPosition - aPosition);
  float sideLength = length(side);
  side = sideLength > 1e-9 ? side / sideLength : normalize(cross(tangent, abs(tangent.y) < 0.9 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0)));
  float depth = max(-(uView * vec4(aPosition, 1.0)).z, 1e-3);
  float pixel = 2.0 * depth / (uProjection[1][1] * uViewport.y);
  // Hanging hair widens both its fibre width and its pixel minimum, so its
  // coverage holds at every resolution.
  float boost = 1.0 + aUv.z;
  float trueWidth = aSurface.x * uStrandWidthScale * boost;
  float halfWidth = max(trueWidth, 0.5 * uStrandMinPixels * pixel * boost);
  vec3 position = aPosition + side * halfWidth * (aUv.x * 2.0 - 1.0);
  vec4 view = uView * vec4(position, 1.0);
  vObject = position;
  vViewPosition = view.xyz;
  vTangent = mat3(uView) * tangent;
  vStrand = vec4(aUv.y, aSurface.y, aSurface.w, clamp(trueWidth / halfWidth, 0.0, 1.0));
  int index = uAoBase + int(aRoot);
  int width = textureSize(uAoTexture, 0).x;
  float occlusion = texelFetch(uAoTexture, ivec2(index % width, index / width), 0).r;
  vAmbient = occlusion * aSurface.z;
  gl_Position = uProjection * view;
  gl_Position = targetClip(gl_Position);
}
