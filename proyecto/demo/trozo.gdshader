// Gotas, tierra y humo: cada pieza sale con su velocidad y el vértice calcula dónde está.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;
uniform sampler2D trama : filter_linear_mipmap, repeat_enable;
uniform float t = 0.0;
uniform float dura = 1.0;
uniform int tipo = 0;
uniform vec4 color : source_color = vec4(1.0);
varying float v_k;
varying float v_id;
void vertex() {
	vec4 c = INSTANCE_CUSTOM;
	v_id = fract(c.x * 13.7 + c.z * 7.3);
	v_k = t / dura;
	vec3 o = MODEL_MATRIX[3].xyz;
	float s = c.w;
	vec3 vel = c.xyz;
	if (tipo == 2) {
		// Humo: frena, sube y crece.
		o += vel * (1.0 - exp(-t * 2.2)) / 2.2 * 2.0 + vec3(0.0, t * 0.7, 0.0);
		s *= 0.45 + 0.9 * sqrt(v_k);
	} else {
		o += vel * t - vec3(0.0, 4.9 * t * t, 0.0);
		s *= 1.0 - 0.65 * v_k;
		vel.y -= 9.8 * t;
	}
	vec3 cx = INV_VIEW_MATRIX[0].xyz;
	vec3 cy = INV_VIEW_MATRIX[1].xyz;
	if (tipo == 0) {
		// La gota se estira hacia donde va.
		vec2 d = vec2(dot(vel, cx), dot(vel, cy));
		float l = length(d) + 0.01;
		d /= l;
		vec3 ax = cx * d.x + cy * d.y;
		vec3 ay = cx * -d.y + cy * d.x;
		cx = ax * (1.0 + min(l * 0.10, 1.4));
		cy = ay * 0.75;
	}
	vec3 p = o + (cx * VERTEX.x + cy * VERTEX.y) * s;
	VERTEX = (inverse(MODEL_MATRIX) * vec4(p, 1.0)).xyz;
}
void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	float r = length(q);
	float n = texture(trama, UV * 0.35 + v_id).g;
	float a;
	vec3 c = color.rgb;
	if (tipo == 2) {
		float d = r + (n - 0.5) * 0.9;
		a = smoothstep(0.86, 0.62, d) * smoothstep(1.0, 0.45, v_k + (0.5 - n) * 0.5) * color.a;
		c *= mix(1.25, 0.78, smoothstep(-0.7, 0.8, q.y + (n - 0.5)));
	} else if (tipo == 1) {
		a = smoothstep(0.80, 0.72, r + (n - 0.5) * 0.7) * smoothstep(1.0, 0.8, v_k);
		c *= mix(1.45, 0.75, smoothstep(-0.5, 0.5, q.y + q.x * 0.4));
	} else {
		a = smoothstep(0.95, 0.80, r) * smoothstep(1.0, 0.7, v_k);
		c = mix(c, vec3(1.0), smoothstep(0.1, -0.6, q.y) * 0.7);
		c = mix(vec3(0.16, 0.70, 0.76), c, smoothstep(0.95, 0.45, r));
	}
	if (a < 0.02) discard;
	ALBEDO = c;
	ALPHA = a;
}
