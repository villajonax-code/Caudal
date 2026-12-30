// Suelo del valle. Tres versiones del mismo dibujo, que elige CaudalTerrain por bloque:
// completa (con agua cerca), SECO (sin agua) y LEJOS (a más de 135 m, sin grano fino).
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
#include "res://addons/caudal/shaders/fondo.gdshaderinc"
varying highp vec3 v_p;
varying vec3 v_l; // luz ya con su color
varying vec4 v_br; // bruma: lo que suma y lo que deja
#ifndef LEJOS
varying vec2 v_g; // mancha grande de la trama: cambia cada muchos metros, alcanza por vértice
#endif
#ifndef SECO
varying vec3 v_agua; // metros de agua encima, humedad, sol horneado
varying vec4 v_paso;
#endif
void vertex() {
	v_p = VERTEX;
	float dist = distance(CAMERA_POSITION_WORLD, VERTEX);
	v_l = mix(sombra_c * 0.62, sol_c * 1.42, smoothstep(0.12, 0.92, COLOR.a));
	float br = exp(-dist * bruma);
	v_br = vec4(color_bruma * (1.0 - br), br);
#ifndef LEJOS
	v_g = textureLod(trama, v_p.xz * 0.017 + 0.3, 2.0).gb;
#endif
	vec2 a = caudal_vertice(VERTEX, CAMERA_VISIBLE_LAYERS);
#ifndef SECO
	v_agua = vec3(a, COLOR.a);
	v_paso = caudal_paso(a.x, (CAMERA_POSITION_WORLD.y - v_p.y) / dist);
#endif
}
void fragment() {
	highp vec2 p = v_p.xz;
#ifndef SECO
	vec2 corre = caudal_desvio(v_p, v_agua.xy, TIME);
	p += corre;
#endif
	vec4 t = texture(trama, p * 0.115);
#ifdef LEJOS
	float lejos = clamp((distance(CAMERA_POSITION_WORLD, v_p) - 140.0) * 0.0036, 0.0, 1.0);
	vec4 g = mix(texture(trama, p * 0.017 + 0.3), texture(trama, p.yx * 0.0043), lejos);
	t = mix(t, vec4(0.5), lejos * 0.8);
	vec4 s = t;
	vec4 f = vec4(0.5);
#else
	vec4 g = vec4(0.0, v_g, 0.0);
	vec4 f = texture(trama, p.yx * 0.53); // grano fino de cerca
	// En paredes la trama corre en vertical: estratos.
	vec4 s = texture(trama, vec2((p.x + p.y) * 0.035, v_p.y * 0.14));
#endif
	vec3 w = max(COLOR.rgb + (vec3(s.g, t.g, g.g * 0.4 + t.b * 0.6) - 0.5) * 0.62 + (f.bgr - 0.5) * 0.22, 0.0);
	vec3 w2 = w * w;
	w = w2 * w2 * w + 1e-5;
	w /= w.x + w.y + w.z;
	vec3 c = mix(roca2, roca, clamp((s.g * 0.7 + s.b * 0.3) * 1.7 - 0.35, 0.0, 1.0)) * w.x
		+ mix(pasto2, pasto, clamp((g.g * 0.65 + t.g * 0.35) * 1.9 - 0.45, 0.0, 1.0)) * w.y
		+ mix(arena2, arena, clamp((t.g * 0.6 + g.g * 0.4) * 1.7 - 0.27, 0.0, 1.0)) * w.z;
	c *= v_l * (0.76 + 0.26 * t.b + 0.17 * (f.g + f.b) * (1.0 - w.z * 0.5));
#ifndef SECO
	c = caudal_fondo(c, v_p, v_agua, v_paso, corre, t.g, TIME);
#endif
	ALBEDO = c * v_br.a + v_br.rgb;
}
