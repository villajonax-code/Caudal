class_name CaudalPanel
extends Control
## Interfaz propia, dibujada y tocada a mano: cada dedo pertenece a un control o a
## la cámara, nunca a los dos.

const TINTA := Color(0.13, 0.09, 0.20, 0.62)
const CLARO := Color(1.0, 0.97, 0.92)
const TURQ := Color(0.36, 0.93, 0.87)

var escena: Node
var abierto := true
var marcas_visibles := true
var oculto := false
var _dueno := {}
var _fps := 0.0
var _peor := 0.0
var _acum := 0.0
var _cuenta := 0
var _maximo := 0.0
var _antes := 0
var _escala := 1.0
var _auto := true
var _lento := 0.0
var _medicion: PackedFloat32Array = []
var _medir_hasta := 0.0
var _suma := {}
var _informe := ""
var _cargando := true
var _ayuda := 12.0
var _aviso := ""
var _aviso_t := 0.0
var _cajas := {}
## La columna derecha muestra las capas del agua en lugar de los controles.
var ver_capas := false
const NOMBRES := {"reflejos": "Reflejos", "fondo": "Color del fondo", "refraccion": "Refracción", "causticas": "Luz en el fondo",
	"rayos": "Rayos de sol", "ondas": "Ondas finas", "borde": "Orilla mojada", "brillo": "Brillo del sol", "espuma": "Espuma", "gotas": "Gotas y bruma"}

var sliders := [
	{"id": "caudal", "txt": "Caudal", "v": 0.4, "fmt": func(v): return "%d m³/s" % roundi(v * 60.0)},
	{"id": "corriente", "txt": "Corriente", "v": 0.5, "fmt": func(v): return "%d %%" % roundi(v * 100)},
	{"id": "olas", "txt": "Olas", "v": 0.4, "fmt": func(v): return "%d %%" % roundi(v * 100)},
	{"id": "espuma", "txt": "Espuma", "v": 0.25, "fmt": func(v): return "%d %%" % roundi(v * 100)},
	{"id": "color", "txt": "Color", "v": 0.5, "fmt": func(v): return "más verde" if v < 0.35 else ("más azul" if v > 0.65 else "turquesa")},
	{"id": "erosion", "txt": "Erosión", "v": 0.25, "fmt": func(v): return "no" if v < 0.02 else "%d %%" % roundi(v * 100)},
	{"id": "tamano", "txt": "Tamaño de la herramienta", "v": 0.4, "fmt": func(v): return "×%.1f" % (0.4 + v * 1.5)},
	{"id": "volumen", "txt": "Sonido", "v": 0.7, "fmt": func(v): return "no" if v < 0.02 else "%d %%" % roundi(v * 100)},
]
var usos := ["Manantial", "Bomba", "Piedra", "Cavar", "Levantar", "Barco"]
var ayudas := ["Tocá el valle para abrir un manantial", "Tocá el agua o la tierra para tirar una bomba",
	"Tocá para soltar una piedra", "Arrastrá un dedo para cavar; con dos movés la cámara",
	"Arrastrá un dedo para levantar tierra; con dos movés la cámara", "Tocá una laguna o el mar para poner un barco"]
var botones := [
	{"id": "vaciar", "txt": "Vaciar"},
	{"id": "cerrar", "txt": "Cortar agua"},
	{"id": "mar", "txt": "Traer el mar"},
	{"id": "suelo", "txt": "Rehacer suelo"},
	{"id": "tiempo", "txt": "Tiempo ×1"},
	{"id": "medir", "txt": "Medir FPS"},
	{"id": "res", "txt": "3D: auto"},
	{"id": "capas", "txt": "Capas"},
	{"id": "panel", "txt": "Ocultar"},
]

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	if OS.has_feature("mobile"):
		_escala = 0.8

func listo() -> void:
	_cargando = false
	for s in sliders:
		aplicar(s)

