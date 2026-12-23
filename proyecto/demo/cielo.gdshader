// Cielo por capas en una esfera: degradado, sol y sierras recortadas.
shader_type spatial;
render_mode unshaded, shadows_disabled, fog_disabled, cull_front, depth_draw_never;
uniform sampler2D trama : filter_linear_mipmap, repeat_enable;
uniform vec3 sol = vec3(-0.62, 0.55, 0.56);
uniform vec3 alto : source_color = vec3(0.33, 0.58, 0.80);
uniform vec3 medio : source_color = vec3(0.93, 0.72, 0.76);
uniform vec3 bajo : source_color = vec3(1.0, 0.72, 0.55);
varying vec3 v_d;
void vertex() { v_d = VERTEX; }
void fragment() {
	vec3 d = normalize(v_d);
	vec3 c = mix(bajo, medio, smoothstep(-0.02, 0.22, d.y));
	c = mix(c, alto, smoothstep(0.12, 0.75, d.y));
	vec2 q = d.xz / (d.y + 0.32);
	float nube = smoothstep(0.52, 0.72, texture(trama, q * 0.10).g * 0.7 + texture(trama, q * 0.31).g * 0.3) * smoothstep(0.03, 0.25, d.y);
	c = mix(c, vec3(1.0, 0.90, 0.86), nube * 0.55);
	float s = dot(d, normalize(vec3(sol.x, 0.30, sol.z)));
	c += vec3(1.0, 0.72, 0.42) * (smoothstep(0.90, 1.0, s) * 0.35 + smoothstep(0.9975, 0.9985, s) * 0.9);
	float a = atan(d.z, d.x) / TAU;
	float h1 = texture(trama, vec2(a * 2.0, 0.13)).g * 0.17 + texture(trama, vec2(a * 9.0, 0.4)).g * 0.03 - 0.03;
	float h2 = texture(trama, vec2(a * 3.0 + 0.3, 0.57)).g * 0.12 + texture(trama, vec2(a * 13.0, 0.8)).g * 0.02 - 0.045;
	c = mix(c, vec3(0.80, 0.56, 0.68), smoothstep(h1 + 0.002, h1 - 0.002, d.y) * 0.75);
	c = mix(c, vec3(0.62, 0.42, 0.60), smoothstep(h2 + 0.002, h2 - 0.002, d.y) * 0.8);
	c = mix(c, vec3(0.98, 0.70, 0.60), smoothstep(0.02, -0.12, d.y));
	ALBEDO = c;
}
