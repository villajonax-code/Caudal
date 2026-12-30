extends Node3D
## Valle de prueba. Arranca seco: un toque usa la herramienta elegida.

enum Usa { MANANTIAL, BOMBA, PIEDRA, CAVAR, LEVANTAR, BARCO }

var agua: CaudalWater
var suelo: CaudalTerrain
var fx: CaudalEfectos
var sonido: CaudalSonido
var oceano: Node3D
var mat_mar: ShaderMaterial
var usa := Usa.MANANTIAL
## Tamaño de bombas, piedras y pincel, 0.4 .. 2.
var tamano := 1.0
var sacudon := 0.0
var _id := 10000
var valle: CaudalValley
var cam: Camera3D
var ui: CaudalPanel
var mat_agua: ShaderMaterial
var trama: ImageTexture
var mats: Array[ShaderMaterial] = []
var listo := false
var lado := 256.0

# Cámara
var foco := Vector3(66, 30, 62)
var giro := 0.72
var alza := 0.62
var lejos := 78.0
var _g := 0.72
var _a := 0.62
var _l := 78.0
var _f := Vector3(66, 30, 62)
var dedos := {}
var _toque_t := 0
var _toque_p := Vector2.ZERO
var _movio := false

var marcas: Array[Node3D] = []
# Cosas de la escena que siguen al suelo: id -> datos para moverlas en su MultiMesh.
var piedras := {}
var arboles := []
var _filas_piedras := PackedFloat32Array()
var _sectores := {}
var _caidas := {}
var _barcos := {}
var _mallas_piedra := []
var mat_obj: ShaderMaterial
var mat_piedra: ShaderMaterial
var vista: CaudalVista
var lienzo: CaudalLienzo
var barco_activo := -1
var mando := Vector2.ZERO
var _mando_t := -9.0
var _pincel := Vector3.INF
var _pincel_dedo := -1
var _pincel_t := 0.0
var _pide := {}
var _ritmo_t := 0.0
var _hilo: Thread
## Cámara puesta a mano (videos y mediciones): ojo y punto que mira.
## Hasta acá el reflejo usa los árboles enteros; más lejos, los simples.
const CORTE_ESPEJO := 34.0
var toma_ojo := Vector3.INF
var toma_mira := Vector3.ZERO

func _ready() -> void:
	cam = Camera3D.new()
	cam.fov = 58.0
	cam.near = 0.15
	cam.far = 1400.0
	add_child(cam)
	cam.make_current()
	lienzo = CaudalLienzo.new()
	lienzo.camara = cam
	lienzo.escala = 0.8 if OS.has_feature("mobile") else 1.0
	add_child(lienzo)
	ui = CaudalPanel.new()
	ui.escena = self
	var capa := CanvasLayer.new()
	capa.add_child(ui)
	add_child(capa)
	RenderingServer.set_default_clear_color(Color(0.98, 0.70, 0.60))
	# El valle se calcula en otro hilo: la app no se congela al abrir.
	valle = CaudalValley.new()
	_hilo = Thread.new()
	_hilo.start(func(): valle.generate())
	while _hilo.is_alive():
		await get_tree().process_frame
	_hilo.wait_to_finish()
	await _armar()
	listo = true
	ui.listo()
	# Medición sin manos: godot ... -- auto
	if "medir" in OS.get_cmdline_user_args():
		add_child(load("res://pruebas/medicion.gd").new())
	if "auto" in OS.get_cmdline_user_args():
		_automatico()


func _automatico() -> void:
	poner_manantial(Vector3(36, agua.ground_height(36, 27), 27))
	agua.flow = 60.0
	agua.speed = 8.0
	poner_mar(true)
	while agua.stats().sim_time < 40.0:
		await get_tree().process_frame
	agua.flow = 24.0
	agua.speed = 1.0
	poner_barco(Vector3(84, 0, 78))
	tirar_bomba(Vector3(80, agua.ground_height(80, 82), 82))
	await get_tree().create_timer(0.3).timeout
	ui.medir(1.5)
	await get_tree().create_timer(1.8).timeout
	get_tree().quit()