func aplicar(s: Dictionary) -> void:
	var v: float = s.v
	var a: CaudalWater = escena.agua
	var m: ShaderMaterial = escena.mat_agua
	match s.id:
		"caudal": a.flow = v * 60.0
		"corriente": a.current = v
		"olas":
			m.set_shader_parameter("olas", v * 1.6)
			escena.vista.ajustar("olas", v * 1.6)
			a.sea_waves = v * 2.1
		"espuma":
			m.set_shader_parameter("espuma", v * 2.0)
			escena.vista.ajustar("espuma", v * 2.0)
		"erosion": a.erosion = 0.0 if v < 0.02 else v * 1.4
		"tamano": escena.tamano = 0.4 + v * 1.5
		"volumen": escena.sonido.volumen = 0.0 if v < 0.02 else v
		"color":
			var verde := [Color(0.42, 0.90, 0.66), Color(0.05, 0.62, 0.52), Color(0.01, 0.33, 0.34)]
			var turq := [Color(0.30, 0.86, 0.80), Color(0.03, 0.60, 0.68), Color(0.01, 0.34, 0.46)]
			var azul := [Color(0.36, 0.80, 0.94), Color(0.05, 0.47, 0.80), Color(0.03, 0.17, 0.46)]
			var n := ["color_playo", "color_medio", "color_hondo"]
			for i in 3:
				var c: Color = verde[i].lerp(turq[i], v * 2.0) if v < 0.5 else turq[i].lerp(azul[i], v * 2.0 - 1.0)
				m.set_shader_parameter(n[i], c)
				escena.vista.ajustar(n[i], c)

func poner(id: String, v: float) -> void:
	for s in sliders:
		if s.id == id:
			s.v = clampf(v, 0.0, 1.0)
			aplicar(s)

# --- Disposición ------------------------------------------------------------

func _margen() -> float:
	# Lugar para la cámara frontal y las esquinas redondas.
	return 44.0 if OS.has_feature("mobile") else 16.0

func _rect_slider(i: int) -> Rect2:
	var w := 300.0
	var alto := minf(60.0, (size.y - 100.0) / sliders.size())
	return Rect2(size.x - w - _margen(), 14.0 + i * alto, w, alto - 5.0)

func _rect_capa(i: int) -> Rect2:
	var alto := minf(48.0, (size.y - 100.0) / NOMBRES.size())
	return Rect2(size.x - 240.0 - _margen(), 14.0 + i * alto, 240.0, alto - 5.0)

func _rect_uso(i: int) -> Rect2:
	return Rect2(_margen() + (i % 2) * 134.0, 122.0 + (i / 2) * 52.0, 128.0, 46.0)

## Palanca para manejar el barco.
func _centro_mando() -> Vector2:
	return Vector2(_margen() + 116.0, size.y - 176.0)

func _hay_mando() -> bool:
	return escena.barco_activo >= 0

func elegir(i: int) -> void:
	escena.usa = i
	_ayuda = 8.0
	queue_redraw()

func avisar(t: String) -> void:
	_aviso = t
	_aviso_t = 3.5
	queue_redraw()

func _rect_boton(i: int) -> Rect2:
	if botones[i].id == "panel" and not abierto:
		return Rect2(size.x - 150.0 - _margen(), size.y - 70.0, 150.0, 54.0)
	var n := botones.size()
	var ancho := minf(186.0, (size.x - 2.0 * _margen() - 10.0 * (n - 1)) / n)
	var total := ancho * n + 10.0 * (n - 1)
	return Rect2((size.x - total) * 0.5 + i * (ancho + 10.0), size.y - 70.0, ancho, 54.0)

func tomar(id: int, p: Vector2) -> bool:
	if oculto:
		return false
	if _informe != "":
		_informe = ""
		_dueno[id] = {"tipo": "nada"}
		return true
	if abierto:
		for i in NOMBRES.size() if ver_capas else 0:
			if _rect_capa(i).grow(2.0).has_point(p):
				_dueno[id] = {"tipo": "nada"}
				var c: String = NOMBRES.keys()[i]
				escena.vista.capa(c, not escena.vista.capas[c])
				queue_redraw()
				return true
		for i in 0 if ver_capas else sliders.size():
			if _rect_slider(i).grow(5.0).has_point(p):
				_dueno[id] = {"tipo": "slider", "i": i}
				_deslizar(i, p)
				return true
		for i in usos.size():
			if _rect_uso(i).grow(3.0).has_point(p):
				_dueno[id] = {"tipo": "uso", "i": i}
				elegir(i)
				return true
	if _hay_mando() and p.distance_to(_centro_mando()) < 92.0:
		_dueno[id] = {"tipo": "mando"}
		_palanca(p)
		return true
	for i in botones.size():
		if (abierto or botones[i].id == "panel") and _rect_boton(i).grow(4.0).has_point(p):
			_dueno[id] = {"tipo": "boton", "i": i}
			return true
	return false

