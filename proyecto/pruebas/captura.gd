extends Node
## Captura sin mirar: abre el valle, pone manantiales, adelanta y guarda PNG.
## godot --path . pruebas/captura.tscn -- salida=/tmp/x plan=nombre
var v: Node
var arg := {}
func _ready() -> void:
	for a in OS.get_cmdline_user_args():
		var k := a.split("=")
		arg[k[0]] = k[1] if k.size() > 1 else ""
	v = load("res://demo/valle.tscn").instantiate()
	add_child(v)
	while not v.listo:
		await get_tree().process_frame
	v.ui.oculto = arg.get("ui", "0") == "0"
	v.ui.marcas_visibles = arg.get("ui", "0") == "1"
	v.ui.queue_redraw()
	for q in arg.get("manantial", "36,27").split(";"):
		var c: PackedStringArray = q.split(",")
		v.poner_manantial(Vector3(float(c[0]), v.agua.ground_height(float(c[0]), float(c[1])), float(c[1])))
	for s in v.ui.sliders:
		if arg.has(s.id):
			v.ui.poner(s.id, float(arg[s.id]))
	if arg.has("mar"):
		v.poner_mar(true)
	if arg.has("cargar"):
		v.agua.load_state(FileAccess.get_file_as_bytes(arg.cargar).decompress(16000000, FileAccess.COMPRESSION_ZSTD))
		v.agua.flow = 24.0
	# toma = t_seg:x,z,giro,alza,dist ; ...
	var t0 := 0.0
	if arg.has("capas"):
		v.vista.medir(arg.capas)
	if arg.has("define"):
		for d in v.vista._mats:
			d.extra.append(arg.define)
		v.vista._aplicar()
	if arg.has("calidad"):
		v.vista.calidad = float(arg.calidad)
	var n := 0
	var hechos := []
	for q in arg.get("hace", "").split(";", false): # t:que,x,z
		hechos.append(q.split(":"))
	if hechos.size() > 0:
		_agenda(hechos)
	for q in arg.toma.split(";"):
		var a: PackedStringArray = q.split(":")
		var c := a[1].split(",")
		if c.size() == 6:
			v.toma_ojo = Vector3(float(c[0]), float(c[1]), float(c[2]))
			v.toma_mira = Vector3(float(c[3]), float(c[4]), float(c[5]))
		else:
			v.toma_ojo = Vector3.INF
			v.foco = Vector3(float(c[0]), 0, float(c[1]))
			v.giro = float(c[2])
			v.alza = float(c[3])
			v.lejos = float(c[4])
		await hasta(float(a[0]))
		v.agua.speed = 1.0
		for i in int(arg.get("cuadros", "10")):
			await get_tree().process_frame
		v._f = v.foco
		v._g = v.giro
		v._a = v.alza
		v._l = v.lejos
		for i in 6:
			await get_tree().process_frame
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png("%s_%d.png" % [arg.salida, n])
		var s: Dictionary = v.agua.stats()
		if arg.has("espejo"):
			v.vista._vp.get_texture().get_image().save_png("%s_e%d.png" % [arg.salida, n])
			print("DBG espejo ", v.vista._nivel, " f ", v.vista._fuerza, " tam ", v.vista._vp.size, " ondas ", v.agua.ripple_area(), " gotas ")
		print("DBG ojo ", v.cam.position, " mira ", v._f, " nivel ", v.agua.level_under_camera())
		print("TOMA %d t=%.1f vol=%.0f bloques=%d paso=%.2f malla=%.2f subida=%.2f tris=%d ritmo=%.2f dib=%d prim=%d" % [n, s.sim_time, s.volume, s.active_tiles, s.step_ms, s.mesh_ms, s.upload_ms, s.tris, s.pace, RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME), RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)])
		n += 1
	if arg.has("guardar"):
		var f := FileAccess.open(arg.guardar, FileAccess.WRITE)
		f.store_buffer(v.agua.save_state().compress(FileAccess.COMPRESSION_ZSTD))
		f.close()
	get_tree().quit()

func hasta(t: float) -> void:
	v.agua.speed = 8.0
	while v.agua.stats().sim_time < t:
		await get_tree().process_frame

func _agenda(h: Array) -> void:
	for q in h:
		while v.agua.stats().sim_time < float(q[0]):
			await get_tree().process_frame
		var c: PackedStringArray = q[1].split(",")
		var p := Vector3(float(c[1]), 0, float(c[2]))
		p.y = v.agua.ground_height(p.x, p.z)
		match c[0]:
			"bomba": v.tirar_bomba(p)
			"piedra": v.tirar_piedra(p)
			"flujo": v.agua.flow = float(c[1])
			"barco": v.poner_barco(p)
			"anda": v.mando = Vector2(float(c[1]), float(c[2]))
			"boom": v.agua.explode(p, float(c[3]))
			"cava":
				for i in int(c[3]):
					v.agua.sculpt(p.x, p.z, 4.0, -1.0)
			"alza":
				for i in int(c[3]):
					v.agua.sculpt(p.x, p.z, 4.0, 1.0)
		print("HECHO ", q)
