// Agua de Caudal 1.1. Sin luces ni lecturas de pantalla.
// Todo lo que cambia despacio (color por profundidad, sol, corriente, bruma) se calcula
// por vértice, que son decenas de miles; por píxel queda solo lo que de verdad es fino.
// La cascada es esta misma superficie: solo cambia hacia dónde corren las vetas.
// CaudalVista agrega los #define de cada capa; lo apagado no se compila.
shader_type spatial;
#ifdef AGUA_HONDA
render_mode unshaded, depth_draw_opaque, cull_disabled, shadows_disabled, fog_disabled;
#else
render_mode unshaded, blend_mix, depth_draw_always, cull_disabled, shadows_disabled, fog_disabled;
#endif

uniform sampler2D trama : filter_linear_mipmap, repeat_enable; // R vetas, G nubes, BA normal
uniform float age = 0.0;
uniform vec3 color_playo : source_color = vec3(0.30, 0.86, 0.80);
uniform vec3 color_medio : source_color = vec3(0.03, 0.60, 0.68);
uniform vec3 color_hondo : source_color = vec3(0.01, 0.34, 0.46);
uniform vec3 color_espuma : source_color = vec3(0.93, 1.0, 0.98);
uniform vec3 cielo_alto : source_color = vec3(0.36, 0.60, 0.80);
uniform vec3 cielo_bajo : source_color = vec3(1.0, 0.74, 0.62);
uniform vec3 color_bruma : source_color = vec3(0.98, 0.70, 0.60);
uniform vec3 color_sol : source_color = vec3(1.0, 0.90, 0.72);
uniform vec3 sol = vec3(-0.62, 0.55, 0.56);
uniform float bruma = 0.0022;
uniform float olas : hint_range(0.0, 2.0) = 0.6;
uniform float espuma : hint_range(0.0, 2.0) = 0.5;
uniform float turbidez : hint_range(0.2, 4.0) = 1.0;
// Solo para el mar de afuera del mapa: las mismas olas que entran a la simulación.
uniform float mar = 0.0;
uniform float mar_tiempo = 0.0;
uniform float mar_alto = 0.5;

#ifdef CAPA_REFLEJOS
// La escena de verdad, dibujada desde la cámara espejada contra el plano del agua.
uniform sampler2D espejo : source_color, filter_linear, repeat_disable;
uniform sampler2D caudal_suelo : filter_linear, repeat_disable; // altura del terreno, m
uniform highp mat4 espejo_vp;
uniform float espejo_fuerza = 0.0;
uniform float caudal_lado = 0.0;
uniform highp vec4 espejo_cosas[4]; // barcos y otras cosas sueltas: centro y radio
varying highp vec4 v_esp; // lugar en el espejo; cuánto lo corre la onda fina
varying highp vec2 v_min; // lo más bajo que puede mirar el espejo en este punto
#endif
#if defined(CAPA_RAYOS) && defined(SIN_CASCADA)
uniform sampler2D caudal_luz : filter_linear_mipmap, repeat_enable; // red de luz
varying highp vec3 v_ray; // dónde leer la red; cuánta se ve
#endif
#ifdef CAPA_ONDAS
uniform sampler2D caudal_onda : filter_linear, repeat_disable;
uniform highp vec4 caudal_zona = vec4(0.0, 0.0, 1.0, 0.0);
#endif

varying highp vec3 v_pos;
varying highp vec4 v_uv;  // trama x, z; fase; fuerza de la onda fina
varying vec4 v_flu;       // corriente en unidades de trama; profundidad; espuma
varying vec4 v_base;      // color de fondo ya iluminado; opacidad del cuerpo
varying vec4 v_luz;       // sol horneado; vetas; ancho de orilla; bruma
varying vec3 v_nor;
varying vec3 v_vis;       // hacia la cámara
varying vec3 v_med;       // vector medio entre la cámara y el sol
varying vec3 v_espu;      // color de la espuma con esta luz
varying vec3 v_cielo;     // cielo que toca reflejar donde no llega el espejo
#ifndef SIN_CASCADA
varying vec3 v_cae;       // cuánto cae; dirección de la corriente
#endif

// Ola que solo avanza con la corriente: su peso sale de cuánto apunta hacia ella.
void ola(vec2 p, vec2 dir, float k, float w, float ph, vec2 vel, float base, inout float y, inout vec2 g) {
	float a = base + max(dot(vel, dir), 0.0) * 0.014;
	float f = dot(p, dir) * k - TIME * w + ph;
	y += a * sin(f);
	g += dir * (a * k * cos(f));
}

