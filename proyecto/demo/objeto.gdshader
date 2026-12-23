// Piedras y árboles: luz por vértice, color por instancia.
shader_type spatial;
render_mode unshaded, shadows_disabled, fog_disabled, cull_back;
uniform vec3 sol = vec3(-0.62, 0.55, 0.56);
uniform vec3 sol_c : source_color = vec3(1.0, 0.90, 0.72);
uniform vec3 sombra_c : source_color = vec3(0.42, 0.38, 0.66);
uniform vec3 color_bruma : source_color = vec3(0.98, 0.70, 0.60);
uniform float bruma = 0.0022;
instance uniform float sola = 0.0; // sin MultiMesh no hay dato de luz por instancia
varying vec3 v_c;
varying float v_b;
void vertex() {
	vec3 n = normalize(MODEL_NORMAL_MATRIX * NORMAL);
	float l = clamp(dot(n, normalize(sol)) * 0.75 + 0.25, 0.0, 1.0) * mix(0.45, 1.0, max(INSTANCE_CUSTOM.x, sola));
	v_c = COLOR.rgb * mix(sombra_c * 0.62, sol_c * 1.42, l);
	v_b = 1.0 - exp(-distance(CAMERA_POSITION_WORLD, (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz) * bruma);
}
void fragment() { ALBEDO = mix(v_c, color_bruma, v_b); }
