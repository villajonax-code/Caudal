// Lo que el agua le hace a lo que tiene debajo. Para cualquier shader sin luces de
// suelo, piedras o barcos: en vertex() llamar a caudal_vertice y en fragment() a
// caudal_desvio (antes de leer texturas) y a caudal_fondo (sobre el color final).
// No lee la pantalla ni la profundidad: usa el mapa de nivel que manda la simulación.

uniform sampler2D caudal_nivel : filter_linear, repeat_disable; // R nivel en m, G humedad
uniform sampler2D caudal_luz : filter_linear_mipmap, repeat_enable; // red de luz
uniform sampler2D caudal_onda : filter_linear, repeat_disable; // pendiente de las ondas finas
uniform sampler2D caudal_trama : filter_linear_mipmap, repeat_enable;
uniform highp vec4 caudal_zona = vec4(0.0, 0.0, 1.0, 0.0); // ventana de ondas finas: x, z, lado, fuerza
uniform float caudal_lado = 0.0; // lado del mapa; 0 = todavía no hay agua
uniform float caudal_mar = -100000.0; // nivel del mar de afuera del mapa
uniform float espejo_nivel = -100000.0;
uniform vec3 caudal_absorbe = vec3(0.34, 0.05, 0.05); // por metro: el rojo se va primero
uniform vec3 caudal_tinte : source_color = vec3(0.07, 0.72, 0.74);
uniform vec3 caudal_sol = vec3(-0.62, 0.55, 0.56);
uniform float caudal_red : hint_range(0.0, 3.0) = 1.0;

const uint CAUDAL_ESPEJO = 524288u; // capa 20: solo la ve la cámara del reflejo

// p: posición en el mundo, que puede cambiar. Devuelve metros de agua encima y humedad.
vec2 caudal_vertice(inout vec3 p, uint capas) {
	if ((capas & CAUDAL_ESPEJO) != 0u) {
		// En el reflejo, lo que está bajo el agua se aplasta contra el espejo.
		p.y = max(p.y, espejo_nivel);
		return vec2(-9.0, 0.0);
	}
#ifdef SECO
	return vec2(-9.0, 0.0);
#else
	if (caudal_lado <= 0.0) {
		return vec2(-9.0, 0.0);
	}
	vec2 uv = p.xz / caudal_lado;
	vec2 l = textureLod(caudal_nivel, uv, 0.0).rg;
	if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0) {
		l = vec2(caudal_mar, 0.0);
	}
	float h = l.x - p.y;
#ifdef CAPA_REFRACCION
	// Visto desde el aire, el fondo parece estar más cerca de la superficie.
	p.y += max(h, 0.0) * 0.24;
#endif
	return vec2(h, l.y);
#endif
}

// Qué deja pasar el agua: rojo, verde, azul y cuánto pone de su color. Va por vértice,
// porque cambia despacio. h: metros de agua; seno: altura de la mirada, 0 al ras y 1 a plomo.
vec4 caudal_paso(float h, float seno) {
	// La luz baja derecha y vuelve torcida hacia el ojo.
	float m = max(h, 0.0) * (0.85 + inversesqrt(1.0 - (1.0 - seno * seno) * 0.5625));
	return exp(-m * vec4(caudal_absorbe, 0.42));
}

#ifndef SECO
// Cuánto se corre lo que se ve del fondo, en metros, por la inclinación del agua.
vec2 caudal_desvio(highp vec3 p, vec2 v, float t) {
	vec2 o = vec2(0.0);
#ifdef CAPA_REFRACCION
	if (v.x > 0.0) {
		vec2 n = texture(caudal_trama, p.xz * 0.19 + vec2(t * 0.021, -t * 0.017)).ba * 1.6 - 0.8;
#ifdef CAPA_ONDAS
		n += (texture(caudal_onda, (p.xz - caudal_zona.xy) / caudal_zona.z).rg - 0.502) * caudal_zona.w * 2.2;
#endif
		o = n * min(v.x, 1.6) * 0.46;
	}
#endif
	return o;
}

// c: color del fondo ya iluminado. v: agua encima, humedad, sol 0..1. paso: caudal_paso().
// r: ruido 0..1 para que la orilla mojada no sea una raya.
vec3 caudal_fondo(vec3 c, highp vec3 p, vec3 v, vec4 paso, vec2 desvio, float r, float t) {
#ifdef CAPA_BORDE
	// Arena mojada: oscura en la orilla y donde el agua estuvo hace poco. Lo seco no la paga.
	if (v.x > -0.35 || v.y > 0.03) {
		float moja = max(clamp((v.y + r * 0.35 - 0.47) * 3.1, 0.0, 1.0), clamp((v.x + r * 0.10 + 0.15) * 5.5, 0.0, 1.0));
		// Bajo el agua no: ahí el color lo pone el agua.
		c *= 1.0 - moja * clamp(1.0 - v.x * 5.0, 0.15, 1.0) * vec3(0.34, 0.33, 0.255);
	}
#endif
#ifdef CAPA_FONDO
	if (v.x > 0.0) {
#ifdef CAPA_CAUSTICAS
		highp vec2 q = (p.xz + desvio + caudal_sol.xz * v.x * 0.55) * 0.155;
		float red = min(texture(caudal_luz, q + vec2(t * 0.020, t * 0.013)).r, texture(caudal_luz, q.yx * 1.27 + vec2(-t * 0.017, t * 0.023)).r);
		red = clamp(red * 2.4 - 0.50, 0.0, 1.0);
		c *= 1.0 + (red * red * 1.8 - 0.14) * caudal_red * min(v.x * 3.0, 1.0) * paso.g * clamp(v.z * 2.2 - 0.55, 0.0, 1.0);
#endif
		// Y el agua le pone lo suyo: turquesa claro, más cuanto más hay para atravesar.
		c = mix(caudal_tinte * (0.36 + 0.70 * v.z), c * paso.rgb, paso.a);
	}
#endif
	return c;
}

// Línea clara y fina donde el agua toca una piedra o un casco.
vec3 caudal_contacto(vec3 c, highp vec3 p, vec2 v, float luz, float t) {
#ifdef CAPA_BORDE
	if (abs(v.x) < 0.5) {
		float r = texture(caudal_trama, vec2(p.x + p.z, p.y * 2.0 + t * 0.10) * 0.35).g;
		c *= 1.0 - 0.32 * clamp((v.x + (r - 0.5) * 0.16 + 0.42) * 3.1, 0.0, 1.0) * clamp(0.4 - v.x * 20.0, 0.0, 1.0);
		float m = clamp((0.034 - abs(v.x - 0.015 + (r - 0.5) * 0.06)) * 40.0, 0.0, 1.0);
		c = mix(c, vec3(0.86, 1.0, 0.98) * (0.70 + 0.35 * luz), m * 0.8);
	}
#endif
	return c;
}
#endif