void tren(vec2 p, vec2 dir, float periodo, float parte, inout float y, inout vec2 g) {
	float w = TAU / periodo;
	float k = w / 6.264;
	float a = parte * mar_alto * (0.8 + 0.35 * sin(mar_tiempo * 0.11 + periodo));
	float f = dot(p, dir) * k - mar_tiempo * w;
	y += a * sin(f);
	g += dir * (a * k * cos(f));
}

void vertex() {
	vec3 p = VERTEX;
	float d = UV2.x;
	float sube = clamp(UV2.y, -1.5, 1.5) * age;
	p.y += sube;
	d += sube;
	vec2 vel = UV;
	float sp = length(vel);
	vec2 n = (COLOR.rg - 0.5) * 2.0;
	n = n * abs(n);
#ifdef SIN_CASCADA
	float cae = 0.0;
#else
	// Una caída es una lámina fina; el lomo de una ola grande es empinado, pero hondo.
	float cae = smoothstep(0.50, 0.86, length(n)) * smoothstep(1.7, 0.9, d);
#endif
	float ny = sqrt(max(1.0 - dot(n, n), 0.0));
	vec3 mundo = (MODEL_MATRIX * vec4(p, 1.0)).xyz;
	float dist = distance(CAMERA_POSITION_WORLD, mundo);
	float y = 0.0;
	vec2 g = vec2(0.0);
	if (mar > 0.5) {
		float fuera = smoothstep(420.0, 160.0, dist);
		tren(p.xz, vec2(-0.80, -0.60), 7.4, 0.50, y, g);
		tren(p.xz, vec2(-0.52, -0.854), 5.3, 0.30, y, g);
		tren(p.xz, vec2(-0.92, -0.39), 9.6, 0.34, y, g);
		p.y += y * fuera;
		n -= g * mix(0.6, 1.0, fuera);
		y = 0.0;
		g = vec2(0.0);
	}
	// Relieve fino sobre el nivel simulado. Se apaga en la orilla.
	float b = 0.004;
	ola(p.xz, vec2(0.92, 0.39), 2.3, 2.6, 0.0, vel, b, y, g);
	ola(p.xz, vec2(-0.28, 0.96), 2.9, 3.1, 1.7, vel, b, y, g);
	ola(p.xz, vec2(-0.87, -0.49), 2.6, 2.8, 4.1, vel, b, y, g);
	ola(p.xz, vec2(0.36, -0.93), 3.3, 3.4, 2.9, vel, b, y, g);
	ola(p.xz, vec2(0.62, 0.78), 1.5, 2.2, 5.3, vel, b * 1.5, y, g);
	float cerca = smoothstep(90.0, 30.0, dist);
	float k = olas * smoothstep(0.03, 0.45, d) * cerca * (1.0 - cae);
	p.y += y * k;
	n -= g * k;
#ifndef AGUA_HONDA
	// Donde golpea la caída el agua se levanta en picos: la misma malla, batida.
	float golpe = smoothstep(0.60, 1.0, COLOR.b) * smoothstep(0.15, 0.5, d) * (1.0 - cae) * smoothstep(160.0, 60.0, dist);
	float pico = 0.5 + 0.5 * sin(p.x * 2.1 + TIME * 5.1 + sin(p.z * 1.3 - TIME * 3.7) * 1.2) * sin(p.z * 2.3 - TIME * 4.3 + sin(p.x * 1.7) * 1.1);
	p.y += golpe * (0.10 + 0.42 * pico * pico);
#endif
#ifndef SIN_CASCADA
	// Cordones: la lámina que cae no es lisa, se junta en chorros que bajan.
	float cor = sin(p.x * 2.3 + p.z * 1.9 + sin(p.y * 0.5 + TIME * 4.0) * 0.5) * 0.6 + sin(p.x * 4.9 - p.z * 4.1 + p.y * 0.7 + TIME * 5.0) * 0.4;
	p.xz += n * cae * cor * 0.13 * smoothstep(0.0, 0.2, d);
	v_cae = vec3(cae, vel);
#endif
	VERTEX = p;
	v_pos = (MODEL_MATRIX * vec4(p, 1.0)).xyz;
	v_nor = vec3(n.x, ny, n.y);
	vec3 vista = (CAMERA_POSITION_WORLD - v_pos) / max(dist, 0.01);
	vec3 s = normalize(sol);
	float luz = COLOR.a;
	float fo = COLOR.b;

	// Manchas grandes y lentas, para que ninguna laguna sea de un solo color.
	float nube = 0.5 + 0.24 * sin(p.x * 0.19 + 1.7 * sin(p.z * 0.13)) * sin(p.z * 0.17 + 1.3 * sin(p.x * 0.11 + 2.0))
		+ 0.12 * sin(p.x * 0.47 - p.z * 0.41 + 1.1);
	float cer = smoothstep(95.0, 12.0, dist);
	v_uv = vec4(v_pos.xz * 0.165, TIME * 0.45 + nube * 1.6, (0.10 + 0.10 * min(sp, 3.0)) * (0.35 + 0.65 * olas) * mix(0.3, 1.0, cer) * (1.0 - cae));

	// Color por profundidad, en degradado amplio y limpio.
	float hondo = 1.0 - exp(-max(d + y * k, 0.0) * turbidez * 0.55);
	vec3 col = mix(color_playo, color_medio, smoothstep(0.0, 0.42, hondo));
	col = mix(col, color_hondo, smoothstep(0.38, 1.0, hondo) * 0.92);
	col *= 0.92 + 0.22 * nube;
	// Sombra y sol horneados; el agua dispersa luz, así que la sombra no la apaga.
	col *= mix(0.46, 0.80 + 0.36 * clamp(dot(v_nor, s) * 1.25, 0.0, 1.3), smoothstep(0.12, 0.62, luz));
	// Lomos a contraluz: turquesa encendido donde la ola se afina.
	float lomo = clamp(length(n) * 1.5, 0.0, 1.0) * (1.0 - cae);
	col += color_playo * lomo * (0.16 + 0.30 * clamp(dot(-vista.xz, s.xz) * 0.8 + 0.3, 0.0, 1.0)) * (0.3 + 0.7 * luz);
#ifdef CAPA_FONDO
	// El fondo ya trae el color que le da el agua de arriba: la superficie se aclara.
	float cuerpo = clamp((hondo - 0.03) * (1.32 + 0.50 * smoothstep(0.30, 0.585, hondo)), 0.10, 1.0);
#else
	float cuerpo = mix(0.46, 1.0, smoothstep(0.0, 0.66, hondo));
#endif
	cuerpo = max(cuerpo, 0.80 * smoothstep(2.5, 6.0, sp));
#ifdef CAPA_ESPUMA
	// Agua con aire: donde se batió queda turquesa lechosa y opaca.
	float aire = smoothstep(0.12, 0.75, fo) * (1.0 - cae);
	col = mix(col, mix(color_medio, color_playo, 0.75) * mix(0.62, 1.10, luz), aire * 0.62);
	cuerpo = max(cuerpo, aire * 0.80);
#endif
	v_base = vec4(col, cuerpo);
	v_flu = vec4(vel * 0.27225, d + y * k, fo);
	// Trazos claros que dibujan la corriente. Quietos casi no se ven.
	// En unas zonas se juntan y en otras no hay ninguno.
	// Con corriente, oleaje o espuma vieja aparecen más.
	float veta = smoothstep(0.36, 0.62, nube) * (0.16 + 0.50 * smoothstep(0.5, 3.0, sp) + 0.55 * smoothstep(0.03, 0.22, length(n)) + 0.45 * smoothstep(0.02, 0.20, fo))
		* mix(0.55, 1.0, cer) * (0.27 + 0.42 * luz) * (1.0 - cae);
	v_luz = vec4(luz, veta, 0.05 + 0.10 * smoothstep(0.1, 1.2, sp) + 0.10 * fo, 1.0 - exp(-dist * bruma));
	v_vis = vista;
	v_med = normalize(vista + s);
	v_espu = color_espuma * mix(vec3(0.50, 0.76, 0.86), vec3(1.05), min(luz * 1.8, 1.0));
	v_cielo = mix(cielo_bajo, cielo_alto, clamp(1.3 * dot(vista, vec3(n.x, ny, n.y)) - 0.3, 0.0, 1.0));

#if defined(CAPA_RAYOS) && defined(SIN_CASCADA)
	// Haces de sol adentro del agua: la red de luz, vista un metro y medio más abajo y
	// estirada hacia donde apunta el sol. Solo en lo hondo; en lo playo ya se ve en el fondo.
	vec2 sh = normalize(sol.xz);
	vec2 qr = v_pos.xz - vista.xz / max(vista.y, 0.22) * 1.5;
	v_ray = vec3(vec2(dot(qr, vec2(-sh.y, sh.x)) * 0.16, dot(qr, sh) * 0.042) + vec2(TIME * 0.006, TIME * 0.011),
		luz * 1.05 * clamp(vista.y * 3.0 - 0.15, 0.0, 1.0) * smoothstep(1.0, 2.8, d) * (1.0 - 0.80 * smoothstep(3.0, 7.0, d)) * smoothstep(0.30, 0.75, nube));
#endif
#ifdef CAPA_REFLEJOS
	// Hacia dónde rebota la mirada en este punto de la ola, y a qué distancia choca con
	// el terreno. En agua plana esa distancia da igual: el espejo es exacto. En un río en
	// pendiente o en una ola alta es la que pone cada cosa en su lugar, con la misma
	// imagen, así que no hay corte entre un caso y el otro.
	// Al ras, una ola mínima tiraría la imagen al cielo: el ojo la promedia, y acá también.
	float ras = mix(0.20, 0.85, smoothstep(0.03, 0.55, vista.y));
	vec3 rr = reflect(-vista, normalize(vec3(n.x * ras, max(ny, 0.25), n.y * ras)));
	rr = normalize(vec3(rr.x, max(rr.y, 0.02), rr.z));
	float t1 = 60.0;
	if (caudal_lado > 0.0) {
		float ta = 0.0;
		float tb = 1.2;
		for (int i = 0; i < 5; i++) {
			vec3 q = v_pos + rr * tb;
			if (textureLod(caudal_suelo, q.xz / caudal_lado, 0.0).r > q.y) {
				t1 = mix(ta, tb, 0.6);
				break;
			}
			ta = tb;
			tb *= 2.4;
		}
	}
	// Un barco está mucho más cerca que la costa: sin esto su reflejo se desarma.
	for (int i = 0; i < 4; i++) {
		vec4 q = espejo_cosas[i];
		vec3 o = q.xyz - v_pos;
		float tc = dot(o, rr);
		if (q.w > 0.0 && tc > 0.0) {
			t1 = mix(min(t1, tc), t1, smoothstep(q.w * q.w, q.w * q.w * 2.6, dot(o, o) - tc * tc));
		}
	}
	v_esp = vec4((espejo_vp * vec4(v_pos + rr * t1, 1.0)).xyw, t1 / (t1 + 6.0));
	// Nunca por debajo de donde nace el espejo en este punto: ahí ya es orilla.
	v_min = (espejo_vp * vec4(v_pos + vec3(-vista.x, max(vista.y, 0.0), -vista.z) * 60.0, 1.0)).yw;
#endif
}

