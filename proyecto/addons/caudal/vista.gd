class_name CaudalVista
extends Node
## Cómo se ve el agua de Caudal 1.1: reflejos, fondo, ondas finas, espuma y gotas.
## Cada cosa es una capa que se prende o se apaga por separado. Apagada no cuesta
## nada: no es un "if" en el shader, el código directamente no está.
##
##   var vista := CaudalVista.new()
##   add_child(vista)
##   vista.preparar(agua, camara, trama)
##   vista.sumar_agua(material_del_agua)
##   vista.sumar_fondo(material_del_suelo)     # shader que incluye fondo.gdshaderinc
##   vista.reflejar(nodo)                      # lo que tiene que verse en el espejo

const CAPA_ESPEJO := 1 << 19
## Nombre -> símbolo del shader. Sin símbolo = la maneja la simulación.
const CAPAS := {
	"reflejos": "CAPA_REFLEJOS",
	"fondo": "CAPA_FONDO",
	"refraccion": "CAPA_REFRACCION",
	"causticas": "CAPA_CAUSTICAS",
	"rayos": "CAPA_RAYOS",
	"ondas": "CAPA_ONDAS",
	"borde": "CAPA_BORDE",
	"brillo": "CAPA_BRILLO",
	"espuma": "CAPA_ESPUMA",
	"gotas": "",
}
## Calidad del reflejo: puntos por lado respecto de la pantalla.
const PERFILES := {
	"movil": {"reflejo": 0.5, "gotas": 0.8},
	"alto": {"reflejo": 1.0, "gotas": 1.0},
}

var agua: CaudalWater
var camara: Camera3D
## Si el 3D se dibuja con un CaudalLienzo, para que el reflejo siga su tamaño.
var lienzo: CaudalLienzo
var capas := {}
## Nivel del mar que se ve fuera del mapa, o muy negativo si no hay.
var nivel_mar := -1.0e6
var _mats: Array[Dictionary] = [] # material, shader de base y símbolos propios
var _variantes := {}
var _vp: SubViewport
var _ojo: Camera3D
var _p := {}
var _cuadro := 0
## Puntos del reflejo por punto de pantalla, 0..1.
var calidad := 0.5
## Verdadero mientras se mueva algo que se refleja (barcos, bombas).
var agitado := false
## Barcos y otras cosas sueltas que se reflejan, hasta cuatro: centro y radio en metros.
var cosas: Array[Vector4] = []
var _antes := Transform3D()
var _nivel_antes := 0.0
var _quietos := 0
var _parte := 1.0 # alto del reflejo respecto del ancho
var _nivel := -1.0e6
var _fuerza := 0.0
var _luz: ImageTexture
var _trama: Texture2D
var _gotas: ShaderMaterial

func _init() -> void:
	for c in CAPAS:
		capas[c] = true
	_p = PERFILES.movil if OS.has_feature("mobile") else PERFILES.alto

func preparar(a: CaudalWater, c: Camera3D, trama: Texture2D) -> void:
	agua = a
	camara = c
	_trama = trama
	# Después de la cámara del juego: el espejo usa la pose de este cuadro.
	process_priority = 100
	_luz = ImageTexture.create_from_image(CaudalWater.caustic_image(256))
	_gotas = ShaderMaterial.new()
	_gotas.shader = load("res://addons/caudal/shaders/gotas.gdshader")
	# Después del agua: si no, el agua que está detrás las tapa.
	_gotas.render_priority = 2
	_gotas.set_shader_parameter("trama", trama)
	agua.set_spray_material(_gotas)
	camara.cull_mask &= ~CAPA_ESPEJO
	_vp = SubViewport.new()
	_vp.render_target_update_mode = SubViewport.UPDATE_DISABLED
	_vp.msaa_3d = Viewport.MSAA_DISABLED
	_vp.positional_shadow_atlas_size = 0
	_vp.audio_listener_enable_3d = false
	_vp.gui_disable_input = true
	add_child(_vp)
	if lienzo:
		# El espejo se dibuja antes que el lienzo; si no, el reflejo va un cuadro atrasado.
		RenderingServer.viewport_set_parent_viewport(_vp.get_viewport_rid(), lienzo.vista3d.get_viewport_rid())
	_ojo = Camera3D.new()
	_ojo.cull_mask = CAPA_ESPEJO
	_vp.add_child(_ojo)
	_ojo.current = true
	perfil("movil" if OS.has_feature("mobile") else "alto")