func arrastrar(id: int, p: Vector2) -> bool:
	if not _dueno.has(id):
		return false
	if _dueno[id].tipo == "slider":
		_deslizar(_dueno[id].i, p)
	elif _dueno[id].tipo == "mando":
		_palanca(p)
	return true

func _palanca(p: Vector2) -> void:
	var d := (p - _centro_mando()) / 62.0
	escena.mando = Vector2(d.x, -d.y).limit_length(1.0)

func soltar(id: int, p: Vector2) -> bool:
	if not _dueno.has(id):
		return false
	var d: Dictionary = _dueno[id]
	_dueno.erase(id)
	if d.tipo == "mando":
		escena.mando = Vector2.ZERO
	if d.tipo == "boton" and _rect_boton(d.i).grow(20.0).has_point(p):
		_pulsar(botones[d.i])
	return true

func _deslizar(i: int, p: Vector2) -> void:
	var r := _rect_slider(i)
	sliders[i].v = clampf((p.x - r.position.x - 16.0) / (r.size.x - 32.0), 0.0, 1.0)
	aplicar(sliders[i])

func _pulsar(b: Dictionary) -> void:
	var a: CaudalWater = escena.agua
	match b.id:
		"vaciar": escena.vaciar()
		"cerrar": escena.quitar_manantiales()
		"mar":
			escena.poner_mar(not a.sea)
		"suelo": escena.rehacer()
		"tiempo":
			var sig := {1.0: 2.0, 2.0: 4.0, 4.0: 1.0}
			a.speed = sig.get(a.speed, 1.0)
			b.txt = "Tiempo ×%d" % int(a.speed)
		"medir": prueba()
		"res":
			if _auto:
				_auto = false
				_escala = 1.0
			elif _escala > 0.9:
				_escala = 0.7
			elif _escala > 0.6:
				_escala = 0.5
			else:
				_auto = true
			escena.lienzo.escala = _escala
			b.txt = "3D: auto" if _auto else "3D: %d %%" % roundi(_escala * 100)
		"capas":
			ver_capas = not ver_capas
			b.txt = "Controles" if ver_capas else "Capas"
		"panel":
			abierto = not abierto
			b.txt = "Ocultar" if abierto else "Mostrar"

# --- Medición ---------------------------------------------------------------

var _paso_txt := "Midiendo"
var _guion := []
var _tramos := []
var _antes_cam := []

func _cero() -> void:
	_medicion = []
	_suma = {"step_ms": 0.0, "mesh_ms": 0.0, "upload_ms": 0.0, "active_tiles": 0.0, "tris": 0.0, "pace": 0.0, "n": 0, "dib": 0.0, "prim": 0.0, "cpu": 0.0, "gpu": 0.0}

func medir(seg: float) -> void:
	_guion = []
	_tramos = []
	_paso_txt = "Midiendo"
	_empezar(seg)

func _empezar(seg: float) -> void:
	_cero()
	RenderingServer.viewport_set_measure_render_time(escena.lienzo.vista3d.get_viewport_rid(), true)
	_medir_hasta = Time.get_ticks_msec() / 1000.0 + seg

## Prueba completa: el valle ya lleno, siempre el mismo, con la resolución fija. Mide cada
## tramo por separado y al final devuelve el valle como estaba.
func prueba() -> void:
	if _medir_hasta > 0.0:
		return
	_antes_cam = [escena.foco, escena.giro, escena.alza, escena.lejos, escena.agua.save_state(), _auto, _escala, escena.vista.capas.reflejos, escena.agua.flow]
	escena.agua.load_state(FileAccess.get_file_as_bytes("res://demo/lleno.agua").decompress(16000000, FileAccess.COMPRESSION_ZSTD))
	escena.agua.flow = 24.0
	_auto = false
	_escala = 0.8 if OS.has_feature("mobile") else _escala
	escena.lienzo.escala = _escala
	_tramos = []
	var ras := [Vector3(74, 28.9, 80), Vector3(106, 28.6, 73)]
	_guion = [
		["Cascada de cerca", 7.0, [Vector3(139, 0, 122), 0.75, 0.35, 24.0]],
		["Valle entero", 7.0, [Vector3(128, 0, 124), 0.75, 0.62, 215.0]],
		["Al ras del agua", 7.0, ras, true],
		["Al ras, sin reflejos", 7.0, ras, false],
		["Bombas", 7.0, [Vector3(84, 0, 78), 0.9, 0.42, 34.0]]]
	_seguir()

