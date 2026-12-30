// Lenguas de agua que salta: cada una vuela con su peso, se estira hacia donde va y se
// deshilacha hasta deshacerse. Muchas juntas arman la columna de una bomba o la corona de
// una piedra, sin una malla lisa que parezca hielo. Las gotas las suma la simulación.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;
uniform sampler2D trama : filter_linear_mipmap, repeat_enable;
uniform float t = 0.0;
uniform float dura = 1.0;
uniform vec3 color_medio : source_color = vec3(0.10, 0.66, 0.74);
uniform vec3 color_playo : source_color = vec3(0.45, 0.92, 0.89);
uniform vec3 color_claro : source_color = vec3(0.96, 1.0, 1.0);
varying vec3 v_k; // edad 0..1, semilla, luz
void vertex() {
	vec4 c = INSTANCE_CUSTOM; // velocidad de salida y tamaño
	float id = fract(c.x * 13.7 + c.z * 7.3 + c.w * 5.1);
	// No salen todas a la vez: la columna se alimenta un rato desde abajo.
	float tau = max(t - id * 0.16, 0.0);
	float vive = dura * (0.62 + 0.38 * fract(id * 7.7));
	v_k = vec3(tau / vive, id, 0.0);
	vec3 vel = c.xyz;
	vec3 o = MODEL_MATRIX[3].xyz + vel * tau - vec3(0.0, 4.9 * tau * tau, 0.0);
	vel.y -= 9.8 * tau;
	vec3 cx = INV_VIEW_MATRIX[0].xyz;
	vec3 cy = INV_VIEW_MATRIX[1].xyz;
	vec2 d = vec2(dot(vel, cx), dot(vel, cy));
	float l = length(d) + 0.01;
	d /= l;
	vec3 ax = cx * d.x + cy * d.y;
	vec3 ay = cx * -d.y + cy * d.x;
	float s = tau <= 0.0 || v_k.x > 1.0 ? 0.0 : c.w * (0.65 + 0.75 * sqrt(v_k.x));
	// Se afina y se alarga mientras corre; arriba, casi quieta, se abre.
	vec3 p = o + (ax * VERTEX.x * (1.15 + min(l * 0.20, 1.9)) + ay * VERTEX.y * (0.95 - min(l * 0.030, 0.35))) * s;
	v_k.z = 0.80 + 0.28 * clamp(dot(ay * VERTEX.y * 2.0, vec3(-0.62, 0.55, 0.56)) + 0.4, 0.0, 1.0);
	POSITION = PROJECTION_MATRIX * (VIEW_MATRIX * vec4(p, 1.0));
}
void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	vec4 n = texture(trama, vec2(UV.x * 0.30 + v_k.y * 3.0 - t * 0.12, UV.y * 0.42 + v_k.y * 7.0));
	// Punta roma adelante, cola deshilachada atrás.
	float ancho = clamp((q.x + 1.0) * 0.85, 0.0, 1.0) * clamp((1.0 - q.x) * 2.6, 0.0, 1.0);
	float cuerpo = ancho * 0.50 - abs(q.y) * 0.62 + (n.g - 0.53) * 2.3 + (n.r - 0.35) * 0.55 - v_k.x * (0.12 + 0.95 * v_k.x);
	float a = clamp(cuerpo * 3.2, 0.0, 1.0);
	float dentro = clamp(cuerpo * 1.7, 0.0, 1.0);
	vec3 c = mix(color_playo, color_medio, clamp((n.b - 0.42) * 3.0 + dentro * 0.35 - 0.25, 0.0, 1.0));
	c = mix(c, color_claro, clamp((n.g - 0.40) * 4.5 + (1.0 - dentro) * 0.45 - v_k.x * 0.2, 0.0, 1.0));
	ALBEDO = c * mix(vec3(0.62, 0.88, 0.94), vec3(1.05), clamp(v_k.z * 3.0 - 2.35 + (n.g - 0.5) * 1.2 + 0.35, 0.0, 1.0));
	ALPHA = a * 0.92 * clamp((1.0 - v_k.x) * 4.0, 0.0, 1.0) * clamp((1.0 - max(abs(q.x), abs(q.y))) * 10.0, 0.0, 1.0);
}
