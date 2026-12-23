shader_type spatial;
render_mode unshaded, shadows_disabled, fog_disabled, cull_back;
uniform sampler2D trama : filter_linear_mipmap, repeat_enable;
uniform vec3 roca : source_color = vec3(0.56, 0.37, 0.45);
uniform vec3 roca2 : source_color = vec3(0.36, 0.22, 0.35);
uniform vec3 pasto : source_color = vec3(0.52, 0.62, 0.20);
uniform vec3 pasto2 : source_color = vec3(0.24, 0.44, 0.22);
uniform vec3 arena : source_color = vec3(0.86, 0.66, 0.46);
uniform vec3 arena2 : source_color = vec3(0.62, 0.44, 0.36);
uniform vec3 sol_c : source_color = vec3(1.0, 0.90, 0.72);
uniform vec3 sombra_c : source_color = vec3(0.42, 0.38, 0.66);
uniform vec3 color_bruma : source_color = vec3(0.98, 0.70, 0.60);
uniform float bruma = 0.0022;
varying vec3 v_p;
void vertex() { v_p = VERTEX; }
void fragment() {
	vec4 t = texture(trama, v_p.xz * 0.115);
	vec4 f = texture(trama, v_p.zx * 0.53); // grano fino de cerca
	float dist = distance(CAMERA_POSITION_WORLD, v_p);
	float lejos = smoothstep(140.0, 420.0, dist);
	vec4 g = mix(texture(trama, v_p.xz * 0.017 + 0.3), texture(trama, v_p.zx * 0.0043), lejos);
	t = mix(t, vec4(0.5), lejos * 0.8);
	// En paredes la trama corre en vertical: estratos.
	vec4 s = texture(trama, vec2((v_p.x + v_p.z) * 0.035, v_p.y * 0.14));
	vec3 w = COLOR.rgb;
	w += (vec3(s.g, t.g, g.g * 0.4 + t.b * 0.6) - 0.5) * 0.62 + (vec3(f.b, f.g, f.r) - 0.5) * 0.22;
	w = max(w, 0.0);
	w = pow(w, vec3(5.0)) + 1e-5;
	w /= w.x + w.y + w.z;
	vec3 c = mix(roca2, roca, smoothstep(0.25, 0.75, s.g * 0.7 + s.b * 0.3)) * w.x
		+ mix(pasto2, pasto, smoothstep(0.28, 0.72, g.g * 0.65 + t.g * 0.35)) * w.y
		+ mix(arena2, arena, smoothstep(0.2, 0.7, t.g * 0.6 + g.g * 0.4)) * w.z;
	float l = COLOR.a;
	c *= mix(sombra_c * 0.62, sol_c * 1.42, smoothstep(0.12, 0.92, l)) * (0.76 + 0.26 * t.b + 0.34 * mix(f.g, f.b, 0.5) * (1.0 - w.z * 0.5));
	ALBEDO = mix(c, color_bruma, 1.0 - exp(-dist * bruma));
}
