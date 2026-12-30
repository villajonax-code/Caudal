extends Node
## Dedos simulados: slider, botón, toque, giro y pellizco. Imprime BIEN o MAL.
var v: Node
var mal := 0
var cambios := 0
func _ready() -> void:
	v = load("res://demo/valle.tscn").instantiate()
	add_child(v)
	while not v.listo:
		await get_tree().process_frame
	await cuadros(5)
	v.agua.ground_changed.connect(func(_r): cambios += 1)
	for i in v.ui.sliders.size():
		var r: Rect2 = v.ui._rect_slider(i)
		var g: float = v.giro
		var y := r.end.y - 14
		dedo(0, Vector2(r.position.x + 40, y), true)
		mueve(0, Vector2(r.position.x + 40, y), Vector2(r.end.x - 60, y + 90))
		dedo(0, Vector2(r.end.x - 60, y + 90), false)
		await cuadros(2)
		ver("slider " + v.ui.sliders[i].txt, v.ui.sliders[i].v > 0.8 and v.giro == g)
	ver("el caudal llega al agua", v.agua.flow > 48.0)
	ver("la corriente llega al agua", v.agua.current > 0.8)
	var c: Vector2 = v.ui.size * Vector2(0.35, 0.55)
	dedo(0, c, true)
	dedo(0, c, false)
	await cuadros(30)
	ver("toque abre un manantial", v.agua.stats().springs == 1)
	var g0: float = v.giro
	dedo(0, c, true)
	mueve(0, c, c + Vector2(120, 0))
	dedo(0, c + Vector2(120, 0), false)
	ver("un dedo gira", absf(v.giro - g0) > 0.1)
	var l0: float = v.lejos
	dedo(0, c, true)
	dedo(1, c + Vector2(100, 0), true)
	mueve(1, c + Vector2(100, 0), c + Vector2(300, 0))
	dedo(1, c + Vector2(300, 0), false)
	dedo(0, c, false)
	ver("pellizco acerca", v.lejos < l0 * 0.5)
	await cuadros(10)
	ver("arrastrar no abre manantiales", v.agua.stats().springs == 1)
	# Herramientas
	uso(1)
	toque(c)
	await cuadros(90)
	ver("la bomba cambia el suelo", cambios > 0)
	uso(2)
	toque(c + Vector2(60, 40))
	await cuadros(90)
	ver("la piedra queda en el valle", v._caidas.size() == 1)
	uso(3)
	var f0: float = v.giro
	var h: Vector3 = v.agua.raycast(v.cam.project_ray_origin(c), v.cam.project_ray_normal(c))
	var y0: float = v.agua.ground_height(h.x, h.z)
	v.agua.restore_ground(v._filas_piedras)
	await cuadros(20)
	var orig: float = v.agua.ground_height(h.x, h.z)
	v.tirar_piedra(h + Vector3(30, 0, 0))
	y0 = orig
	dedo(0, c, true)
	for i in 30:
		mueve(0, c, c + Vector2(4, 0))
		await cuadros(1)
	dedo(0, c, false)
	await cuadros(10)
	ver("cavar baja el suelo y no gira la cámara", v.agua.ground_height(h.x, h.z) < y0 - 0.5 and v.giro == f0)
	uso(5)
	toque(c)
	await cuadros(10)
	ver("en seco no deja poner un barco", v._barcos.is_empty() and v.ui._aviso != "")
	boton("mar")
	v.agua.speed = 8.0
	while v.agua.stats().sim_time < 40.0:
		await get_tree().process_frame
	v.agua.speed = 1.0
	v.poner_barco(Vector3(228, 6, 226))
	await cuadros(30)
	var id: int = v.barco_activo
	var b0: Vector3 = v._barcos[id].nodo.position
	var m: Vector2 = v.ui._centro_mando()
	dedo(0, m, true)
	mueve(0, m, m + Vector2(0, -60))
	await cuadros(60)
	ver("la palanca mueve el barco", v._barcos[id].nodo.position.distance_to(b0) > 2.0 and v.mando.y > 0.9)
	dedo(0, m, false)
	ver("soltar la palanca lo suelta", v.mando == Vector2.ZERO)
	boton("suelo")
	await cuadros(30)
	ver("rehacer el suelo lo deja como estaba", absf(v.agua.ground_height(h.x, h.z) - orig) < 0.01 and v._caidas.is_empty())
	boton("mar")
	ver("el mar se puede sacar", not v.agua.sea)
	uso(0)
	v.agua.sea = false
	for i in v.ui.botones.size():
		if v.ui.botones[i].id == "vaciar":
			var p: Vector2 = v.ui._rect_boton(i).get_center()
			dedo(0, p, true)
			dedo(0, p, false)
	await cuadros(40)
	ver("vaciar deja todo seco", v.agua.stats().springs == 0 and v.agua.stats().volume < 5.0)
	boton("capas")
	await cuadros(2)
	toque(v.ui._rect_capa(0).get_center())
	ver("la primera capa se apaga", not v.vista.capas.reflejos)
	toque(v.ui._rect_capa(0).get_center())
	ver("y se vuelve a prender", v.vista.capas.reflejos)
	boton("capas")
	var antes := [Vector2(v.foco.x, v.foco.z), v.lejos, v.lienzo.escala, v.vista.capas.reflejos, v.agua.flow]
	boton("medir")
	ver("Medir FPS arranca", v.ui._medir_hasta > 0.0)
	while v.ui._medir_hasta > 0.0 or not v.ui._antes_cam.is_empty():
		await get_tree().process_frame
	ver("mide los cinco tramos", v.ui._tramos.size() == 5 and v.ui._informe.contains("sin reflejos"))
	await cuadros(10)
	# La altura del foco va sola detrás del suelo: no se compara.
	ver("al terminar deja todo como estaba", antes == [Vector2(v.foco.x, v.foco.z), v.lejos, v.lienzo.escala, v.vista.capas.reflejos, v.agua.flow] and v.agua.stats().volume < 5.0)
	print("RESULTADO ", "BIEN" if mal == 0 else "MAL %d" % mal)
	get_tree().quit()
func ver(que: String, ok: bool) -> void:
	print("  ", "bien" if ok else "MAL", ": ", que)
	mal += 0 if ok else 1
func uso(i: int) -> void:
	toque(v.ui._rect_uso(i).get_center())
	ver("elige " + v.ui.usos[i], v.usa == i)
func toque(p: Vector2) -> void:
	dedo(0, p, true)
	dedo(0, p, false)
func boton(id: String) -> void:
	for i in v.ui.botones.size():
		if v.ui.botones[i].id == id:
			toque(v.ui._rect_boton(i).get_center())
func cuadros(n: int) -> void:
	for i in n:
		await get_tree().process_frame
func dedo(id: int, p: Vector2, baja: bool) -> void:
	var e := InputEventScreenTouch.new()
	e.index = id
	e.position = p
	e.pressed = baja
	v._input(e)
func mueve(id: int, a: Vector2, b: Vector2) -> void:
	for k in 10:
		var e := InputEventScreenDrag.new()
		e.index = id
		e.position = a.lerp(b, (k + 1) / 10.0)
		e.relative = (b - a) / 10.0
		v._input(e)