func _notification(que: int) -> void:
	# Con la app en segundo plano el agua no gasta batería.
	if agua and (que == NOTIFICATION_APPLICATION_PAUSED or que == NOTIFICATION_APPLICATION_RESUMED):
		agua.paused = que == NOTIFICATION_APPLICATION_PAUSED

func _exit_tree() -> void:
	if _hilo and _hilo.is_started():
		_hilo.wait_to_finish()

func _armar() -> void:
	trama = ImageTexture.create_from_image(CaudalWater.detail_image(512))
	var mt := _mat("res://demo/terreno.gdshader")
	mt.set_shader_parameter("trama", trama)
	suelo = CaudalTerrain.new()
	add_child(suelo)
	suelo.setup(valle.ground(), valle.colors(), valle.size(), valle.cell(), valle.sun())
	suelo.set_material(mt)
	await get_tree().process_frame
	var ma := ArrayMesh.new()
	ma.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, valle.surroundings())
	var afuera := MeshInstance3D.new()
	afuera.mesh = ma
	afuera.material_override = mt
	add_child(afuera)
	mats.append(mt)
	_objetos()
	afuera.layers |= CaudalVista.CAPA_ESPEJO
	var cielo := CaudalCielo.new()
	cielo.name = "Cielo"
	cielo.position = Vector3(128, 0, 128)
	cielo.layers |= CaudalVista.CAPA_ESPEJO
	add_child(cielo)
	cielo.armar(trama)

	mat_agua = _mat("res://addons/caudal/shaders/agua.gdshader")
	mat_agua.set_shader_parameter("trama", trama)
	agua = CaudalWater.new()
	add_child(agua)
	agua.setup(valle.ground(), valle.ground(), valle.light(), valle.size(), valle.cell())
	agua.set_material(mat_agua)
	agua.set_hardness(valle.hardness())
	if OS.has_feature("mobile"):
		agua.detail = 0.8
	agua.add_rocks(_filas_piedras)
	agua.terrain = suelo
	agua.sea_level = valle.sea_level()
	agua.exploded.connect(_exploto)
	agua.splashed.connect(_salpico)
	agua.rock_landed.connect(_piedra_quieta)
	agua.rock_destroyed.connect(_piedra_rota)
	agua.ground_changed.connect(_suelo_cambio)
	agua.picked.connect(_tocado)
	agua.body_lost.connect(_perdido)

	mat_mar = _mat("res://addons/caudal/shaders/agua.gdshader")
	mat_mar.set_shader_parameter("trama", trama)
	mat_mar.set_shader_parameter("mar", 1.0)
	# El mar de afuera en dos mallas: la honda va opaca y no paga lo que tapa.
	oceano = Node3D.new()
	oceano.visible = false
	add_child(oceano)
	var mallas_mar := []
	for hondo in [false, true]:
		var mo := ArrayMesh.new()
		mo.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, valle.ocean(hondo))
		var no := MeshInstance3D.new()
		no.mesh = mo
		no.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		oceano.add_child(no)
		mallas_mar.append(no)

	vista = CaudalVista.new()
	add_child(vista)
	vista.celda = valle.cell()
	vista.lienzo = lienzo
	vista.preparar(agua, cam, trama)
	vista.sumar_agua(mat_agua)
	mallas_mar[0].material_override = mat_mar
	mallas_mar[1].material_override = vista.sumar_mar(mat_mar)
	vista.sumar_suelo(suelo, mt)
	vista.sumar_fondo(mat_piedra)
	vista.sumar_fondo(mat_obj)

	fx = CaudalEfectos.new()
	fx.trama = trama
	fx.mat_agua = mat_piedra
	add_child(fx)
	vista.reflejar(fx)
	sonido = CaudalSonido.new()
	sonido.agua = agua
	add_child(sonido)

func _mat(ruta: String) -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = load(ruta)
	return m