func _seguir() -> void:
	if _guion.is_empty():
		escena.toma_ojo = Vector3.INF
		escena.foco = _antes_cam[0]
		escena.giro = _antes_cam[1]
		escena.alza = _antes_cam[2]
		escena.lejos = _antes_cam[3]
		escena.agua.load_state(_antes_cam[4])
		escena.agua.flow = _antes_cam[8]
		var medida := _escala
		_auto = _antes_cam[5]
		escena.vista.capa("reflejos", _antes_cam[7])
		_mostrar()
		_escala = _antes_cam[6] if medida != _antes_cam[6] else medida
		escena.lienzo.escala = _escala
		_antes_cam = []
		return
	var g: Array = _guion.pop_front()
	_paso_txt = g[0]
	if g.size() > 3:
		escena.toma_ojo = g[2][0]
		escena.toma_mira = g[2][1]
		escena.vista.capa("reflejos", g[3])
	else:
		escena.vista.capa("reflejos", _antes_cam[7])
		escena.toma_ojo = Vector3.INF
		escena.foco = g[2][0]
		escena.giro = g[2][1]
		escena.alza = g[2][2]
		escena.lejos = g[2][3]
	_empezar(g[1])
	if g[0] == "Bombas":
		for i in 6:
			get_tree().create_timer(0.4 + i * 1.0).timeout.connect(func():
				var p := Vector3(84 + 9.0 * cos(i * 2.1), 0, 78 + 9.0 * sin(i * 2.1))
				p.y = escena.agua.ground_height(p.x, p.z)
				escena.tirar_bomba(p))

func _process(_dt: float) -> void:
	# Reloj real, no el delta de Godot, que está recortado.
	var ahora := Time.get_ticks_usec()
	var ms := (ahora - _antes) / 1000.0
	_antes = ahora
	if ms > 5000.0:
		return
	_acum += ms
	_cuenta += 1
	_maximo = maxf(_maximo, ms)
	_ayuda -= ms / 1000.0
	_aviso_t -= ms / 1000.0
	if _medir_hasta > 0.0:
		_medicion.append(ms)
		var s: Dictionary = escena.agua.stats()
		for k in ["step_ms", "mesh_ms", "upload_ms", "active_tiles", "tris", "pace"]:
			_suma[k] += s[k]
		_suma.dib += RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME)
		_suma.prim += RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)
		var vp: RID = escena.lienzo.vista3d.get_viewport_rid()
		_suma.cpu += RenderingServer.viewport_get_measured_render_time_cpu(vp) + RenderingServer.get_frame_setup_time_cpu()
		_suma.gpu += RenderingServer.viewport_get_measured_render_time_gpu(vp)
		_suma.n += 1
		if Time.get_ticks_msec() / 1000.0 > _medir_hasta:
			_medir_hasta = 0.0
			_cerrar_medicion()
	if _acum >= 500.0:
		_fps = _cuenta * 1000.0 / _acum
		_peor = _maximo
		if _auto and not _cargando:
			_ajustar()
		_acum = 0.0
		_cuenta = 0
		_maximo = 0.0
		if not oculto:
			queue_redraw()
	elif not _dueno.is_empty() and not oculto:
		queue_redraw()

func _ajustar() -> void:
	# Baja la resolución 3D si no llega a 58 FPS; la sube solo con margen claro.
	if not OS.has_feature("mobile"):
		return
	_lento = _lento + 0.5 if _fps < 57.0 else (minf(_lento, 0.0) - 0.5 if _fps > 80.0 else 0.0)
	var n := _escala
	if _lento >= 1.5:
		n = maxf(0.5, _escala - 0.1)
	elif _lento <= -4.0:
		n = minf(1.0, _escala + 0.1)
	if not is_equal_approx(n, _escala):
		_escala = n
		_lento = 0.0
		escena.lienzo.escala = n

func _cerrar_medicion() -> void:
	var t := _medicion.duplicate()
	t.sort()
	var total := 0.0
	for v in t:
		total += v
	var lentos := 0
	for v in t:
		if v > 20.0:
			lentos += 1
	var d := {"nombre": _paso_txt, "fps": 1000.0 * t.size() / total, "lento": 1000.0 / t[int(t.size() * 0.99)], "peor": t[-1], "medio": total / t.size(), "saltos": lentos, "cuadros": t.size()}
	for k in _suma:
		if k != "n":
			d[k] = _suma[k] / _suma.n
	_tramos.append(d)
	if _antes_cam.is_empty():
		_mostrar()
	else:
		_seguir()

