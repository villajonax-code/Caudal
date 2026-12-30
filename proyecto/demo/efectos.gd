class_name CaudalEfectos
extends Node3D
## Lo que salta por el aire: columna de agua, gotas, tierra, humo y fogonazo.
## El golpe, las olas y la espuma son de la simulación; esto solo la acompaña.
## Todo sale de un fondo fijo de piezas: tirar cien bombas no crea nada nuevo.

const PIEZAS := 48

var trama: Texture2D
var mat_agua: ShaderMaterial
var _lote: Array[Dictionary] = []
var _chorros: Array[Dictionary] = []
## Con la capa de gotas prendida, las gotas las calcula la simulación.
var gotas_propias := false
var _fogon: Array[Dictionary] = []
var _troncos: Array[Dictionary] = []
var _bombas := {}
var _malla_bomba: Mesh
var _mat_bomba: ShaderMaterial

func _ready() -> void:
	var q := QuadMesh.new()
	q.size = Vector2.ONE
	for i in 14:
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_custom_data = true
		mm.mesh = q
		mm.instance_count = PIEZAS
		var n := MultiMeshInstance3D.new()
		n.multimesh = mm
		n.custom_aabb = AABB(Vector3(-25, -10, -25), Vector3(50, 50, 50))
		n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		var m := ShaderMaterial.new()
		m.shader = preload("res://demo/trozo.gdshader")
		m.set_shader_parameter("trama", trama)
		m.render_priority = 1
		n.material_override = m
		n.visible = false
		add_child(n)
		_lote.append({"n": n, "m": m, "t": 99.0, "dura": 1.0})
	for i in 12:
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_custom_data = true
		mm.mesh = q
		mm.instance_count = PIEZAS
		var n := MultiMeshInstance3D.new()
		n.multimesh = mm
		n.custom_aabb = AABB(Vector3(-14, -4, -14), Vector3(28, 30, 28))
		n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		var m := ShaderMaterial.new()
		m.shader = preload("res://addons/caudal/shaders/chorro.gdshader")
		m.set_shader_parameter("trama", trama)
		m.render_priority = 1
		n.material_override = m
		n.visible = false
		add_child(n)
		_chorros.append({"n": n, "m": m, "t": 99.0, "dura": 1.0})
	var e := SphereMesh.new()
	e.radial_segments = 14
	e.rings = 8
	for i in 3:
		var n := MeshInstance3D.new()
		n.mesh = e
		var m := StandardMaterial3D.new()
		m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		m.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
		m.albedo_color = Color(1.0, 0.75, 0.35)
		n.material_override = m
		n.visible = false
		add_child(n)
		_fogon.append({"n": n, "m": m, "t": 99.0, "r": 1.0})
	_malla_bomba = CaudalModelos.bomba()
	_mat_bomba = mat_agua

func _libre(l: Array[Dictionary]) -> Dictionary:
	var mejor := l[0]
	for d in l:
		if d.t - d.get("dura", 0.0) > mejor.t - mejor.get("dura", 0.0):
			mejor = d
	return mejor

## Lenguas de agua que salen de un aro. sube y abre en m/s; tam en m; parejas = repartidas
## en ronda, como la lámina de una corona, y no al azar.
func _chorro(p: Vector3, cuantas: int, radio: float, sube: float, abre: float, tam: float, parejas: bool) -> void:
	var c := _libre(_chorros)
	var mm: MultiMesh = c.n.multimesh
	cuantas = mini(cuantas, PIEZAS)
	mm.visible_instance_count = cuantas
	var giro := randf() * TAU
	for i in cuantas:
		var a := giro + TAU * (i + randf() * 0.7) / cuantas if parejas else randf() * TAU
		var r := randf_range(0.85, 1.1) if parejas else sqrt(randf())
		var d := Vector3(cos(a), 0.0, sin(a))
		var y := sube * (randf_range(0.72, 1.05) if parejas else randf_range(0.30, 1.05) * (1.15 - 0.35 * r))
		var v := d * abre * r * randf_range(0.75, 1.25) + Vector3.UP * y
		mm.set_instance_transform(i, Transform3D(Basis.IDENTITY, d * radio * r))
		mm.set_instance_custom_data(i, Color(v.x, v.y, v.z, tam * randf_range(0.65, 1.3)))
	c.t = 0.0
	c.dura = sube * 0.205 + 0.35
	c.n.position = p
	c.n.visible = true
	c.m.set_shader_parameter("dura", c.dura)
	c.m.set_shader_parameter("t", 0.0)

