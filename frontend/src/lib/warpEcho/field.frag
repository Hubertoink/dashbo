precision highp float;
uniform vec2 size;
uniform vec4 windowUV;
uniform float aspect, phase, density, bend, opening, glow, grain, warp, shift, paperGrain;
uniform vec3 halo, rim, core;
const float tau = 6.28318530718;

float noiseAt(vec2 cell) {
  vec3 p = fract(vec3(cell.xyx) * vec3(0.1031, 0.1030, 0.0973));
  p += dot(p, p.yzx + 33.33);
  return fract((p.x + p.y) * p.z);
}
void main() {
  vec2 uv = windowUV.xy + gl_FragCoord.xy / size * windowUV.zw;
  float x = (uv.x - 0.5) * aspect;
  float y = uv.y - 0.576;
  // Bend and twist the wave field about its centre as each train travels outwards.
  float cycle = phase * tau;
  float envelope = smoothstep(0.06, 0.51, abs(y));
  float twist = warp * envelope * (0.50 * sin(7.5 * y - cycle) + 0.22 * sin(13.0 * y + cycle));
  vec2 twisted = mat2(cos(twist), sin(twist), -sin(twist), cos(twist)) * vec2(x,y);
  x = twisted.x + warp * envelope * 0.11 * sin(11.0 * twisted.y + cycle);
  y = twisted.y + warp * envelope * 0.055 * sin(10.0 * twisted.x - cycle);
  float depth = abs(y);
  // Elliptical sections of a widening cone. Angle limits each ring to two soft caps.
  float r = length(vec2(x * (0.18 + 1.55 * bend), y));
  float angle = abs(x) / max(depth, 0.025);
  float aperture = 0.055 + 0.235 * opening;
  float emerge = smoothstep(aperture, aperture + 0.155, depth);
  float spread = 0.67 + 0.27 * smoothstep(0.25, 0.58, depth);
  float cap = exp(-pow(angle / spread, 3.2));
  float band = log(1.0 + 2.6 * r) / 2.6 * density * 4.12 - phase - 0.68;
  float d = abs(fract(band + 0.5) - 0.5);
  // Opposing offsets separate the chosen rim and core inks along the ring normal.
  float offset = shift * (0.18 + 0.065 * sin(cycle + 4.0 * x + 3.0 * y));
  float rimDistance = abs(fract(band + 0.5 - offset) - 0.5);
  float coreDistance = abs(fract(band + 0.5 + offset * 0.66) - 0.5);
  float haloBand = exp(-pow(d / (0.18 + 0.30 * glow), 2.0));
  float edgeBand = exp(-pow(rimDistance / 0.245, 2.0));
  float coreBand = exp(-pow(coreDistance / 0.143, 2.0));
  float strength = emerge * cap;
  float edge = edgeBand * strength;
  float inner = coreBand * pow(strength, 2.0) * smoothstep(aperture+0.07, aperture+0.24, depth);
  vec3 ink = mix(halo, rim, clamp(edge * 1.13, 0.0, 1.0));
  ink = mix(ink, core, clamp(inner * 1.22, 0.0, 1.0));
  float bloom = emerge * exp(-pow(angle / (spread * 1.95), 2.0));
  float outer = smoothstep(0.30, 0.62, depth);
  float alpha = clamp(haloBand * strength + glow * (bloom * (0.15 + 0.42 * haloBand) + outer * 0.32), 0.0, 1.0);
  alpha = max(alpha, shift * max(edge, inner));
  // Anchor the photographic grain in artwork coordinates across zoom, tiles and loop seams.
  vec2 paper = uv * vec2(aspect, 1.0) * 465.0;
  float grit = noiseAt(floor(paper)) + 0.55 * noiseAt(floor(paper * 1.91)) - 0.775;
  ink += grain * grit * 0.30;
  vec3 light = ink * alpha;
  float speck = paperGrain * grain * max(grit, 0.0) * 0.22;
  light += vec3(speck) * (1.0 - alpha);
  alpha += speck * (1.0 - alpha);
  gl_FragColor = vec4(clamp(light, 0.0, alpha), alpha);
}