void fragment() {
	// La trama viaja con la corriente en dos fases cruzadas: se estira en trazos
	// a lo largo del agua y antes de deshacerse vuelve a empezar.
	float f1 = fract(v_uv.z);
	float f2 = fract(v_uv.z + 0.5);
	vec4 a = texture(trama, v_uv.xy - v_flu.xy * (f1 * 1.0 - 0.5));
	vec4 b = texture(trama, v_uv.xy * 1.09 + vec2(0.37, 0.61) - v_flu.xy * (f2 - 0.5));
	vec4 tr = mix(a, b, clamp(abs(f1 * 2.0 - 1.0) * 1.43 - 0.215, 0.0, 1.0));
	vec2 fina = (tr.ba - 0.5) * v_uv.w;
#ifdef CAPA_ONDAS
	// Anillos de gotas, bigotes de barco: pendiente que calcula la simulación fina.
	if (caudal_zona.w > 0.0) {
		vec2 qo = (v_pos.xz - caudal_zona.xy) / caudal_zona.z;
		fina -= (texture(caudal_onda, qo).rg - 0.502) * 1.25;
	}
#endif
	vec2 nx = v_nor.xz + fina;
	float acorta = 1.0 - 0.5 * dot(nx, nx);
	float luz = v_luz.x;
	vec3 col = v_base.rgb * (1.0 - dot(fina, vec2(0.62, -0.56)) * 1.3);

#if defined(CAPA_RAYOS) && defined(SIN_CASCADA)
	float haz = texture(caudal_luz, v_ray.xy + fina * 0.25).r;
	col += color_playo * (haz * haz * tr.g * v_ray.z);
#endif

	// Fresnel y reflejo.
	float f = 1.0 - clamp((v_vis.y * v_nor.y + dot(nx, v_vis.xz)) * acorta, 0.0, 1.0);
#ifdef CAPA_REFLEJOS
	float fr = 0.05 + 0.90 * f * f * f * (0.5 + 0.5 * f);
	vec2 ue = v_esp.xy / max(v_esp.z, 0.001) * 0.5 + 0.5;
	// La onda fina corre la imagen sobre todo hacia arriba y abajo, como en el agua real.
	ue += vec2(dot(fina, vec2(v_vis.z, -v_vis.x)) * 0.08, dot(fina, v_vis.xz) * 0.20) * (min(0.35 + v_vis.y * 1.4, 1.0) * v_esp.w);
	ue.y = max(ue.y, v_min.x / max(v_min.y, 0.001) * 0.5 + 0.502);
	vec2 bd = clamp((0.5 - abs(ue - 0.5)) * 24.0, 0.0, 1.0);
	// La textura de un viewport tiene el cero arriba.
	vec3 cielo = mix(v_cielo, texture(espejo, vec2(ue.x, 1.0 - ue.y)).rgb, bd.x * bd.y * espejo_fuerza);
	col = mix(col, cielo * vec3(0.84, 0.98, 1.0), fr);
	// Manchas claras de borde neto; donde manda el reflejo se corren.
	col = mix(col, color_espuma, clamp((tr.g * 0.75 + (nx.x + nx.y) * 0.30 - 0.53) * 24.0, 0.0, 1.0) * v_luz.y * 0.42 * (1.0 - fr));
#else
	float f4 = f * f;
	float fr = 0.03 + 0.72 * f4 * f4;
	vec3 cielo = mix(cielo_bajo, cielo_alto, clamp(1.1 - f * 1.3, 0.0, 1.0));
	col = mix(col, cielo, fr * (0.45 + 0.55 * luz));
	// Destellos de cielo claro con borde neto, como nubes partidas por el agua.
	float claro = clamp((tr.g * 0.75 + (nx.x + nx.y) * 0.30 - 0.50) * 30.0, 0.0, 1.0) * (0.16 + 1.2 * fr) * luz;
	col = mix(col, color_espuma, min(claro, 0.75));
#endif
	// Las líneas turquesas van arriba del reflejo: flotan en la superficie.
	col += color_playo * (clamp((tr.r - 0.60) * 6.0, 0.0, 1.0) * v_luz.y * (1.0 - 0.65 * fr));

	// Sol en el agua.
	float nh = clamp((v_med.y * v_nor.y + dot(nx, v_med.xz)) * acorta, 0.0, 1.0);
	nh *= nh; nh *= nh; nh *= nh; nh *= nh; // 16
#ifdef CAPA_BRILLO
	// Un halo ancho que ondula y chispas cortas encima. De lejos la trama ya viene
	// promediada por la textura y no titila.
	float n64 = nh * nh * nh * nh;
	float n256 = n64 * n64 * n64 * n64;
	col += color_sol * ((nh * 0.10 + n64 * 0.42) * tr.g * 1.6 + n256 * clamp(tr.b * 6.0 - 2.7, 0.0, 1.0) * 2.4) * luz;
#else
	col += color_sol * (nh * nh * nh * nh * clamp((tr.r - 0.5) * 9.0, 0.0, 1.0) * 0.6 * luz);
#endif

	// Espuma con borde neto. La cantidad la da la simulación.
	float d = v_flu.z;
	float e = v_flu.w;
	vec3 espu = v_espu;
#ifdef CAPA_ESPUMA
	// Recién batida es un manto; al envejecer se abre en agujeros, queda en hilos y se va.
	float um = 1.06 - e * 0.92 - espuma * 0.24;
	float poro = tr.r * 0.70 + tr.g * 0.34 - um;
	float vive = clamp(e * 7.0 - 0.35, 0.0, 1.0);
	float esp = clamp(poro * 14.0, 0.0, 1.0) * vive;
	col = mix(col, color_playo * (0.55 + 0.6 * luz), clamp(poro * 9.0 + 0.9, 0.0, 1.0) * vive * (1.0 - esp) * 0.5);
#else
	float ee = e * (0.45 + 1.4 * espuma);
	float esp = clamp((tr.r * 0.80 + tr.g * 0.22 - 1.02 + ee * 1.15) * 11.0, 0.0, 1.0) * clamp(ee * 9.0 - 0.27, 0.0, 1.0);
#endif
#ifdef AGUA_HONDA
	ALBEDO = mix(mix(col, espu, esp), color_bruma, v_luz.w);
#else
	// Encaje en la orilla: más ancho donde el agua se mueve.
	float ob = v_luz.z;
	float falta = d - tr.g * 0.10 + 0.02;
	float orilla = clamp((ob - falta) / (ob * 0.55), 0.0, 1.0) * clamp((tr.r * 0.6 + tr.g * 0.5 + ob - d - 0.42) * 5.5, 0.0, 1.0) * (0.30 + 0.9 * espuma);
	esp = min(max(esp, orilla), 1.0);
	float cuerpo = max(v_base.a, fr);

#ifndef SIN_CASCADA
	float cae = v_cae.x;
	if (cae > 0.01) {
		// Las vetas bajan a plomo: se proyectan sobre un plano vertical de cara a la
		// caída, elegido entre 16 rumbos fijos y mezclado con el vecino. Con un rumbo
		// propio en cada píxel se torcerían.
		float ang = atan(v_cae.z, v_cae.y) * 2.546479; // 16 / TAU
		float r0 = floor(ang);
		float mz = smoothstep(0.2, 0.8, ang - r0);
		vec2 la = vec2(-sin(r0 * 0.392699), cos(r0 * 0.392699));
		vec2 lb = vec2(-sin((r0 + 1.0) * 0.392699), cos((r0 + 1.0) * 0.392699));
		// Gradientes a mano: donde cambia el rumbo la GPU elegiría mal el nivel de la textura.
		vec3 gx = dFdx(v_pos);
		vec3 gy = dFdy(v_pos);
		vec2 ua = vec2(dot(v_pos.xz, la), v_pos.y);
		vec2 ub = vec2(dot(v_pos.xz, lb), v_pos.y);
		vec2 ax = vec2(dot(gx.xz, la), gx.y);
		vec2 ay = vec2(dot(gy.xz, la), gy.y);
		vec2 bx = vec2(dot(gx.xz, lb), gx.y);
		vec2 by = vec2(dot(gy.xz, lb), gy.y);
		vec2 e1 = vec2(0.23, 0.034);
		vec2 e2 = vec2(0.61, 0.062);
		vec2 o1 = vec2(0.0, TIME * 0.30);
		vec2 o2 = vec2(0.3, TIME * 0.62);
		vec4 c1 = mix(textureGrad(trama, ua * e1 + o1, ax * e1, ay * e1), textureGrad(trama, ub * e1 + o1, bx * e1, by * e1), mz);
		vec4 c2 = mix(textureGrad(trama, ua * e2 + o2, ax * e2, ay * e2), textureGrad(trama, ub * e2 + o2, bx * e2, by * e2), mz);
		vec3 base = normalize(v_nor);
		vec3 vista = normalize(v_vis);
		float chorro = c1.g * 0.62 + c2.g * 0.38;
		vec3 cc = mix(color_hondo * 1.25, color_medio * 1.15, smoothstep(0.30, 0.46, chorro));
		cc = mix(cc, color_playo * 1.05, smoothstep(0.46, 0.62, chorro) * 0.92);
		float gota = smoothstep(0.66, 0.74, c2.r * 0.55 + c1.g * 0.55);
		cc = mix(cc, color_espuma, gota * (0.30 + 0.45 * espuma));
		cc *= mix(0.62, 1.06, smoothstep(0.10, 0.55, luz)) * (0.82 + 0.24 * clamp(dot(base, normalize(sol)) + 0.3, 0.0, 1.0));
		// Filo redondo del labio y contraluz en los costados.
		float labio = smoothstep(0.02, 0.35, cae) * (1.0 - smoothstep(0.45, 0.95, cae));
		cc += color_playo * (labio * 0.55 + pow(1.0 - max(dot(base, vista), 0.0), 3.0) * 0.40);
		// Abajo se rompe en espuma.
		float pie = smoothstep(0.30, 0.60, e + (c1.r - 0.5) * 0.35);
		cc = mix(cc, espu, pie * (0.45 + 0.5 * espuma) * (0.55 + 0.45 * smoothstep(0.35, 0.6, chorro)));
		float q = smoothstep(0.05, 0.75, cae);
		col = mix(col, cc, q);
		esp *= 1.0 - q;
		cuerpo = max(cuerpo, 0.97 * q);
		d += cae * 0.06;
	}
#endif
	col = mix(col, espu, esp);
	// Se ve el fondo en lo playo; borde definido, sin escalones.
	ALPHA = clamp((d - tr.g * 0.085 + 0.016) * 24.0, 0.0, 1.0) * max(cuerpo, esp);
	ALBEDO = mix(col, color_bruma, v_luz.w);
#endif
}