## "movil" o "alto". Todos tienen todas las capas; cambia el tamaño del reflejo.
func perfil(nombre: String) -> void:
	_p = PERFILES[nombre]
	calidad = _p.reflejo
	_aplicar()

func capa(nombre: String, si: bool) -> void:
	capas[nombre] = si
	_aplicar()

## Material del agua. De él salen dos hermanos: el de los bloques donde el agua cae y el
## opaco de lo muy hondo. Para cambiar un parámetro en los tres, usar `ajustar`.
func sumar_agua(m: ShaderMaterial) -> void:
	agua.set_fall_material(_sumar(m.duplicate(), m.shader, []))
	var hondo := _sumar(m.duplicate(), m.shader, ["SIN_CASCADA", "AGUA_HONDA"])
	# Antes que el suelo: lo que queda debajo ya no se pinta.
	hondo.render_priority = -1
	agua.set_deep_material(hondo)
	_sumar(m, m.shader, ["SIN_CASCADA"])
	agua.set_material(m)
	# Con más de metro y medio encima el fondo ya no se distingue: esa agua se dibuja opaca y tapa
	# al suelo de abajo antes de que la placa lo pinte.
	agua.opaque_depth = 1.6

## Mar de afuera del mapa: devuelve el material para la parte honda.
func sumar_mar(m: ShaderMaterial) -> ShaderMaterial:
	var h := _sumar(m.duplicate(), m.shader, ["SIN_CASCADA", "AGUA_HONDA"])
	h.render_priority = -1
	_sumar(m, m.shader, ["SIN_CASCADA"])
	return h

## Suelo hecho con CaudalTerrain. Los bloques secos y los lejanos usan versiones livianas.
func sumar_suelo(t: CaudalTerrain, m: ShaderMaterial) -> void:
	t.set_dry_material(_sumar(m.duplicate(), m.shader, ["SECO"]))
	t.set_far_material(_sumar(m.duplicate(), m.shader, ["SECO", "LEJOS"]))
	_sumar(m, m.shader, [])
	t.set_material(m)

## Piedras, barcos u otro suelo: su shader tiene que incluir fondo.gdshaderinc.
func sumar_fondo(m: ShaderMaterial) -> void:
	_sumar(m, m.shader, [])

func quitar(m: ShaderMaterial) -> void:
	_mats = _mats.filter(func(d): return d.m != m)

## Cambia un parámetro en todos los materiales que maneja la vista.
func ajustar(nombre: String, valor: Variant) -> void:
	for d in _mats:
		d.m.set_shader_parameter(nombre, valor)

func _sumar(m: ShaderMaterial, base: Shader, extra: Array) -> ShaderMaterial:
	_mats.append({"m": m, "base": base, "extra": extra})
	m.set_shader_parameter("caudal_nivel", agua.level_texture())
	m.set_shader_parameter("caudal_onda", agua.ripple_texture())
	m.set_shader_parameter("caudal_luz", _luz)
	m.set_shader_parameter("caudal_trama", _trama)
	m.set_shader_parameter("espejo", _vp.get_texture())
	m.set_shader_parameter("caudal_suelo", agua.ground_texture())
	_aplicar()
	return m

## El nodo y sus hijos se ven también en el reflejo.
func reflejar(n: Node, solo_reflejo := false) -> void:
	if n is VisualInstance3D:
		n.layers = CAPA_ESPEJO if solo_reflejo else (n.layers | CAPA_ESPEJO)
	for h in n.get_children():
		reflejar(h, solo_reflejo)