## tipo: 0 gotas, 1 tierra, 2 humo
func _estallar(p: Vector3, tipo: int, cuantas: int, fuerza: float, tam: float, alto: float, dura: float, color: Color) -> void:
	var d := _libre(_lote)
	var mm: MultiMesh = d.n.multimesh
	cuantas = mini(cuantas, PIEZAS)
	mm.visible_instance_count = cuantas
	for i in cuantas:
		var a := randf() * TAU
		var r := sqrt(randf())
		var v := Vector3(cos(a) * r, alto * randf_range(0.45, 1.0), sin(a) * r) * fuerza
		if tipo == 2:
			v = Vector3(cos(a) * r, 0.25 + randf() * alto, sin(a) * r) * fuerza
		mm.set_instance_transform(i, Transform3D(Basis.IDENTITY, Vector3(cos(a), 0.2, sin(a)) * r * tam * 1.5))
		mm.set_instance_custom_data(i, Color(v.x, v.y, v.z, tam * randf_range(0.45, 1.25)))
	d.t = 0.0
	d.dura = dura
	d.n.position = p
	d.n.visible = true
	d.m.set_shader_parameter("tipo", tipo)
	d.m.set_shader_parameter("color", color)
	d.m.set_shader_parameter("dura", dura)

func explosion(p: Vector3, t: float, hondo: float) -> void:
	if hondo > 0.0:
		var k := clampf(hondo * 0.5, 0.35, 1.25)
		var z := sqrt(t * k)
		_chorro(p, 48, 0.8 * t, 13.0 * z, 1.3 * sqrt(t), 1.55 * t, false)
		_chorro(p, 48, 1.1 * t, 10.0 * z, 2.4 * sqrt(t), 1.25 * t, false)
		_chorro(p, 48, 1.7 * t, 7.2 * z, 3.8 * sqrt(t), 1.15 * t, true)
		if not vista_gotas():
			_estallar(p, 0, 48, 8.5 * sqrt(t), 0.34 * t, 1.75 * sqrt(k), 1.9, Color(0.72, 0.97, 0.96))
		_estallar(p, 2, 14, 2.6 * t, 2.3 * t, 0.8, 1.5, Color(0.86, 0.98, 0.98, 0.5))
	if hondo < 1.3:
		var f := _libre(_fogon)
		f.t = 0.0
		f.r = 3.2 * t
		f.n.position = p + Vector3.UP * 0.4
		f.n.visible = true
		_estallar(p, 1, 44, 9.0 * sqrt(t), 0.42 * t, 1.5, 2.0, Color(0.40, 0.27, 0.28))
		_estallar(p + Vector3.UP * t, 2, 22, 3.4 * t, 3.0 * t, 1.5, 2.6, Color(0.52, 0.40, 0.44, 0.85))

func salpicadura(p: Vector3, t: float) -> void:
	var k := clampf(t, 0.15, 3.0)
	if vista_gotas():
		if k > 0.35:
			_chorro(p, int(12 + 10 * k), 0.4 + 0.45 * k, 2.2 + 1.9 * k, 0.9 + 0.8 * k, 0.45 + 0.42 * k, true)
		return
	_estallar(p, 0, int(10 + 16 * k), 2.4 + 1.9 * k, 0.11 + 0.09 * k, 1.4, 1.1, Color(0.74, 0.97, 0.96))

