// Cielo del valle, con el sol y sin las sierras: se dibuja una sola vez en una textura al arrancar.
shader_type canvas_item;
uniform sampler2D trama : filter_linear, repeat_enable;
uniform vec3 sol = vec3(-0.62, 0.55, 0.56);
uniform vec3 alto : source_color = vec3(0.33, 0.58, 0.80);
uniform vec3 medio : source_color = vec3(0.93, 0.72, 0.76);
uniform vec3 bajo : source_color = vec3(1.0, 0.72, 0.55);
void fragment() {
	float a = UV.x * TAU;
	float y = sin((1.0 - UV.y) * PI * 0.5);
	vec3 d = vec3(cos(a) * sqrt(max(1.0 - y * y, 0.0)), y, sin(a) * sqrt(max(1.0 - y * y, 0.0)));
	vec3 c = mix(bajo, medio, smoothstep(-0.02, 0.22, d.y));
	c = mix(c, alto, smoothstep(0.12, 0.75, d.y));
	vec2 q = d.xz / (d.y + 0.32);
	float nube = smoothstep(0.52, 0.72, texture(trama, q * 0.10).g * 0.7 + texture(trama, q * 0.31).g * 0.3) * smoothstep(0.03, 0.25, d.y);
	c = mix(c, vec3(1.0, 0.90, 0.86), nube * 0.55);
	// Resplandor y disco del sol, bajo sobre el horizonte.
	float s = dot(d, normalize(vec3(sol.x, 0.30, sol.z)));
	float r = clamp(s * 10.0 - 9.0, 0.0, 1.0);
	c += vec3(1.0, 0.72, 0.42) * (r * r * (3.0 - 2.0 * r) * 0.35 + clamp((s - 0.9975) * 1000.0, 0.0, 1.0) * 0.9);
	COLOR = vec4(c, 1.0);
}