func _mostrar() -> void:
	var a: CaudalWater = escena.agua
	var win := DisplayServer.window_get_size()
	var l := ["CAUDAL %s" % ProjectSettings.get_setting("application/config/version"), "%s · %s · %s" % [OS.get_model_name(), OS.get_name(), RenderingServer.get_video_adapter_name()],
		"Pantalla %d×%d a %d Hz, 3D al %d %%, tiempo ×%d" % [win.x, win.y, roundi(DisplayServer.screen_get_refresh_rate()), roundi(_escala * 100), roundi(a.speed)],
		"Caudal %d m³/s, mar %s, erosión %d %%, %d manantiales, %d barcos" % [roundi(a.flow), "sí" if a.sea else "no", roundi(a.erosion / 1.4 * 100.0), a.stats().springs, a.stats().boats], ""]
	for d in _tramos:
		l.append("FPS %s: %.1f · 1 %% más lento %.1f" % [d.nombre, d.fps, d.lento])
		l.append("cuadro %.1f ms, peor %.1f, %d de %d pasan de 20 ms · CPU %.1f · GPU %s" % [d.medio, d.peor, d.saltos, d.cuadros, d.cpu, "%.1f ms" % d.gpu if d.gpu > 0.01 else "sin dato"])
		l.append("agua %.2f ms/paso (ritmo %d %%), malla %.1f, subida %.2f · %d bloques, %d mil + %d mil triángulos" % [d.step_ms, roundi(d.pace * 100), d.mesh_ms, d.upload_ms, roundi(d.active_tiles), roundi(d.tris / 1000.0), roundi(maxf(d.prim - d.tris, 0.0) / 1000.0)])
	_informe = "\n".join(l)
	print(_informe)
	DisplayServer.clipboard_set(_informe)
	queue_redraw()

# --- Dibujo -----------------------------------------------------------------

func _texto(p: Vector2, s: String, t: int, c: Color, al := HORIZONTAL_ALIGNMENT_LEFT, w := -1.0) -> void:
	draw_string(ThemeDB.fallback_font, p, s, al, w, t, c)

func _caja(r: Rect2, c: Color, rad := 14) -> void:
	# Se arma una vez por color: el panel se redibuja seguido y no tiene que crear nada.
	var k := [c, rad]
	if not _cajas.has(k):
		var b := StyleBoxFlat.new()
		b.bg_color = c
		b.set_corner_radius_all(rad)
		b.anti_aliasing = true
		_cajas[k] = b
	draw_style_box(_cajas[k], r)

