extends Node
## Cuadros exactos de una acción, con el reloj del juego: godot --fixed-fps 30 ... --
## salida=x cargar=lleno.agua que=bomba,x,z[;barco,x,z] toma=ojo>mira cuadros=5,12,20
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
	v.ui.oculto = true
	v.ui.queue_redraw()
	v.agua.manual = true
	v.poner_manantial(Vector3(36, v.agua.ground_height(36, 27), 27))
	v.ui.marcas_visibles = false
	for m in v.marcas:
		m.visible = false
	v.agua.flow = 24.0
	v.poner_mar(true)
	v.agua.load_state(FileAccess.get_file_as_bytes(arg.cargar).decompress(16000000, FileAccess.COMPRESSION_ZSTD))
	if arg.has("capas"):
		v.vista.medir(arg.capas)
	if arg.has("define"):
		for d in v.vista._mats:
			d.extra.append(arg.define)
		v.vista._aplicar()
	if arg.has("hondo"):
		v.agua.opaque_depth = float(arg.hondo)
	if arg.has("rojo"): # pinta los bloques opacos para ver cuáles son
		for d in v.vista._mats:
			if "AGUA_HONDA" in d.extra:
				for q in ["color_playo", "color_medio", "color_hondo"]:
					d.m.set_shader_parameter(q, Color(1, 0.1, 0.1))
	if arg.has("calidad"):
		v.vista.calidad = float(arg.calidad)
	var c: PackedStringArray = arg.toma.split(",")
	v.toma_ojo = Vector3(float(c[0]), float(c[1]), float(c[2]))
	v.toma_mira = Vector3(float(c[3]), float(c[4]), float(c[5]))
	for i in 12:
		await get_tree().process_frame
	for q in arg.get("que", "").split(";", false):
		var p: PackedStringArray = q.split(",")
		var d := Vector3(float(p[1]), 0, float(p[2]))
		d.y = v.agua.water_height(d.x, d.z)
		match p[0]:
			"bomba": v.agua.throw_bomb(v._nuevo_id(), d + Vector3(0, 7, 0), Vector3(0, -6, 0), float(p[3]) if p.size() > 3 else 1.0)
			"piedra": v.agua.drop_rock(v._nuevo_id(), d + Vector3(0, 6, 0), Vector3.ZERO, 1.2, 0.8)
			"barco":
				v.poner_barco(d)
				v.mando = Vector2(0.0, 1.0)
	var n := 0
	for f in arg.cuadros.split(","):
		while n < int(f):
			n += 1
			await get_tree().process_frame
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png("%s_%03d.png" % [arg.salida, n])
	if arg.has("espejo"):
		v.vista._vp.get_texture().get_image().save_png("%s_esp.png" % arg.salida)
	if arg.has("calidades"):
		# El mismo cuadro, con el tiempo frenado, y solo cambia la calidad del reflejo.
		Engine.time_scale = 0.0
		for q in arg.calidades.split(","):
			v.vista.calidad = float(q)
			for i in 10:
				await get_tree().process_frame
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_png("%s_q%s.png" % [arg.salida, q])
	get_tree().quit()