func _objetos() -> void:
	mat_obj = _mat("res://demo/objeto.gdshader")
	mats.append(mat_obj)
	# Lo que toca el agua se moja; los árboles no pagan esa cuenta.
	mat_piedra = ShaderMaterial.new()
	mat_piedra.shader = Shader.new()
	mat_piedra.shader.code = mat_obj.shader.code.replace("shader_type spatial;", "shader_type spatial;\n#define MOJA")
	mat_piedra.set_shader_parameter("techo", 1.15)
	mats.append(mat_piedra)
	# Por sectores: lo que no se ve no se dibuja.
	var sector := 32.0
	var grupos := {}
	var r := valle.rocks()
	for i in range(0, r.size(), 8):
		var k := Vector3i(int(r[i] / sector), int(r[i + 2] / sector), 10 + int(r[i + 6]))
		var b := Basis(Vector3.UP, r[i + 5]).scaled_local(Vector3(r[i + 3], r[i + 3] * r[i + 4], r[i + 3] * 0.96))
		var t := Transform3D(b, Vector3(r[i], r[i + 1] - r[i + 3] * r[i + 4] * 0.25, r[i + 2]))
		var id := i / 8
		var o := {"t": t, "hunde": r[i + 3] * r[i + 4] * 0.25, "k": k, "id": id}
		piedras[id] = o
		_filas_piedras.append_array([r[i], r[i + 2], r[i + 3], r[i + 4], id])
		grupos.get_or_add(k, []).append([t, Color.WHITE, clampf(r[i + 7] * 1.5, 0.35, 1.0), o])
	var a := valle.trees()
	for i in range(0, a.size(), 8):
		var k := Vector3i(int(a[i] / sector), int(a[i + 2] / sector), int(a[i + 5]))
		var t := Transform3D(Basis(Vector3.UP, a[i + 4]).scaled(Vector3.ONE * a[i + 3]), Vector3(a[i], a[i + 1], a[i + 2]))
		var c := Color(0.86, 0.95, 0.9).lerp(Color(1.16, 1.02, 0.92), a[i + 6])
		if a[i + 5] < 0.5 and a[i + 6] > 0.86:
			c = Color(1.75, 0.80, 0.75)
		var o := {"t": t, "k": k, "arbol": true, "vivo": true}
		arboles.append(o)
		grupos.get_or_add(k, []).append([t, c, clampf(a[i + 7] * 1.6, 0.4, 1.0), o])
	var mallas := {}
	for q in 3:
		_mallas_piedra.append(CaudalModelos.piedra(q + 2, 2))
		mallas[10 + q] = [_mallas_piedra[q], CaudalModelos.piedra(q + 2, 1), CaudalModelos.piedra(q + 2, 0)]
	for q in 2:
		mallas[q] = [CaudalModelos.arbol(q == 1, 0), CaudalModelos.arbol(q == 1, 1), CaudalModelos.arbol(q == 1, 2)]
	_bosque_lejano(mallas)
	for k in grupos:
		for i in grupos[k].size():
			var o: Dictionary = grupos[k][i][3]
			o.i = i
			o.mm = []
			_sectores.get_or_add(Vector2i(k.x, k.y), []).append(o)
		for nivel in 3:
			var mm := MultiMesh.new()
			mm.transform_format = MultiMesh.TRANSFORM_3D
			mm.use_colors = true
			mm.use_custom_data = true
			mm.mesh = mallas[k.z][nivel]
			mm.instance_count = grupos[k].size()
			for i in grupos[k].size():
				mm.set_instance_transform(i, grupos[k][i][0])
				mm.set_instance_color(i, grupos[k][i][1])
				mm.set_instance_custom_data(i, Color(grupos[k][i][2], 0, 0, 0))
				grupos[k][i][3].mm.append(mm)
			var n := MultiMeshInstance3D.new()
			n.multimesh = mm
			n.material_override = mat_obj if k.z < 10 else mat_piedra
			n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			# La distancia se mide al centro del sector, de 32 m.
			var corte := [0.0, 34.0, 88.0, 420.0] if k.z < 10 else [0.0, 30.0, 70.0, 170.0]
			n.visibility_range_begin = corte[nivel]
			n.visibility_range_end = corte[nivel + 1]
			add_child(n)
			# En el reflejo, los mismos árboles y piedras con menos caras.
			var ne := [CORTE_ESPEJO, 0.0, 420.0] if k.z < 10 else [0.0, 170.0, 0.0]
			if ne[nivel] > 0.0:
				var e := MultiMeshInstance3D.new()
				e.multimesh = mm
				e.material_override = n.material_override
				e.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
				e.layers = CaudalVista.CAPA_ESPEJO
				if k.z < 10 and nivel == 2:
					e.visibility_range_begin = CORTE_ESPEJO
				e.visibility_range_end = ne[nivel]
				add_child(e)

