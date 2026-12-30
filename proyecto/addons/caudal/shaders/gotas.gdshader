// Gotas y bruma que se desprenden del agua. Una sola llamada de dibujo para todas:
// cada instancia trae velocidad, tamaño, tipo y vida en su matriz.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;
uniform sampler2D trama : filter_linear_mipmap, repeat_enable;
uniform float age = 0.0;
uniform vec3 color_agua : source_color = vec3(0.16, 0.74, 0.78);
uniform vec3 color_claro : source_color = vec3(0.90, 1.0, 0.98);
uniform vec3 color_bruma : source_color = vec3(0.98, 0.70, 0.60);
uniform float bruma = 0.0022;
varying vec4 v_g; // tipo, vida, semilla, velo
void vertex() {
	vec3 vel = MODEL_MATRIX[0].xyz;
	float r = MODEL_MATRIX[1].x;
	float niebla = MODEL_MATRIX[1].y;
	v_g = vec4(niebla, MODEL_MATRIX[1].z, MODEL_MATRIX[2].x, 0.0);
	vec3 o = MODEL_MATRIX[3].xyz + vel * age;
	vec3 cx = INV_VIEW_MATRIX[0].xyz;
	vec3 cy = INV_VIEW_MATRIX[1].xyz;
	float d = distance(CAMERA_POSITION_WORLD, o);
	// De lejos no bajan de un píxel y pico: así no titilan.
	r = max(r, d * 0.0016);
	if (niebla < 0.5) {
		vec2 q = vec2(dot(vel, cx), dot(vel, cy));
		float l = length(q) + 0.01;
		q /= l;
		vec3 ax = cx * q.x + cy * q.y;
		vec3 ay = cx * -q.y + cy * q.x;
		cx = ax * (1.0 + min(l * 0.16, 1.9));
		cy = ay * 0.82;
	}
	vec3 p = o + (cx * VERTEX.x + cy * VERTEX.y) * r * 2.0;
	v_g.w = exp(-d * bruma);
	// La matriz trae datos, no una pose: se dibuja directo en el mundo.
	POSITION = PROJECTION_MATRIX * (VIEW_MATRIX * vec4(p, 1.0));
}
void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	float r = length(q);
	float a;
	vec3 c;
	if (v_g.x > 0.5) {
		float n = texture(trama, UV * 0.30 + v_g.z).g;
		a = smoothstep(1.0, 0.25, r + (n - 0.5) * 0.7) * smoothstep(1.0, 0.6, r) * smoothstep(0.0, 0.18, v_g.y) * smoothstep(1.0, 0.35, v_g.y) * 0.42;
		c = color_claro;
	} else {
		a = smoothstep(1.0, 0.82, r);
		// Bolita de agua: oscura en el borde, con el cielo arriba y un brillo.
		c = mix(color_agua, color_claro, clamp(0.62 - q.y * 0.50 + 0.30 * v_g.z, 0.0, 1.0));
		c = mix(c, vec3(1.0), smoothstep(0.34, 0.20, length(q - vec2(-0.28, -0.34))) * 0.9);
	}
	ALBEDO = mix(color_bruma, c, v_g.w);
	ALPHA = a;
}