func _aplicar() -> void:
	if not agua:
		return
	var claves := []
	for c in CAPAS:
		if capas[c] and CAPAS[c] != "":
			claves.append(CAPAS[c])
	var k := ",".join(claves)
	for d in _mats:
		var id := "%d|%s|%s" % [d.base.get_instance_id(), ",".join(d.extra), k]
		if not _variantes.has(id):
			var s := Shader.new()
			var texto: String = d.base.code
			var corte := texto.find(";", texto.find("shader_type")) + 1
			var def := "\n"
			for q in d.extra + claves:
				def += "#define %s\n" % q
			s.code = texto.substr(0, corte) + def + texto.substr(corte)
			_variantes[id] = s
		if d.m.shader != _variantes[id]:
			d.m.shader = _variantes[id]
	agua.water_map = capas.reflejos or capas.fondo or capas.refraccion or capas.borde
	agua.ripples = capas.ondas
	agua.spray_layers = 1 | CAPA_ESPEJO
	agua.spray = _p.gotas if capas.gotas else 0.0
	if agua.terrain:
		agua.terrain.mirror_layers = CAPA_ESPEJO if capas.reflejos else 0
	_cuadro = 0

func _process(dt: float) -> void:
	if not agua or not camara:
		return
	var z := agua.ripple_area()
	var lado: float = agua.level_texture().get_width() * 2.0 * celda if agua.level_texture() else 0.0
	for d in _mats:
		var m: ShaderMaterial = d.m
		m.set_shader_parameter("caudal_zona", z if z.z > 0.0 else Vector4(0, 0, 1, 0))
		m.set_shader_parameter("caudal_lado", lado if agua.water_map else 0.0)
		m.set_shader_parameter("caudal_mar", nivel_mar)
	_gotas.set_shader_parameter("bruma", bruma)
	if capas.reflejos:
		_espejo(dt)

## Lado de una celda de la simulación, en metros.
var celda := 0.5
var bruma := 0.0022

func _espejo(dt: float) -> void:
	var n := agua.reflection_level()
	if n < -1.0e5 or (nivel_mar > -1.0e5 and absf(n - nivel_mar) < 1.0):
		n = nivel_mar if nivel_mar > -1.0e5 else n
	# Al pasar de una laguna a otra el reflejo se apaga y vuelve; nunca salta.
	var otro := absf(n - _nivel) > 0.8
	if otro and _fuerza <= 0.02:
		_nivel = n
		otro = false
		_cuadro = 0
	elif not otro:
		_nivel = n
	var hay := n > -1.0e5 and not otro and camara.global_position.y > _nivel + 0.02
	_fuerza = move_toward(_fuerza, 1.0 if hay else 0.0, dt * 6.0)
	if hay and _nivel > -1.0e5:
		_dibujar_espejo()
	var q: Array[Vector4] = cosas.slice(0, 4)
	while q.size() < 4:
		q.append(Vector4.ZERO)
	for d in _mats:
		d.m.set_shader_parameter("espejo_cosas", q)
		d.m.set_shader_parameter("espejo_fuerza", _fuerza)