## Árboles de afuera del mapa: solo la versión de lejos, por sectores grandes.
func _bosque_lejano(mallas: Dictionary) -> void:
	var a := valle.far_trees()
	var g := {}
	for i in range(0, a.size(), 8):
		var c := Color(0.86, 0.95, 0.9).lerp(Color(1.16, 1.02, 0.92), a[i + 6])
		var t := Transform3D(Basis(Vector3.UP, a[i + 4]).scaled(Vector3.ONE * a[i + 3]), Vector3(a[i], a[i + 1], a[i + 2]))
		g.get_or_add(Vector3i(int(floor(a[i] / 96.0)), int(floor(a[i + 2] / 96.0)), int(a[i + 5])), []).append([t, c])
	for k in g:
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_colors = true
		mm.use_custom_data = true
		mm.mesh = mallas[k.z][2]
		mm.instance_count = g[k].size()
		for i in g[k].size():
			mm.set_instance_transform(i, g[k][i][0])
			mm.set_instance_color(i, g[k][i][1])
			mm.set_instance_custom_data(i, Color(0.85, 0, 0, 0))
		var n := MultiMeshInstance3D.new()
		n.multimesh = mm
		n.material_override = mat_obj
		n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		n.visibility_range_end = 520.0
		n.layers |= CaudalVista.CAPA_ESPEJO
		add_child(n)

# --- Agua -------------------------------------------------------------------

func poner_manantial(p: Vector3) -> void:
	agua.add_spring(p.x, p.z, 2.4)
	sonido.manantial(p)
	var m := MeshInstance3D.new()
	var s := SphereMesh.new()
	s.radius = 0.55
	s.height = 1.5
	s.radial_segments = 10
	s.rings = 6
	m.mesh = s
	var mt := StandardMaterial3D.new()
	mt.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mt.albedo_color = Color(0.72, 1.0, 0.95)
	m.material_override = mt
	m.position = p + Vector3.UP * 3.4
	m.visible = ui.marcas_visibles
	add_child(m)
	marcas.append(m)

func quitar_manantiales() -> void:
	agua.clear_springs()
	for m in marcas:
		m.queue_free()
	marcas.clear()

func vaciar() -> void:
	quitar_manantiales()
	agua.reset()

func poner_mar(si: bool) -> void:
	agua.sea = si

## Suelo, piedras y árboles como al principio.
func rehacer() -> void:
	for id in _caidas:
		_caidas[id].queue_free()
	_caidas.clear()
	quitar_barcos()
	agua.restore_ground(_filas_piedras)
	for id in piedras:
		piedras[id].erase("rota")
		_mover_cosa(piedras[id], piedras[id].t)
	for o in arboles:
		o.vivo = true
		_mover_cosa(o, o.t)

func _nuevo_id() -> int:
	_id += 1
	return _id

# --- Bombas, piedras y barcos -----------------------------------------------

## La bomba sale de la cámara y cae justo en el punto.
func tirar_bomba(p: Vector3) -> void:
	var desde := cam.global_position - cam.global_basis.y * 0.8 - cam.global_basis.z * 1.2
	var d := p - desde
	if d.length() > 55.0:
		desde = p - d.normalized() * 55.0
	var t := clampf(p.distance_to(desde) / 38.0, 0.35, 1.45)
	var v := (p - desde) / t + Vector3.UP * 0.5 * 9.81 * t
	agua.throw_bomb(_nuevo_id(), desde, v, tamano)

