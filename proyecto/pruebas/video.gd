extends Node
## Película de la entrega, para --write-movie, a tiempo real de simulación salvo donde
## la velocidad lo dice. PARTE elige el tramo; DESDE salta sin grabar cuadros útiles.
## Cada toma: segundo, x, z, giro, alza, distancia, velocidad del agua.
var v: Node
var t := 0.0
var alto := 28.0
var hecho := {}
var cartel: Label

# De seco a lleno y la cascada de varios ángulos.
var ruta := [
	[0.0, 60, 56, 0.72, 0.62, 84.0, 1.0],
	[3.0, 40, 34, 0.55, 0.55, 30.0, 1.0],
	[7.0, 46, 46, 0.30, 0.50, 22.0, 2.0],
	[11.0, 66, 58, 0.85, 0.52, 28.0, 3.0],
	[16.0, 84, 76, 0.75, 0.45, 46.0, 8.0],
	[23.0, 108, 92, 0.75, 0.50, 44.0, 8.0],
	[27.0, 137, 120, 0.75, 0.32, 30.0, 2.0],
	[33.0, 139, 122, 0.78, 0.30, 27.0, 6.0],
	[38.0, 139, 122, 0.95, 0.22, 22.0, 1.0],
	[43.0, 138, 121, 0.55, 0.12, 13.0, 1.0],
	[48.0, 139, 122, -0.10, 0.30, 21.0, 1.0],
	[53.0, 138, 119, -0.75, 0.55, 20.0, 1.0],
	[57.0, 137, 118, 0.65, 1.05, 24.0, 1.0],
	[62.0, 128, 118, 0.75, 0.42, 105.0, 8.0],
	[69.0, 172, 168, 0.75, 0.55, 74.0, 8.0],
	[76.0, 206, 208, 0.80, 0.38, 70.0, 6.0],
	[82.0, 206, 210, 1.10, 0.20, 40.0, 1.0],
	[87.0, 212, 200, 1.90, 0.16, 20.0, 1.0],
	[93.0, 214, 198, 2.10, 0.22, 26.0, 1.0],
	# Barco
	[94.0, 222, 246, 0.35, 0.36, 21.0, 1.0],
	[106.0, 224, 226, 1.15, 0.50, 24.0, 1.0],
	# Bombas en la laguna
	[106.2, 84, 78, 0.45, 0.50, 27.0, 1.0],
	[112.0, 85, 77, 0.60, 0.46, 27.0, 1.0],
	[117.0, 90, 73, 0.75, 0.50, 30.0, 1.0],
	# Desviar el río
	[117.2, 62, 64, 0.60, 0.72, 38.0, 1.0],
	[123.0, 62, 66, 0.55, 0.62, 36.0, 2.0],
	[131.0, 64, 68, 0.70, 0.55, 34.0, 3.0],
	# Todo junto, de lejos
	[131.2, 132, 128, 0.75, 0.62, 225.0, 1.0],
	[138.0, 132, 128, 0.95, 0.55, 235.0, 1.0]]
var cortes := [94.0, 106.2, 117.2, 131.2]
var guion := [
	[1.6, "manantial"], [2.0, "caudal", 0.55], [17.0, "caudal", 0.95], [30.0, "caudal", 0.6], [57.5, "mar"], [58.0, "caudal", 0.9], [82.0, "caudal", 0.55],
	[94.0, "barco", 222, 246, -0.78], [94.8, "anda", 0.0, 1.0], [98.6, "anda", 0.55, 1.0], [106.1, "anda", 0.0, 0.0],
	[107.0, "bomba", 82, 80, 1.0], [109.6, "bomba", 88, 74, 1.4], [112.6, "bomba", 98, 66, 1.2], [114.6, "piedra", 82, 78, 1.8],
	[117.6, "alza", 66, 58], [118.2, "alza", 66, 58], [118.8, "alza", 67, 58], [119.2, "cava", 61, 65], [119.8, "cava", 61, 69], [120.4, "cava", 60, 74], [121.0, "cava", 60, 79], [121.6, "cava", 61, 84], [122.2, "cava", 60, 71], [122.6, "cava", 60, 77]]