func polvo(p: Vector3, t: float) -> void:
	_estallar(p, 2, 10, 1.6 + t, 0.8 + t, 0.5, 1.2, Color(0.72, 0.58, 0.52, 0.6))

func tronco(malla: Mesh, mat: Material, t: Transform3D, centro: Vector3, fuerza: float) -> void:
	var n := MultiMeshInstance3D.new()
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.use_colors = true
	mm.use_custom_data = true
	mm.mesh = malla
	mm.instance_count = 1
	mm.set_instance_transform(0, Transform3D.IDENTITY)
	mm.set_instance_color(0, Color.WHITE)
	mm.set_instance_custom_data(0, Color(0.8, 0, 0, 0))
	n.multimesh = mm
	n.material_override = mat
	n.transform = t
	add_child(n)
	var d := t.origin - centro
	d.y = 0.0
	d = d.normalized()
	_troncos.append({"n": n, "v": d * 9.0 * fuerza + Vector3.UP * 8.0 * fuerza, "eje": Vector3.UP.cross(d).normalized(), "w": 0.9 + 2.2 * fuerza, "t": 0.0, "y": t.origin.y})

func bombas(lista: Array, _dt: float) -> void:
	var vistas := {}
	for b in lista:
		vistas[b[0]] = true
		if not _bombas.has(b[0]):
			var n := MeshInstance3D.new()
			n.mesh = _malla_bomba
			n.material_override = _mat_bomba
			n.set_instance_shader_parameter("sola", 1.0)
			n.scale = Vector3.ONE * (0.36 * sqrt(b[2]))
			n.layers |= CaudalVista.CAPA_ESPEJO
			add_child(n)
			_bombas[b[0]] = n
		var m: Node3D = _bombas[b[0]]
		m.position = b[1]
		m.rotate(Vector3(0.7, 0.2, 0.6).normalized(), _dt * 7.0)
	for id in _bombas.keys():
		if not vistas.has(id):
			_bombas[id].queue_free()
			_bombas.erase(id)

## Centro y radio de las bombas en vuelo, para que su reflejo caiga donde va.
func sueltas() -> Array[Vector4]:
	var l: Array[Vector4] = []
	for n in _bombas.values():
		l.append(Vector4(n.position.x, n.position.y, n.position.z, n.scale.x * 1.2))
	return l

func vista_gotas() -> bool:
	return not gotas_propias

func activo() -> bool:
	if not _bombas.is_empty() or not _troncos.is_empty():
		return true
	for l in [_lote, _chorros, _fogon]:
		for d in l:
			if d.n.visible:
				return true
	return false

func _process(dt: float) -> void:
	for d in _lote:
		if d.t < d.dura:
			d.t += dt
			d.m.set_shader_parameter("t", d.t)
			d.n.visible = d.t < d.dura
	for d in _chorros:
		if d.t < d.dura:
			d.t += dt
			d.m.set_shader_parameter("t", d.t)
			d.n.visible = d.t < d.dura
	for d in _fogon:
		if d.t < 0.28:
			d.t += dt
			var k: float = d.t / 0.28
			d.n.scale = Vector3.ONE * d.r * (0.5 + sqrt(k))
			d.m.albedo_color = Color(1.0, 0.78 - k * 0.4, 0.4 - k * 0.3) * (1.0 - k)
			d.n.visible = d.t < 0.28
	for i in range(_troncos.size() - 1, -1, -1):
		var d := _troncos[i]
		d.t += dt
		d.v.y -= 9.8 * dt
		d.n.position += d.v * dt
		if d.eje.length() > 0.5 and d.t * d.w < 1.6:
			d.n.rotate(d.eje, d.w * dt)
		if d.n.position.y < d.y:
			d.n.position.y = d.y
			d.v = Vector3.ZERO
		if d.t > 2.6:
			d.n.scale *= exp(-dt * 6.0)
		if d.t > 3.4:
			d.n.queue_free()
			_troncos.remove_at(i)