func tirar_piedra(p: Vector3) -> void:
	var id := _nuevo_id()
	var r := 1.5 * tamano
	agua.drop_rock(id, p + Vector3.UP * (6.0 + r), Vector3.ZERO, r, 0.8)

func poner_barco(p: Vector3) -> void:
	var id := _nuevo_id()
	var b := CaudalModelos.barco(mat_piedra)
	vista.reflejar(b)
	b.visible = false
	add_child(b)
	_barcos[id] = {"nodo": b, "v": Vector3.ZERO, "flota": 0.0}
	agua.add_boat(id, p.x, p.z, _g + PI, 5.2)
	barco_activo = id

func quitar_barcos() -> void:
	agua.clear_boats()
	for id in _barcos:
		_barcos[id].nodo.queue_free()
	_barcos.clear()
	barco_activo = -1

func _perdido(id: int) -> void:
	if _barcos.has(id):
		_barcos[id].nodo.queue_free()
		_barcos.erase(id)
		if barco_activo == id:
			barco_activo = -1 if _barcos.is_empty() else _barcos.keys()[-1]
	elif _caidas.has(id):
		_caidas[id].queue_free()
		_caidas.erase(id)

func _exploto(p: Vector3, t: float, hondo: float) -> void:
	fx.explosion(p, t, hondo)
	sonido.explosion(p, t, hondo)
	var d := cam.global_position.distance_to(p)
	sacudon = maxf(sacudon, clampf(t * 14.0 / (d + 6.0), 0.0, 1.0))
	if hondo > 1.2:
		return
	# Los árboles cercanos salen volando.
	var n := 0
	for o in arboles:
		var q: Vector3 = o.t.origin
		if o.vivo and Vector2(q.x - p.x, q.z - p.z).length() < 4.6 * t:
			o.vivo = false
			_mover_cosa(o, Transform3D(Basis.from_scale(Vector3.ONE * 0.0001), q))
			if n < 5:
				fx.tronco(o.mm[1].mesh, mat_obj, o.t, p, t)
			n += 1

func _salpico(p: Vector3, t: float) -> void:
	fx.salpicadura(p, t)
	sonido.chapuzon(p, t)

func _piedra_nodo(id: int) -> MultiMeshInstance3D:
	if not _caidas.has(id):
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_colors = true
		mm.use_custom_data = true
		mm.mesh = _mallas_piedra[id % 3]
		mm.instance_count = 1
		mm.set_instance_color(0, Color.WHITE)
		mm.set_instance_custom_data(0, Color(0.9, 0, 0, 0))
		mm.set_instance_transform(0, Transform3D.IDENTITY)
		var n := MultiMeshInstance3D.new()
		n.multimesh = mm
		n.material_override = mat_piedra
		n.layers |= CaudalVista.CAPA_ESPEJO
		add_child(n)
		_caidas[id] = n
	return _caidas[id]

func _piedra_quieta(id: int, p: Vector3, r: float) -> void:
	var n := _piedra_nodo(id)
	n.basis = Basis(Vector3.UP, id * 1.7).scaled_local(Vector3(r, r * 0.8, r * 0.96))
	n.position = p - Vector3.UP * r * 0.2
	n.set_meta("hunde", r * 0.2)
	sonido.derrumbe(p, 0.5)
	fx.polvo(p, r * 0.5)

func _piedra_rota(id: int) -> void:
	if _caidas.has(id):
		fx.polvo(_caidas[id].position, 1.0)
		_caidas[id].queue_free()
		_caidas.erase(id)
	elif piedras.has(id):
		piedras[id].rota = true
		_mover_cosa(piedras[id], Transform3D(Basis.from_scale(Vector3.ONE * 0.0001), piedras[id].t.origin))

func _mover_cosa(o: Dictionary, t: Transform3D) -> void:
	for mm in o.mm:
		mm.set_instance_transform(o.i, t)

