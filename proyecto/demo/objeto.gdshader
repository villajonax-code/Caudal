// Piedras y árboles: luz por vértice, color por instancia.
shader_type spatial;
render_mode unshaded, shadows_disabled, fog_disabled, cull_back;
uniform vec3 sol = vec3(-0.62, 0.55, 0.56);
uniform vec3 sol_c : source_color = vec3(1.0, 0.90, 0.72);
uniform vec3 sombra_c : source_color = vec3(0.42, 0.38, 0.66);
uniform vec3 color_bruma : source_color = vec3(0.98, 0.70, 0.60);
uniform float bruma = 0.0022;
instance uniform float sola = 0.0; // 1: sin MultiMesh no hay dato de luz por instancia; 2: además flota y es hueco
#ifdef MOJA
#include "res://addons/caudal/shaders/fondo.gdshaderinc"
varying vec3 v_p;
varying vec3 v_agua;
varying vec4 v_paso;
#else
uniform float espejo_nivel = -100000.0;
#endif
uniform float techo = 7.0; // alto de la malla, para saber qué queda bajo el agua
varying vec3 v_c;
varying float v_b;
void vertex() {
	vec3 n = normalize(MODEL_NORMAL_MATRIX * NORMAL);
	float l = clamp(dot(n, normalize(sol)) * 0.75 + 0.25, 0.0, 1.0) * mix(0.45, 1.0, max(INSTANCE_CUSTOM.x, min(sola, 1.0)));
	v_c = COLOR.rgb * mix(sombra_c * 0.62, sol_c * 1.42, l);
	vec3 p = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_b = 1.0 - exp(-distance(CAMERA_POSITION_WORLD, p) * bruma);
	// En el reflejo no entra nada que esté entero por debajo del espejo.
	bool afuera = (CAMERA_VISIBLE_LAYERS & 524288u) != 0u && MODEL_MATRIX[3].y + length(MODEL_MATRIX[1].xyz) * techo < espejo_nivel;
#ifdef MOJA
	v_p = p;
	v_agua = vec3(caudal_vertice(p, CAMERA_VISIBLE_LAYERS), l);
	// Adentro de un barco no hay agua, aunque la ola de al lado sea más alta que la cubierta.
	if (sola > 1.5 && (n.y > 0.35 || dot(n.xz, p.xz - MODEL_MATRIX[3].xz) < 0.0)) {
		v_agua.x = -9.0;
	}
	v_paso = caudal_paso(v_agua.x, (CAMERA_POSITION_WORLD.y - p.y) / distance(CAMERA_POSITION_WORLD, p));
#else
	// En el reflejo no entra lo que está más abajo que el espejo.
	if ((CAMERA_VISIBLE_LAYERS & 524288u) != 0u) {
		p.y = max(p.y, espejo_nivel);
	}
#endif
	POSITION = afuera ? vec4(0.0, 0.0, -9.0, 1.0) : PROJECTION_MATRIX * (VIEW_MATRIX * vec4(p, 1.0));
}
void fragment() {
	vec3 c = v_c;
#ifdef MOJA
	c = caudal_fondo(c, v_p, vec3(v_agua.x, -1.0, v_agua.z), v_paso, vec2(0.0), 0.0, TIME);
	c = caudal_contacto(c, v_p, v_agua.xy, v_agua.z, TIME);
#endif
	ALBEDO = mix(c, color_bruma, v_b);
}
