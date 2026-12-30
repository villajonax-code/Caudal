class_name CaudalCielo
extends MeshInstance3D
## Cúpula del cielo. El degradado y las nubes se hornean una vez al arrancar: por
## cuadro cuesta una lectura de textura en lugar de seis.

func armar(trama: ImageTexture, radio := 900.0) -> void:
	mesh = _cupula(radio, _sierras(trama.get_image()))
	cast_shadow = SHADOW_CASTING_SETTING_OFF
	var vp := SubViewport.new()
	vp.size = Vector2i(2048, 512)
	vp.disable_3d = true
	vp.render_target_update_mode = SubViewport.UPDATE_ONCE
	var r := ColorRect.new()
	r.size = Vector2(2048, 512)
	var h := ShaderMaterial.new()
	h.shader = load("res://demo/cielo_horno.gdshader")
	h.set_shader_parameter("trama", trama)
	r.material = h
	vp.add_child(r)
	add_child(vp)
	var m := ShaderMaterial.new()
	m.shader = load("res://demo/cielo.gdshader")
	m.render_priority = -100
	m.set_shader_parameter("horneado", vp.get_texture())
	material_override = m
	await RenderingServer.frame_post_draw
	await RenderingServer.frame_post_draw
	m.set_shader_parameter("horneado", ImageTexture.create_from_image(vp.get_texture().get_image()))
	vp.queue_free()

## Alto de las dos sierras por rumbo, como seno de la elevación.
static func _sierras(im: Image) -> PackedVector2Array:
	im.decompress()
	var n := im.get_width()
	var g := func(u: float, v: float) -> float:
		var x := fposmod(u, 1.0) * n - 0.5
		var y := fposmod(v, 1.0) * n - 0.5
		var i := floori(x)
		var j := floori(y)
		var p := func(a: int, b: int) -> float: return im.get_pixel(posmod(a, n), posmod(b, n)).g
		return lerpf(lerpf(p.call(i, j), p.call(i + 1, j), x - i), lerpf(p.call(i, j + 1), p.call(i + 1, j + 1), x - i), y - j)
	var o := PackedVector2Array()
	for k in PASOS + 1:
		var a := float(k % PASOS) / PASOS
		if a > 0.5:
			a -= 1.0
		o.append(Vector2(g.call(a * 2.0, 0.13) * 0.17 + g.call(a * 9.0, 0.4) * 0.03 - 0.03,
			g.call(a * 3.0 + 0.3, 0.57) * 0.12 + g.call(a * 13.0, 0.8) * 0.02 - 0.045))
	return o

const PASOS := 320

static func _cupula(radio: float, sierras: PackedVector2Array) -> ArrayMesh:
	var v := PackedVector3Array()
	var uv := PackedVector2Array()
	var uv2 := PackedVector2Array()
	var ix := PackedInt32Array()
	var punto := func(u: float, y: float, cual: float, tapa: float) -> void:
		var f := asin(y)
		v.append(Vector3(cos(TAU * u) * cos(f), y, sin(TAU * u) * cos(f)) * radio)
		uv.append(Vector2(u, clampf(1.0 - f / (PI * 0.5), 0.002, 0.998)))
		uv2.append(Vector2(cual, tapa))
	var tira := func(fila: int, k: int, ancho: int) -> void:
		if fila > 0 and k > 0:
			var q := v.size() - 1
			ix.append_array([q, q - 1, q - ancho, q - 1, q - ancho - 1, q - ancho])
	var filas := [-0.35, -0.11, 0.0, 0.019, 0.12, 0.26, 0.42, 0.62, 0.86, 1.12, 1.36, PI * 0.5]
	for f in filas.size():
		for k in 37:
			punto.call(k / 36.0, sin(filas[f]), 0.0, 0.0)
			tira.call(f, k, 37)
	# Cada sierra va de abajo del horizonte a su filo, y se desvanece en un quinto de grado.
	for s in 2:
		var tapa: float = [0.75, 0.8][s]
		var fino: float = [0.0019, 0.0004][s] # la cercana tapa a la otra: con el borde ancho haría un halo
		for f in 5:
			for k in PASOS + 1:
				var h := sierras[k][s]
				var y: float = [-0.11, 0.0, 0.019, h - fino, h + fino][f]
				punto.call(float(k) / PASOS, minf(y, h + (fino if f == 4 else -fino)), s + 1.0, 0.0 if f == 4 else tapa)
				tira.call(f, k, PASOS + 1)
	var a := []
	a.resize(Mesh.ARRAY_MAX)
	a[Mesh.ARRAY_VERTEX] = v
	a[Mesh.ARRAY_TEX_UV] = uv
	a[Mesh.ARRAY_TEX_UV2] = uv2
	a[Mesh.ARRAY_INDEX] = ix
	var m := ArrayMesh.new()
	m.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a)
	return m
