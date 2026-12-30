extends Node
## Gira la cámara para que el reflejo cambie de tamaño y mira que nunca quede negro.
func _ready() -> void:
	var v: Node = load("res://demo/valle.tscn").instantiate()
	add_child(v)
	while not v.listo:
		await get_tree().process_frame
	v.ui.oculto = true
	v.agua.load_state(FileAccess.get_file_as_bytes("res://demo/lleno.agua").decompress(16000000, FileAccess.COMPRESSION_ZSTD))
	v.poner_mar(true)
	for i in 40:
		v.toma_ojo = Vector3(225, 8, 246)
		v.toma_mira = Vector3(200, 8, 212)
		await get_tree().process_frame
	var tams := {}
	var antes := Vector2i.ZERO
	var cambios := 0
	var peor := 0.0
	var luces := []
	for i in 160:
		v.toma_ojo = Vector3(225, 8 + 9.0 * absf(sin(i * 0.05)), 246)
		v.toma_mira = v.toma_ojo + Vector3(-25, -22.0 * absf(sin(i * 0.11)), -34)
		await RenderingServer.frame_post_draw
		var img: Image = v.vista._vp.get_texture().get_image()
		if img.get_size() != antes:
			cambios += 1
			antes = img.get_size()
			tams[antes] = true
		# En la pantalla: un cuadro que se oscurece y vuelve es un parpadeo.
		var pant: Image = v.lienzo.vista3d.get_texture().get_image()
		pant.resize(32, 16, Image.INTERPOLATE_BILINEAR)
		var luz := 0.0
		for q in 320:
			luz += pant.get_pixel(q % 32, 6 + q / 32).get_luminance() / 320.0
		luces.append(luz)
		if luces.size() > 2:
			var salto: float = minf(luces[-1], luces[-3]) - luces[-2]
			if salto > 0.03:
				print("parpadeo en ", i - 1, ": ", luces.slice(-3), " ", antes)
			peor = maxf(peor, salto)
	print("RESULTADO ", "BIEN" if cambios > 3 and peor < 0.03 else "MAL", ": ", cambios, " cambios de tamaño, peor salto de luz ", peor, " ", tams.keys())
	get_tree().quit()
