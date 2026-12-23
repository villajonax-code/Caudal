// Agua de Caudal. Sin luces ni lecturas de pantalla: la malla trae la normal,
// la corriente, la profundidad, la espuma y la luz horneada en cada vértice.
// La cascada es esta misma superficie: solo cambia hacia dónde corren las vetas.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_always, cull_disabled, shadows_disabled, fog_disabled;

uniform sampler2D trama : filter_linear_mipmap, repeat_enable; // R espuma, G nubes, BA normal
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

varying vec3 v_pos;
varying vec4 v_dat; // profundidad, espuma, luz, rapidez
varying vec2 v_vel;
varying vec3 v_nor;
varying float v_cae;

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
	float cae = smoothstep(0.50, 0.86, length(n));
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
	// Donde golpea la caída el agua se levanta en picos: la misma malla, batida.
	float golpe = smoothstep(0.60, 1.0, COLOR.b) * smoothstep(0.15, 0.5, d) * (1.0 - cae) * smoothstep(160.0, 60.0, dist);
	float pico = 0.5 + 0.5 * sin(p.x * 2.1 + TIME * 5.1 + sin(p.z * 1.3 - TIME * 3.7) * 1.2) * sin(p.z * 2.3 - TIME * 4.3 + sin(p.x * 1.7) * 1.1);
	p.y += golpe * (0.10 + 0.42 * pico * pico);
	// Cordones: la lámina que cae no es lisa, se junta en chorros que bajan.
	float cor = sin(p.x * 2.3 + p.z * 1.9 + sin(p.y * 0.5 + TIME * 4.0) * 0.5) * 0.6 + sin(p.x * 4.9 - p.z * 4.1 + p.y * 0.7 + TIME * 5.0) * 0.4;
	p.xz += n * cae * cor * 0.13 * smoothstep(0.0, 0.2, d);
	VERTEX = p;
	v_pos = (MODEL_MATRIX * vec4(p, 1.0)).xyz;
	v_dat = vec4(d + y * k, COLOR.b, COLOR.a, sp);
	v_vel = vel;
	v_nor = vec3(n.x, ny, n.y);
	v_cae = cae;
}