func _suelo_cambio(r: Rect2) -> void:
	r = r.grow(1.0)
	for z in range(int(r.position.y / 32.0), int(r.end.y / 32.0) + 1):
		for x in range(int(r.position.x / 32.0), int(r.end.x / 32.0) + 1):
			for o in _sectores.get(Vector2i(x, z), []):
				var t: Transform3D = o.t
				if not r.has_point(Vector2(t.origin.x, t.origin.z)):
					continue
				if o.has("arbol"):
					if not o.vivo:
						continue
					var y := agua.ground_height(t.origin.x, t.origin.z)
					if absf(y - t.origin.y) > 1.3:
						o.vivo = false
						_mover_cosa(o, Transform3D(Basis.from_scale(Vector3.ONE * 0.0001), t.origin))
						fx.tronco(o.mm[1].mesh, mat_obj, t, t.origin + Vector3(randf() - 0.5, 0, randf() - 0.5), 0.15)
					else:
						t.origin.y = y
						_mover_cosa(o, t)
				elif not o.has("rota"):
					t.origin.y = agua.ground_height(t.origin.x, t.origin.z) - o.hunde
					_mover_cosa(o, t)
	for id in _caidas:
		var n: Node3D = _caidas[id]
		if n.has_meta("hunde") and r.has_point(Vector2(n.position.x, n.position.z)):
			n.position.y = agua.ground_height(n.position.x, n.position.z) - n.get_meta("hunde")

func _cuerpos(dt: float) -> void:
	var b := agua.bodies()
	var bombas := []
	for i in range(0, b.size(), 12):
		var id := int(b[i])
		var p := Vector3(b[i + 2], b[i + 3], b[i + 4])
		match int(b[i + 1]):
			0:
				bombas.append([id, p, b[i + 11]])
			1:
				var n := _piedra_nodo(id)
				var r := b[i + 11]
				n.basis = (Basis(Vector3(1, 0.4, 0.2).normalized(), p.y * 0.35) * Basis(Vector3.UP, id * 1.7)).scaled_local(Vector3(r, r * 0.8, r * 0.96))
				n.position = p
			2:
				if _barcos.has(id):
					var q: Dictionary = _barcos[id]
					var n: Node3D = q.nodo
					n.visible = true
					n.position = p
					n.basis = Basis(Vector3.UP, b[i + 5]) * Basis(Vector3.RIGHT, b[i + 6]) * Basis(Vector3.BACK, -b[i + 7])
					q.v = Vector3(b[i + 8], b[i + 9], b[i + 10])
					q.flota = b[i + 11]
	fx.gotas_propias = not vista.capas.gotas
	fx.bombas(bombas, dt)
	vista.agitado = not b.is_empty() or fx.activo()
	vista.cosas.clear()
	for q in _barcos.values():
		vista.cosas.append(Vector4(q.nodo.position.x, q.nodo.position.y + 0.8, q.nodo.position.z, 2.6))
	vista.cosas.append_array(fx.sueltas())
	# Manejo: la palanca o las flechas.
	var m := mando
	if m == Vector2.ZERO:
		m = Vector2(Input.get_axis("ui_left", "ui_right"), Input.get_axis("ui_down", "ui_up"))
	if barco_activo >= 0:
		var ahora := Time.get_ticks_msec() * 0.001
		if m != Vector2.ZERO:
			_mando_t = ahora
		agua.drive_boat(barco_activo, m.y, -m.x)
		if ahora - _mando_t < 1.2 and _barcos.has(barco_activo):
			var p: Vector3 = _barcos[barco_activo].nodo.position
			foco = foco.lerp(p + _barcos[barco_activo].v * 0.6, 1.0 - exp(-dt * 4.0))
	sonido.barcos(_barcos, barco_activo, m.y)

# --- Cámara y dedos ---------------------------------------------------------