func _dibujar_espejo() -> void:
	# Con la cámara quieta y nada en movimiento alcanza el reflejo del cuadro anterior.
	var g := camara.global_transform
	var igual := g.is_equal_approx(_antes) and absf(_nivel - _nivel_antes) < 0.004 and not agitado
	_quietos = _quietos + 1 if igual else 0
	if _quietos > 2 and _quietos % 8 != 0:
		return
	_antes = g
	_nivel_antes = _nivel
	var t := Vector2(lienzo.vista3d.size) if lienzo else Vector2(get_viewport().get_texture().get_size()) * get_viewport().scaling_3d_scale
	var asp := t.x / t.y
	# Cámara espejada contra el plano del agua.
	var o := g.origin
	o.y = 2.0 * _nivel - o.y
	var f := -g.basis.z
	f.y = -f.y
	var u := g.basis.y
	u = Vector3(-u.x, u.y, -u.z)
	if absf(f.dot(u)) > 0.95:
		u = Vector3(-f.z, 0.0, f.x)
	_ojo.global_transform = Transform3D(Basis.looking_at(f, u), o)
	var cerca := 0.3
	var inv := Projection(_ojo.global_transform.affine_inverse())
	# Un poco más abierta que la del juego: las olas miran hacia los costados.
	var h := 2.0 * cerca * tan(deg_to_rad(minf(camara.fov + 10.0, 140.0) * 0.5))
	var w := h * asp
	var todo := Projection.create_perspective(camara.fov + 10.0, asp, cerca, 1000.0) * inv
	var r := Rect2(0, 0, 1, 1)
	if nivel_mar < -1.0e5 or absf(_nivel - nivel_mar) > 1.0:
		# Solo el rectángulo donde hay agua: los mismos puntos rinden más.
		r = agua.reflection_rect(todo, _nivel)
		if not r.has_area():
			return
		r = r.grow_individual(0.05, 0.10, 0.05, 0.10).intersection(Rect2(0, 0, 1, 1))
	# Todo lo que está sobre el agua cae arriba de su horizonte: la otra parte no se dibuja.
	var piso := 1.0
	for x in [-0.9, 0.9]:
		var d := Vector3(f.x, 0.0, f.z).normalized().rotated(Vector3.UP, x) * 5000.0
		var q: Vector4 = todo * Vector4(o.x + d.x, _nivel, o.z + d.z, 1.0)
		piso = minf(piso, 0.46 + 0.5 * q.y / q.w if q.w > 0.0 else 0.0)
	piso = clampf(piso, 0.0, 0.9)
	if piso > r.position.y:
		r = Rect2(r.position.x, piso, r.size.x, maxf(r.end.y - piso, 0.08))
	# El viewport es más bajo cuando alcanza; cambia de a escalones para no rearmarlo seguido.
	var lado: float = maxf(r.size.x, 0.15)
	var parte := 1.0
	for p in [0.4, 0.5, 0.6, 0.7, 0.85]:
		if r.size.y <= p * lado * (1.0 if p >= _parte else 0.92):
			parte = p
			break
	_parte = parte
	lado = maxf(lado, r.size.y / parte)
	var tam := Vector2i(int(roundf(t.x * calidad / 8.0)) * 8, int(roundf(t.y * calidad * parte / 8.0)) * 8)
	if _vp.size != tam:
		_vp.size = tam
	var alto := lado * parte
	var c := r.get_center()
	c = c.clamp(Vector2(lado, alto) * 0.5, Vector2.ONE - Vector2(lado, alto) * 0.5)
	_ojo.set_frustum(h * alto, Vector2((c.x - 0.5) * w, (c.y - 0.5) * h), cerca, camara.far)
	_vp.render_target_update_mode = SubViewport.UPDATE_ONCE
	var vp := _ojo.get_camera_projection() * inv
	for d in _mats:
		d.m.set_shader_parameter("espejo_vp", vp)
		d.m.set_shader_parameter("espejo_nivel", _nivel + 0.02)

# --- Medición ---------------------------------------------------------------

## Lista de estados para medir: "todas", "1.0" y cada capa sola apagada ("-capa").
func lista_medicion(que: String) -> Array:
	if que != "" and que != "todas":
		return Array(que.split(","))
	var l := ["todas", "1.0"]
	for c in CAPAS:
		l.append("-" + c)
	return l

func medir(que: String) -> void:
	for c in CAPAS:
		capas[c] = que != "1.0"
	if que.begins_with("-"):
		capas[que.substr(1)] = false
	elif que.begins_with("+"):
		for c in CAPAS:
			capas[c] = c == que.substr(1)
	_aplicar()