func _draw() -> void:
	if oculto:
		return
	if _cargando:
		_texto(Vector2(0, size.y * 0.5), "Armando el valle…", 34, Color(0.25, 0.12, 0.25), HORIZONTAL_ALIGNMENT_CENTER, size.x)
		return
	var x := _margen()
	var s: Dictionary = escena.agua.stats()
	_caja(Rect2(x, 16, 262, 96), TINTA)
	_texto(Vector2(x + 16, 62), "%d FPS" % roundi(_fps), 42, TURQ if _fps >= 57.0 else (Color(1.0, 0.85, 0.4) if _fps >= 30.0 else Color(1.0, 0.55, 0.5)))
	_texto(Vector2(x + 160, 48), "peor", 15, CLARO)
	_texto(Vector2(x + 160, 66), "%d ms" % roundi(_peor), 17, CLARO)
	_texto(Vector2(x + 16, 86), "agua %.1f ms · malla %.1f ms" % [s.step_ms, s.mesh_ms], 15, CLARO)
	_texto(Vector2(x + 16, 104), "%d m³ · %d bloques · 3D %d %%" % [roundi(s.volume), s.active_tiles, roundi(_escala * 100)], 15, CLARO)
	var t := ""
	if _medir_hasta > 0.0:
		t = "%s · faltan %d s" % [_paso_txt, ceili(_medir_hasta - Time.get_ticks_msec() / 1000.0)]
	elif _aviso_t > 0.0:
		t = _aviso
	elif abierto and (_ayuda > 0.0 or (s.springs == 0 and escena.usa == 0)):
		t = ayudas[escena.usa]
	if t != "" and _informe == "":
		var w := maxf(300.0, ThemeDB.fallback_font.get_string_size(t, HORIZONTAL_ALIGNMENT_LEFT, -1, 19).x + 44.0)
		var r := Rect2((size.x - w) * 0.5 - 20.0, size.y - 124, w, 42)
		_caja(r, Color(0.75, 0.25, 0.3, 0.8) if _medir_hasta > 0.0 else TINTA)
		_texto(r.position + Vector2(0, 28), t, 19, CLARO, HORIZONTAL_ALIGNMENT_CENTER, r.size.x)
	if abierto:
		for i in usos.size():
			var r := _rect_uso(i)
			_caja(r, Color(0.2, 0.62, 0.66, 0.9) if escena.usa == i else TINTA)
			_texto(r.position + Vector2(0, 30), usos[i], 18, CLARO, HORIZONTAL_ALIGNMENT_CENTER, r.size.x)
	if _hay_mando():
		var c := _centro_mando()
		draw_circle(c, 76.0, TINTA, true, -1.0, true)
		draw_arc(c, 76.0, 0.0, TAU, 48, Color(1, 1, 1, 0.25), 2.0, true)
		draw_circle(c + Vector2(escena.mando.x, -escena.mando.y) * 46.0, 30.0, TURQ if escena.mando != Vector2.ZERO else Color(1, 0.97, 0.92, 0.8), true, -1.0, true)
	if abierto and ver_capas:
		for i in NOMBRES.size():
			var r := _rect_capa(i)
			var si: bool = escena.vista.capas[NOMBRES.keys()[i]]
			_caja(r, TINTA)
			_texto(r.position + Vector2(16, r.size.y * 0.5 + 6.0), NOMBRES.values()[i], 16, CLARO if si else Color(1, 1, 1, 0.55))
			var k := Rect2(r.end.x - 62.0, r.position.y + r.size.y * 0.5 - 11.0, 46.0, 22.0)
			_caja(k, Color(0.2, 0.62, 0.66) if si else Color(1, 1, 1, 0.22), 11)
			draw_circle(Vector2(k.end.x - 11.0 if si else k.position.x + 11.0, k.get_center().y), 8.0, CLARO, true, -1.0, true)
	elif abierto:
		for i in sliders.size():
			var r := _rect_slider(i)
			var d: Dictionary = sliders[i]
			_caja(r, TINTA)
			_texto(r.position + Vector2(16, 21), d.txt, 16, CLARO)
			_texto(r.position + Vector2(16, 21), d.fmt.call(d.v), 15, TURQ, HORIZONTAL_ALIGNMENT_RIGHT, r.size.x - 32)
			var a := r.position + Vector2(16, r.size.y - 16.0)
			var w := r.size.x - 32.0
			_caja(Rect2(a - Vector2(0, 3), Vector2(w, 6)), Color(1, 1, 1, 0.25), 3)
			_caja(Rect2(a - Vector2(0, 3), Vector2(maxf(6.0, w * d.v), 6)), TURQ, 3)
			draw_circle(a + Vector2(w * d.v, 0), 11.0, CLARO, true, -1.0, true)
	for i in botones.size():
		if abierto or botones[i].id == "panel":
			var r := _rect_boton(i)
			if botones[i].id == "mar":
				botones[i].txt = "Sacar el mar" if escena.agua.sea else "Traer el mar"
			var pres := false
			for k in _dueno:
				pres = pres or (_dueno[k].tipo == "boton" and _dueno[k].i == i)
			_caja(r, Color(0.2, 0.62, 0.66, 0.85) if pres else TINTA)
			_texto(r.position + Vector2(0, 34), botones[i].txt, 16, CLARO, HORIZONTAL_ALIGNMENT_CENTER, r.size.x)
	if _informe != "":
		var lineas := _informe.split("\n")
		var alto := 70.0
		for l in lineas:
			alto += 27.0 if l.begins_with("FPS") else (20.0 if l != "" else 8.0)
		var r := Rect2(size.x * 0.5 - 370, maxf(8.0, (size.y - alto) * 0.5), 740, alto)
		_caja(r, Color(0.13, 0.09, 0.20, 0.95), 20)
		var y := 34.0
		for l in lineas:
			var f := l.begins_with("FPS")
			if f:
				y += 6.0
			_texto(r.position + Vector2(26, y), l, 21 if f else 14, TURQ if f else CLARO)
			y += 21.0 if f else (20.0 if l != "" else 8.0)
		_texto(r.position + Vector2(26, alto - 14.0), "Copiado. Sacale captura o pegámelo en el chat. Tocá para cerrar.", 15, Color(1, 1, 1, 0.7))