func _input(e: InputEvent) -> void:
	if not listo:
		return
	# En PC el mouse hace de dedo: izquierdo gira, derecho desplaza, rueda acerca.
	if e is InputEventMouseButton:
		if e.button_index == MOUSE_BUTTON_WHEEL_UP and e.pressed:
			lejos *= 0.88
		elif e.button_index == MOUSE_BUTTON_WHEEL_DOWN and e.pressed:
			lejos *= 1.14
		elif e.button_index == MOUSE_BUTTON_LEFT:
			_dedo(90, e.position, e.pressed)
		return
	if e is InputEventMouseMotion:
		if e.button_mask & MOUSE_BUTTON_MASK_LEFT:
			_mover(90, e.position, e.relative)
		elif e.button_mask & MOUSE_BUTTON_MASK_RIGHT:
			_pan(e.relative)
		return
	if e is InputEventKey and e.pressed and not e.echo and e.keycode >= KEY_1 and e.keycode <= KEY_6:
		ui.elegir(e.keycode - KEY_1)
		return
	if e is InputEventScreenTouch:
		_dedo(e.index, e.position, e.pressed)
	elif e is InputEventScreenDrag:
		_mover(e.index, e.position, e.relative)

func _dedo(id: int, p: Vector2, baja: bool) -> void:
	if baja:
		if ui.tomar(id, p):
			return
		dedos[id] = p
		if dedos.size() == 1 and (usa == Usa.CAVAR or usa == Usa.LEVANTAR):
			_pincel_dedo = id
			_pincel_t = 0.12
			_pintar(p)
		elif dedos.size() > 1:
			_pincel_dedo = -1
			_pincel = Vector3.INF
		if dedos.size() == 1:
			_toque_t = Time.get_ticks_msec()
			_toque_p = p
			_movio = false
		else:
			_movio = true
	else:
		if ui.soltar(id, p):
			return
		if id == _pincel_dedo:
			_pincel_dedo = -1
			_pincel = Vector3.INF
			dedos.erase(id)
			return
		if dedos.has(id) and dedos.size() == 1 and not _movio and Time.get_ticks_msec() - _toque_t < 400:
			tocar(p)
		dedos.erase(id)

func tocar(p: Vector2) -> void:
	var o := cam.project_ray_origin(p)
	var d := cam.project_ray_normal(p)
	if usa == Usa.MANANTIAL:
		var h: Vector3 = agua.raycast(o, d)
		if h.is_finite():
			poner_manantial(h)
	else:
		var id := _nuevo_id()
		_pide[id] = usa
		agua.pick(id, o, d)

func _tocado(id: int, p: Vector3, hondo: float) -> void:
	var u: int = _pide.get(id, -1)
	_pide.erase(id)
	if not p.is_finite():
		return
	match u:
		Usa.BOMBA: tirar_bomba(p)
		Usa.PIEDRA: tirar_piedra(p)
		Usa.BARCO:
			if hondo > 0.4:
				poner_barco(p)
			else:
				ui.avisar("El barco necesita agua: tocá una laguna o el mar")

func _pintar(p: Vector2) -> void:
	_pincel = agua.raycast(cam.project_ray_origin(p), cam.project_ray_normal(p))

func _mover(id: int, p: Vector2, rel: Vector2) -> void:
	if ui.arrastrar(id, p):
		return
	if not dedos.has(id):
		return
	if p.distance_to(_toque_p) > 14.0:
		_movio = true
	if id == _pincel_dedo:
		dedos[id] = p
		_pintar(p)
		return
	if dedos.size() == 1:
		dedos[id] = p
		if _movio:
			giro -= rel.x * 0.0052
			alza = clampf(alza + rel.y * 0.0046, 0.03, 1.5)
		return
	# Dos dedos: pellizco acerca, arrastre desplaza, giro rota.
	var otro = null
	for k in dedos:
		if k != id:
			otro = dedos[k]
			break
	var antes: Vector2 = dedos[id]
	var d0: Vector2 = antes - otro
	var d1: Vector2 = p - otro
	if d0.length() > 20.0 and d1.length() > 20.0:
		lejos *= d0.length() / d1.length()
		giro += d0.angle_to(d1)
	dedos[id] = p
	_pan((p - antes) * 0.5)

func _pan(rel: Vector2) -> void:
	var k := lejos * 0.0019
	var b := Basis(Vector3.UP, giro)
	foco += b * Vector3(-rel.x * k, 0, -rel.y * k * 1.35)