func _ready() -> void:
	v = load("res://demo/valle.tscn").instantiate()
	add_child(v)
	while not v.listo:
		await get_tree().process_frame
	v.agua.manual = true
	v.ui.oculto = true
	v.ui.marcas_visibles = false
	v.ui.queue_redraw()
	v.set_process(false)
	v.ui.poner("espuma", 0.3)
	# PARTE=barco graba solo ese tramo, con el mar ya crecido.
	if OS.get_environment("PARTE") == "barco":
		v.poner_mar(true)
		v.ui.poner("caudal", 0.55)
		v.poner_manantial(Vector3(176, v.agua.ground_height(176, 170), 170))
		for g in guion:
			if g[0] < 94.0:
				hecho[g] = true
		t = 88.0
		for i in range(ruta.size()):
			if ruta[i][0] < 94.0:
				ruta[i] = [ruta[i][0], 222, 246, 0.35, 0.36, 21.0, 8.0]
		ruta = ruta.filter(func(r): return r[0] <= 106.0)
	var c := CanvasLayer.new()
	cartel = Label.new()
	cartel.position = Vector2(26, 530)
	cartel.add_theme_font_size_override("font_size", 20)
	cartel.add_theme_color_override("font_color", Color(1, 0.97, 0.92))
	cartel.add_theme_color_override("font_shadow_color", Color(0.1, 0.05, 0.15, 0.8))
	c.add_child(cartel)
	add_child(c)
	seed(7)

func _hacer(g: Array) -> void:
	var y := func(x: float, z: float) -> Vector3: return Vector3(x, v.agua.ground_height(x, z), z)
	match g[1]:
		"manantial": v.poner_manantial(y.call(36, 27))
		"caudal": v.ui.poner("caudal", g[2])
		"mar": v.poner_mar(true)
		"barco":
			v._g = g[4]
			v.poner_barco(y.call(g[2], g[3]))
		"anda": v.mando = Vector2(g[2], g[3])
		"bomba":
			v.tamano = g[4]
			v.tirar_bomba(y.call(g[2], g[3]) + Vector3.UP * 3.0)
		"piedra":
			v.tamano = g[4]
			v.tirar_piedra(y.call(g[2], g[3]) + Vector3.UP * 5.0)
		"alza", "cava":
			for i in 3:
				v.agua.sculpt(g[2], g[3], 4.2, 1.0 if g[1] == "alza" else -1.0)

func _process(dt: float) -> void:
	if not v.listo or not cartel:
		return
	t += dt
	if t >= ruta[-1][0]:
		get_tree().quit()
		return
	for g in guion:
		if t >= g[0] and not hecho.has(g):
			hecho[g] = true
			_hacer(g)
	var i := 0
	while t >= ruta[i + 1][0]:
		i += 1
	var b: Array = ruta[i]
	var c: Array = ruta[i + 1]
	var junto := func(x: float, y: float) -> bool: return cortes.any(func(k): return x < k and y >= k)
	var a: Array = ruta[i - 1] if i > 0 and not junto.call(ruta[i - 1][0], b[0]) else b
	var d: Array = ruta[i + 2] if i + 2 < ruta.size() and not junto.call(c[0], ruta[i + 2][0]) else c
	if junto.call(b[0], c[0]):
		c = b
		d = b
	var k: float = (t - b[0]) / maxf(ruta[i + 1][0] - b[0], 0.01)
	var q := []
	for j in range(1, 7):
		q.append(cubic_interpolate(b[j], c[j], a[j], d[j], k) if j < 6 else lerpf(b[j], c[j], smoothstep(0.0, 1.0, k)))
	var quiere: float = v.agua.ground_height(q[0], q[1]) + 0.6
	if v.oceano.visible:
		quiere = maxf(quiere, v.oceano.position.y)
	if cortes.any(func(x): return t - dt < x and t >= x) or t < 0.1:
		alto = quiere
	alto = lerpf(alto, quiere, 0.06)
	v.foco = Vector3(q[0], 0, q[1])
	v.giro = q[2]
	v.alza = q[3]
	v.lejos = maxf(q[4], 6.0)
	var barco: bool = t > 95.0 and t < 106.2 and v._barcos.has(v.barco_activo)
	if barco:
		v.foco = v._barcos[v.barco_activo].nodo.position
	v.agua.speed = q[5]
	var y0 := alto
	v._process(0.0)
	# La altura del foco va suave, no pegada al suelo.
	v._f = Vector3(v.foco.x, y0, v.foco.z)
	if barco:
		v._f = v._f.lerp(v._barcos[v.barco_activo].nodo.position, 1.0)
	v._g = v.giro
	v._a = v.alza
	v._l = v.lejos
	var dir := Vector3(sin(v._g) * cos(v._a), sin(v._a), cos(v._g) * cos(v._a))
	var ojo: Vector3 = v._f + dir * v._l
	ojo.y = maxf(ojo.y, v.agua.ground_height(ojo.x, ojo.z) + 0.8)
	if v.sacudon > 0.001:
		v.sacudon *= exp(-dt * 5.0)
		ojo += Vector3(sin(t * 61.0), sin(t * 83.0), sin(t * 71.0)) * v.sacudon * 0.5
	v.cam.position = ojo
	v.cam.look_at(v._f, Vector3.UP)
	cartel.text = "" if q[5] < 1.3 else "agua a velocidad ×%d" % roundi(q[5])