void fragment() {
	float d = v_dat.x;
	float sp = v_dat.w;
	float luz = v_dat.z;
	float cae = v_cae;
	vec3 vista = CAMERA_POSITION_WORLD - v_pos;
	float dist = length(vista);
	vista /= dist;
	vec3 s = normalize(sol);
	float cerca = smoothstep(95.0, 12.0, dist);

	// La trama viaja con la corriente en dos fases cruzadas: se estira en trazos
	// a lo largo del agua y antes de deshacerse vuelve a empezar.
	vec4 nube = texture(trama, v_pos.xz * 0.031);
	vec2 uv = v_pos.xz * 0.165;
	vec2 vel = v_vel * 0.165 * 0.75;
	float t = TIME * 0.45 + nube.g * 1.6;
	float f1 = fract(t);
	float f2 = fract(t + 0.5);
	vec4 a = texture(trama, uv - vel * (f1 - 0.5) * 2.2);
	vec4 b = texture(trama, uv * 1.09 + vec2(0.37, 0.61) - vel * (f2 - 0.5) * 2.2);
	vec4 tr = mix(a, b, smoothstep(0.15, 0.85, abs(f1 * 2.0 - 1.0)));

	vec2 fina = (tr.ba - 0.5) * (0.10 + 0.10 * min(sp, 3.0)) * (0.35 + 0.65 * olas) * mix(0.3, 1.0, cerca);
	vec3 base = normalize(v_nor);
	vec3 n = normalize(v_nor + vec3(fina.x, 0.0, fina.y) * (1.0 - cae));

	// Color por profundidad, en degradado amplio y limpio.
	float prof = max(d, 0.0) * turbidez;
	float hondo = 1.0 - exp(-prof * 0.55);
	vec3 col = mix(color_playo, color_medio, smoothstep(0.0, 0.42, hondo));
	col = mix(col, color_hondo, smoothstep(0.38, 1.0, hondo) * 0.92);
	col *= 0.92 + 0.22 * nube.g;

	// Sombra y sol horneados; el agua dispersa luz, así que la sombra no la apaga.
	float lado = clamp(dot(n, s) * 1.25, 0.0, 1.3);
	col *= mix(0.46, 0.80 + 0.36 * lado, smoothstep(0.12, 0.62, luz));
	// Lomos a contraluz: turquesa encendido donde la ola se afina.
	float lomo = clamp(length(v_nor.xz) * 1.5, 0.0, 1.0) * (1.0 - cae);
	col += color_playo * lomo * (0.16 + 0.30 * clamp(dot(-vista.xz, s.xz) * 0.8 + 0.3, 0.0, 1.0)) * (0.3 + 0.7 * luz);

	// Trazos claros que dibujan la corriente. Quietos casi no se ven.
	float veta = smoothstep(0.62, 0.86, tr.r - (0.62 - nube.g) * 0.45) * (0.05 + 0.50 * smoothstep(0.5, 3.0, sp)) * mix(0.45, 1.0, cerca);
	col += color_playo * veta * (0.30 + 0.50 * luz) * (1.0 - cae);

	// Reflejo del cielo.
	float cosv = max(dot(n, vista), 0.0);
	float fr = 0.03 + 0.72 * pow(1.0 - cosv, 4.0);
	float alto = clamp(reflect(-vista, n).y, 0.0, 1.0);
	vec3 cielo = mix(cielo_bajo, cielo_alto, smoothstep(0.02, 0.5, alto));
	col = mix(col, cielo, fr * (0.45 + 0.55 * luz) * (1.0 - cae * 0.75));
	// Destellos de cielo claro con borde neto, como nubes partidas por el agua.
	float parte = nube.g * 0.45 + tr.g * 0.55 + (n.x + n.z) * 0.30;
	float claro = smoothstep(0.66, 0.69, parte) * smoothstep(0.35, 0.65, luz) * (0.16 + 1.2 * fr) * (1.0 - cae) * smoothstep(0.1, 0.4, d);
	col = mix(col, color_espuma, clamp(claro, 0.0, 0.75));
	vec3 h = normalize(vista + s);
	float br = pow(max(dot(base, h), 0.0), 90.0) * smoothstep(0.55, 0.62, tr.r + (tr.b - 0.5) * 0.5);
	col += color_sol * br * 0.6 * smoothstep(0.3, 0.6, luz);

	// Espuma con borde neto y ancho variable. La cantidad la da la simulación.
	float e = v_dat.y * (0.45 + 1.4 * espuma);
	float umbral = 1.02 - e * 1.15;
	float hilo = smoothstep(umbral, umbral + 0.09, tr.r * 0.80 + tr.g * 0.22) * smoothstep(0.03, 0.14, e);
	// Encaje en la orilla: más ancho donde el agua se mueve.
	float ob = 0.05 + 0.10 * smoothstep(0.1, 1.2, sp) + 0.10 * v_dat.y;
	float orilla = smoothstep(ob, ob * 0.45, d - tr.g * 0.10 + 0.02) * smoothstep(0.42, 0.60, tr.r * 0.6 + tr.g * 0.5 + (ob - d)) * (0.30 + 0.9 * espuma);
	float esp = clamp(hilo + orilla * (1.0 - cae), 0.0, 1.0);

	vec3 espu = color_espuma * mix(vec3(0.50, 0.76, 0.86), vec3(1.05), smoothstep(0.10, 0.60, luz));
	// Turquesa por debajo donde la espuma es fina.
	espu = mix(mix(color_playo, espu, 0.62), espu, smoothstep(0.2, 0.75, e + tr.r * 0.4));

	float cuerpo = mix(0.46, 0.97, smoothstep(0.0, 0.62, hondo));

	if (cae > 0.01) {
		// Las vetas bajan a plomo: se proyectan sobre un plano vertical de cara a la
		// caída, elegido entre 16 rumbos fijos y mezclado con el vecino. Con un rumbo
		// propio en cada píxel se torcerían.
		float ang = atan(v_vel.y, v_vel.x) * 2.546479; // 16 / TAU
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
		float chorro = c1.g * 0.62 + c2.g * 0.38;
		vec3 cc = mix(color_hondo * 1.25, color_medio * 1.15, smoothstep(0.30, 0.46, chorro));
		cc = mix(cc, color_playo * 1.05, smoothstep(0.46, 0.62, chorro) * 0.92);
		float gota = smoothstep(0.66, 0.74, c2.r * 0.55 + c1.g * 0.55);
		cc = mix(cc, color_espuma, gota * (0.30 + 0.45 * espuma));
		cc *= mix(0.62, 1.06, smoothstep(0.10, 0.55, luz)) * (0.82 + 0.24 * clamp(dot(base, s) + 0.3, 0.0, 1.0));
		// Filo redondo del labio y contraluz en los costados.
		float labio = smoothstep(0.02, 0.35, cae) * (1.0 - smoothstep(0.45, 0.95, cae));
		cc += color_playo * (labio * 0.55 + pow(1.0 - max(dot(base, vista), 0.0), 3.0) * 0.40);
		// Abajo se rompe en espuma.
		float pie = smoothstep(0.30, 0.60, v_dat.y + (c1.r - 0.5) * 0.35);
		cc = mix(cc, espu, pie * (0.45 + 0.5 * espuma) * (0.55 + 0.45 * smoothstep(0.35, 0.6, chorro)));
		float q = smoothstep(0.05, 0.75, cae);
		col = mix(col, cc, q);
		esp *= 1.0 - q;
		cuerpo = max(cuerpo, 0.97 * q);
	}
	col = mix(col, espu, esp);

	// Se ve el fondo en lo playo; borde definido, sin escalones.
	float borde = smoothstep(0.004, 0.045, d - tr.g * 0.085 + 0.02 + cae * 0.06);
	cuerpo = max(cuerpo, 0.80 * smoothstep(2.5, 6.0, sp));
	ALPHA = borde * max(max(cuerpo, fr), esp);
	ALBEDO = mix(col, color_bruma, 1.0 - exp(-dist * bruma));
}