func _process(dt: float) -> void:
	if not listo:
		return
	lejos = clampf(lejos, 1.6, 420.0)
	foco.x = clampf(foco.x, 2.0, lado - 2.0)
	foco.z = clampf(foco.z, 2.0, lado - 2.0)
	# Se mira la superficie del agua, no el fondo.
	foco.y = maxf(agua.ground_height(foco.x, foco.z) + 0.6, agua.water_height(foco.x, foco.z))
	if oceano.visible:
		foco.y = maxf(foco.y, oceano.position.y)
	_cuerpos(dt)
	if _pincel_dedo >= 0 and _pincel.is_finite():
		# Diez pinceladas por segundo: el suelo baja parejo, no a saltos.
		_pincel_t += dt
		if _pincel_t >= 0.1:
			var k := minf(_pincel_t, 0.2) * 4.2 * sqrt(tamano)
			_pincel_t = 0.0
			agua.sculpt(_pincel.x, _pincel.z, 3.2 * tamano, -k if usa == Usa.CAVAR else k)
			if randf() < 0.25:
				sonido.derrumbe(_pincel, 0.25)
			_pintar(dedos[_pincel_dedo])
	var st := agua.stats()
	# Si el procesador no llega al ritmo real, la malla pierde detalle antes que el agua velocidad.
	_ritmo_t += dt
	if _ritmo_t > 1.5 and OS.has_feature("mobile"):
		_ritmo_t = 0.0
		if st.pace < 0.95 and agua.speed < 1.5:
			agua.detail = maxf(0.45, agua.detail - 0.1)
		elif st.pace > 0.99 and st.step_ms + st.mesh_ms * 0.5 < 6.0:
			agua.detail = minf(1.0, agua.detail + 0.05)
	oceano.visible = st.sea_level > -1000.0
	if oceano.visible:
		oceano.position.y = st.sea_level
		vista.nivel_mar = st.sea_level
	else:
		vista.nivel_mar = -1.0e6
	if oceano.visible:
		vista.ajustar("mar_tiempo", st.sea_time)
		vista.ajustar("mar_alto", agua.sea_waves * clampf(1.0 - (agua.sea_level - st.sea_level) * 0.7, 0.0, 1.0))
	var s := 1.0 - exp(-dt * 13.0)
	_g = lerpf(_g, giro, s)
	_a = lerpf(_a, alza, s)
	_l = exp(lerpf(log(_l), log(lejos), s))
	_f = _f.lerp(foco, s)
	var dir := Vector3(sin(_g) * cos(_a), sin(_a), cos(_g) * cos(_a))
	var ojo := _f + dir * _l
	# Nunca debajo del suelo.
	if ojo.x > 0.0 and ojo.z > 0.0 and ojo.x < lado and ojo.z < lado:
		ojo.y = maxf(ojo.y, agua.ground_height(ojo.x, ojo.z) + 0.7)
		ojo.y = maxf(ojo.y, minf(agua.level_under_camera(), ojo.y + 3.0) + 0.35)
	if sacudon > 0.001:
		sacudon *= exp(-dt * 5.0)
		var q := Time.get_ticks_msec() * 0.05
		ojo += Vector3(sin(q * 1.3), sin(q * 1.9), sin(q * 1.6)) * sacudon * 0.022 * minf(_l, 40.0)
	if toma_ojo.is_finite():
		ojo = toma_ojo
		_f = toma_mira
		_l = ojo.distance_to(_f)
	cam.position = ojo
	# De lejos la bruma se aclara: el valle entero se tiene que leer.
	vista.bruma = 0.17 / maxf(_l, 78.0)
	for m in mats:
		m.set_shader_parameter("bruma", vista.bruma)
	vista.ajustar("bruma", vista.bruma)
	cam.look_at(_f, Vector3.UP)
	cam.near = clampf(_l * 0.02, 0.08, 1.0)
	for i in marcas.size():
		marcas[i].position.y += sin(Time.get_ticks_msec() * 0.003 + i) * 0.004
