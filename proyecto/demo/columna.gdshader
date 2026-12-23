// Agua que levanta una bomba: sube de golpe, se abre arriba y se deshace al caer.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_opaque, cull_disabled, shadows_disabled, fog_disabled;
uniform sampler2D trama : filter_linear_mipmap, repeat_enable;
uniform float t = 0.0;
varying float v_f;
varying vec3 v_n;
void vertex() {
	float f = VERTEX.y;
	float a = atan(VERTEX.z, VERTEX.x);
	// Altura: tiro vertical, sube rápido y vuelve.
	float h = 4.0 * pow(t, 0.62) * (1.0 - pow(t, 0.62)) * 1.02;
	float picos = 0.84 + 0.16 * sin(a * 3.0 + 0.4) + 0.07 * sin(a * 7.0 + 1.3);
	float ancho = mix(1.15 + t * 0.9, 0.55 + t * 0.45, smoothstep(0.0, 0.40, f)) + smoothstep(0.35, 1.0, f) * (0.10 + t * 0.75);
	ancho *= 1.0 - 0.75 * smoothstep(0.80, 1.0, f) * (1.0 - t * 0.6);
	ancho *= 1.0 + 0.13 * sin(a * 6.0 + f * 5.0) + 0.07 * sin(a * 13.0 - f * 9.0);
	VERTEX = vec3(cos(a) * ancho, f * h * mix(1.0, picos, smoothstep(0.35, 1.0, f)), sin(a) * ancho);
	v_f = f;
	v_n = vec3(cos(a), 0.3, sin(a));
}
void fragment() {
	float c1 = texture(trama, vec2(UV.x * 2.0, UV.y * 0.55 - t * 1.1)).g;
	float c2 = texture(trama, vec2(UV.x * 5.0, UV.y * 0.9 - t * 1.9)).r;
	float ch = c1 * 0.65 + c2 * 0.45;
	vec3 c = mix(vec3(0.03, 0.52, 0.62), vec3(0.32, 0.88, 0.84), smoothstep(0.30, 0.52, ch));
	c = mix(c, vec3(0.94, 1.0, 0.99), smoothstep(0.50, 0.66, ch + v_f * 0.22));
	c *= 0.80 + 0.30 * clamp(dot(normalize(v_n), normalize(vec3(-0.62, 0.55, 0.56))) + 0.3, 0.0, 1.0);
	float alto = texture(trama, vec2(UV.x * 3.0, 0.2 + UV.y * 0.25 - t * 0.5)).g;
	float hueco = smoothstep(0.0, 0.07, ch * 0.7 + alto * 0.5 + 0.30 - t * t * 0.95 - smoothstep(0.30, 1.0, v_f) * 0.62);
	ALBEDO = c;
	ALPHA = hueco * smoothstep(0.0, 0.10, v_f + 0.04) * smoothstep(1.0, 0.82, t);
}
