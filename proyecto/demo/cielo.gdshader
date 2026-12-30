// Cielo: una sola lectura de la textura horneada. Las sierras son parte de la malla, con
// el borde suavizado por vértice: más filosas que en la textura y casi gratis por píxel.
shader_type spatial;
render_mode unshaded, shadows_disabled, fog_disabled, cull_disabled, depth_draw_never;
uniform sampler2D horneado : source_color, filter_linear, repeat_enable;
varying vec4 v_c; // lo que se suma; cuánto queda del cielo
void vertex() {
	// UV2.x: 0 cúpula, 1 sierra lejana, 2 sierra cercana. UV2.y: cuánto tapa la sierra.
	vec3 c = UV2.x < 1.5 ? vec3(0.80, 0.56, 0.68) : vec3(0.62, 0.42, 0.60);
	float z = clamp(0.15 - normalize(VERTEX).y * 8.0, 0.0, 1.0);
	v_c = vec4(c * UV2.y * (1.0 - z) + vec3(0.98, 0.70, 0.60) * z, (1.0 - UV2.y) * (1.0 - z));
}
void fragment() {
	ALBEDO = texture(horneado, UV).rgb * v_c.a + v_c.rgb;
}
