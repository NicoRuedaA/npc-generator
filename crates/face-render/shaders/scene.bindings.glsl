layout(set = 0, binding = 1) uniform sampler sNearest;
layout(set = 0, binding = 2) uniform sampler sLinear;
layout(set = 0, binding = 3) uniform samplerShadow sCompare;
layout(set = 0, binding = 4) uniform texture2D tOcclusion;
layout(set = 0, binding = 5) uniform texture2D tKeyShadow;
// The same depth map again, read as plain numbers.
layout(set = 0, binding = 6) uniform texture2D tKeyDepth;
layout(set = 0, binding = 7) uniform texture2D tRimShadow;
layout(set = 0, binding = 8) uniform texture2D tSkinTable;
// Fine detail of a scanned skin, in the texture layout of the face.
layout(set = 0, binding = 9) uniform texture2D tSkinRelief;
layout(set = 0, binding = 10) uniform texture2D tSkinTone;
#define uAoTexture sampler2D(tOcclusion, sNearest)
#define uShadowMap sampler2DShadow(tKeyShadow, sCompare)
#define uShadowDepth sampler2D(tKeyDepth, sNearest)
#define uRimShadowMap sampler2DShadow(tRimShadow, sCompare)
#define uSkinLut sampler2D(tSkinTable, sLinear)
#define uSkinRelief sampler2D(tSkinRelief, sLinear)
#define uSkinTone sampler2D(tSkinTone, sLinear)
