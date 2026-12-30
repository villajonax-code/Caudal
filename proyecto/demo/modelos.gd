class_name CaudalModelos
## Piedras y árboles de la prueba, armados por código.

static func _ico(sub: int) -> Array:
	var t := (1.0 + sqrt(5.0)) / 2.0
	var v: Array[Vector3] = []
	for p in [[-1, t, 0], [1, t, 0], [-1, -t, 0], [1, -t, 0], [0, -1, t], [0, 1, t], [0, -1, -t], [0, 1, -t], [t, 0, -1], [t, 0, 1], [-t, 0, -1], [-t, 0, 1]]:
		v.append(Vector3(p[0], p[1], p[2]).normalized())
	var f := [0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8, 3, 9, 4, 3, 4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1]
	for s in sub:
		var mid := {}
		var g := []
		var m := func(a: int, b: int) -> int:
			var k := Vector2i(mini(a, b), maxi(a, b))
			if not mid.has(k):
				v.append(((v[a] + v[b]) * 0.5).normalized())
				mid[k] = v.size() - 1
			return mid[k]
		for i in range(0, f.size(), 3):
			var a: int = m.call(f[i], f[i + 1])
			var b: int = m.call(f[i + 1], f[i + 2])
			var c: int = m.call(f[i + 2], f[i])
			g.append_array([f[i], a, c, f[i + 1], b, a, f[i + 2], c, b, a, b, c])
		f = g
	return [v, f]

static func _hacer(v: PackedVector3Array, n: PackedVector3Array, c: PackedColorArray, i: PackedInt32Array) -> ArrayMesh:
	var a := []
	a.resize(Mesh.ARRAY_MAX)
	a[Mesh.ARRAY_VERTEX] = v
	a[Mesh.ARRAY_NORMAL] = n
	a[Mesh.ARRAY_COLOR] = c
	a[Mesh.ARRAY_INDEX] = i
	var m := ArrayMesh.new()
	m.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a)
	return m

static func piedra(semilla: int, sub: int) -> ArrayMesh:
	var r := FastNoiseLite.new()
	r.seed = semilla
	r.frequency = 0.7
	var ico := _ico(sub)
	var pts := PackedVector3Array()
	# Planos de corte: caras grandes, como piedra partida.
	var rng := RandomNumberGenerator.new()
	rng.seed = semilla * 91 + 7
	var cortes := []
	for k in 9:
		cortes.append([Vector3(rng.randf_range(-1, 1), rng.randf_range(-0.6, 1), rng.randf_range(-1, 1)).normalized(), rng.randf_range(0.72, 0.92)])
	for p: Vector3 in ico[0]:
		var q := p * (1.0 + r.get_noise_3dv(p) * 0.22)
		for k in cortes:
			var e: float = q.dot(k[0]) - k[1]
			if e > 0.0:
				q -= k[0] * e * 0.9
		pts.append(q)
	return _suave(pts, ico[1], func(n: Vector3, _p: Vector3) -> Color:
		return Color(0.42, 0.33, 0.43).lerp(Color(0.70, 0.56, 0.60), smoothstep(-0.2, 0.9, n.y)))

static func _suave(pts: PackedVector3Array, f: Array, color: Callable) -> ArrayMesh:
	var n := PackedVector3Array()
	n.resize(pts.size())
	var ix := PackedInt32Array()
	for i in range(0, f.size(), 3):
		var a: int = f[i]
		var b: int = f[i + 1]
		var c: int = f[i + 2]
		var nn := (pts[b] - pts[a]).cross(pts[c] - pts[a])
		n[a] += nn
		n[b] += nn
		n[c] += nn
		ix.append_array([a, c, b])
	var col := PackedColorArray()
	for i in pts.size():
		n[i] = n[i].normalized()
		col.append(color.call(n[i], pts[i]))
	return _hacer(pts, n, col, ix)

## nivel 0 = cerca, 1 = medio, 2 = lejos
static func arbol(pino: bool, nivel: int) -> ArrayMesh:
	var lejos := nivel == 2
	var v := PackedVector3Array()
	var n := PackedVector3Array()
	var c := PackedColorArray()
	var ix := PackedInt32Array()
	var tronco := func(alto: float, r0: float, lados: int) -> void:
		var b := v.size()
		for k in lados + 1:
			var a := TAU * k / lados
			var d := Vector3(cos(a), 0, sin(a))
			v.append(d * r0 + Vector3(0, -0.5, 0))
			v.append(d * r0 * 0.55 + Vector3(0, alto, 0))
			n.append(d)
			n.append(d)
			c.append(Color(0.34, 0.20, 0.24))
			c.append(Color(0.42, 0.26, 0.26))
		for k in lados:
			var q := b + k * 2
			ix.append_array([q, q + 1, q + 2, q + 2, q + 1, q + 3])
	if pino:
		tronco.call(1.6, 0.33 if lejos else 0.22, 3 if lejos else 5) # de lejos, más grueso: así no se pierde en el reflejo
		var pisos := 3 if lejos else (4 if nivel == 1 else 5)
		var lados := 5 if lejos else (6 if nivel == 1 else 9)
		for p in pisos:
			var t := float(p) / pisos
			var y0 := lerpf(1.1, 5.6, t)
			var r := lerpf(1.75, 0.55, t)
			var alto := lerpf(2.3, 1.5, t)
			var b := v.size()
			v.append(Vector3(0, y0 + alto, 0))
			n.append(Vector3.UP)
			c.append(Color(0.36, 0.56, 0.30))
			for k in lados + 1:
				var a := TAU * k / lados + p * 0.7
				var rr := r * (1.0 + 0.13 * sin(k * 2.4 + p))
				v.append(Vector3(cos(a) * rr, y0 - 0.12 * float(k % 2), sin(a) * rr))
				n.append(Vector3(cos(a), 0.55, sin(a)).normalized())
				c.append(Color(0.12, 0.31, 0.27))
			for k in lados:
				ix.append_array([b, b + 1 + k, b + 2 + k])
		return _hacer(v, n, c, ix)
	tronco.call(2.6, 0.42 if lejos else 0.26, 3 if lejos else 6)
	var ico := _ico(0 if lejos else 2 - nivel)
	var ruido := FastNoiseLite.new()
	ruido.seed = 5
	ruido.frequency = 1.1
	var bolas := [[Vector3(0, 4.3, 0), 1.75], [Vector3(1.15, 3.5, 0.4), 1.2], [Vector3(-1.0, 3.6, 0.6), 1.25], [Vector3(-0.1, 3.4, -1.1), 1.2]]
	if lejos:
		bolas = [[Vector3(0, 4.1, 0), 2.1]]
	for b in bolas:
		var o := v.size()
		for p: Vector3 in ico[0]:
			var q: Vector3 = p * float(b[1])
			q.y *= 0.86
			q *= 1.0 + ruido.get_noise_3dv(p * 1.6 + b[0]) * 0.34
			q += b[0]
			v.append(q)
			var nn := (p * 0.7 + (q - Vector3(0, 3.4, 0)).normalized() * 0.5).normalized()
			n.append(nn)
			c.append(Color(0.24, 0.40, 0.16).lerp(Color(0.66, 0.72, 0.22), smoothstep(-0.5, 0.95, nn.y + ruido.get_noise_3dv(q * 1.5) * 0.7)))
		for i in range(0, ico[1].size(), 3):
			ix.append_array([o + ico[1][i], o + ico[1][i + 2], o + ico[1][i + 1]])
	return _hacer(v, n, c, ix)

static func _plana(tris: Array) -> ArrayMesh:
	# Caras planas: [a, b, c, color] por triángulo.
	var v := PackedVector3Array()
	var n := PackedVector3Array()
	var c := PackedColorArray()
	var ix := PackedInt32Array()
	for t in tris:
		var nn: Vector3 = (t[2] - t[0]).cross(t[1] - t[0]).normalized()
		for q in 3:
			ix.append(v.size())
			v.append(t[q])
			n.append(nn)
			c.append(t[3])
	return _hacer(v, n, c, ix)

static func _cuadro(o: Array, a: Vector3, b: Vector3, c: Vector3, d: Vector3, col: Color) -> void:
	o.append([a, b, c, col])
	o.append([a, c, d, col])

static func _caja(o: Array, m: Vector3, t: Vector3, col: Color, techo := Color(0, 0, 0, 0), afina := 1.0) -> void:
	var h := t * 0.5
	var p := []
	for y in [-1.0, 1.0]:
		var k := afina if y > 0.0 else 1.0
		for q in [Vector2(-1, -1), Vector2(1, -1), Vector2(1, 1), Vector2(-1, 1)]:
			p.append(m + Vector3(q.x * h.x * k, y * h.y, q.y * h.z * k))
	for i in 4:
		var j := (i + 1) % 4
		_cuadro(o, p[i], p[i + 4], p[j + 4], p[j], col)
	_cuadro(o, p[4], p[7], p[6], p[5], techo if techo.a > 0.0 else col)

static var _malla_barco: ArrayMesh

## Lancha de madera de 5,2 m, proa hacia +Z. El origen está en la línea de flotación.
static func barco(mat: Material) -> MeshInstance3D:
	if not _malla_barco:
		var o := []
		var sec := 11
		var filas := []
		for i in sec + 1:
			var f := float(i) / sec
			var z := lerpf(-2.6, 2.75, f)
			# Manga: espejo recto en la popa, proa afilada.
			var w := 1.02 * (0.86 + 0.14 * sin(minf(f, 0.5) * PI)) * pow(maxf(1.0 - pow(f, 3.6), 0.0), 0.75)
			var borda := 0.52 + 0.42 * f * f
			var quilla := -0.44 + 0.44 * pow(f, 5.0)
			filas.append([Vector3(maxf(w, 0.02), borda, z), Vector3(maxf(w * 0.94, 0.015), borda - 0.17, z), Vector3(w * 0.74, lerpf(-0.20, 0.25, pow(f, 3.0)), z), Vector3(0, quilla, z)])
		var tabla := Color(0.62, 0.38, 0.28)
		var faja := Color(0.86, 0.30, 0.26)
		var fondo := Color(0.30, 0.20, 0.26)
		for i in sec:
			for lado in [1.0, -1.0]:
				var e := Vector3(lado, 1, 1)
				for k in 3:
					var a: Vector3 = filas[i][k] * e
					var b: Vector3 = filas[i + 1][k] * e
					var c: Vector3 = filas[i + 1][k + 1] * e
					var d: Vector3 = filas[i][k + 1] * e
					var col: Color = [faja, tabla if i % 2 == 0 else tabla * 0.93, fondo][k]
					if lado > 0.0:
						_cuadro(o, a, d, c, b, col)
					else:
						_cuadro(o, a, b, c, d, col)
				# Cubierta, un poco hundida respecto de la borda.
				var y0 := 0.30 + 0.30 * pow(float(i) / sec, 2.0)
				var y1 := 0.30 + 0.30 * pow(float(i + 1) / sec, 2.0)
				var p0: Vector3 = filas[i][1] * e
				var p1: Vector3 = filas[i + 1][1] * e
				var a := Vector3(p0.x, y0, p0.z)
				var b := Vector3(p1.x, y1, p1.z)
				var c := Vector3(0, y1, p1.z)
				var d := Vector3(0, y0, p0.z)
				var col := Color(0.82, 0.62, 0.42) if i % 2 == 0 else Color(0.76, 0.56, 0.38)
				if lado > 0.0:
					_cuadro(o, a, b, c, d, col)
				else:
					_cuadro(o, a, d, c, b, col)
				# Cara interna de la borda.
				var q0: Vector3 = filas[i][0] * e
				var q1: Vector3 = filas[i + 1][0] * e
				if lado > 0.0:
					_cuadro(o, a, q0, q1, b, tabla * 0.8)
				else:
					_cuadro(o, a, b, q1, q0, tabla * 0.8)
		var s: Array = filas[0]
		var m := Vector3(-1, 1, 1)
		_cuadro(o, s[0], s[0] * m, s[1] * m, s[1], faja)
		_cuadro(o, s[1], s[1] * m, s[2] * m, s[2], tabla * 0.9)
		o.append([s[2], s[2] * m, s[3], fondo])
		# Cabina, techo, chimenea, motor y farol.
		_caja(o, Vector3(0, 0.82, 0.35), Vector3(1.05, 1.0, 1.25), Color(0.94, 0.88, 0.80), Color(0, 0, 0, 0), 0.92)
		_caja(o, Vector3(0, 0.98, 0.99), Vector3(0.78, 0.36, 0.04), Color(0.20, 0.42, 0.55))
		_caja(o, Vector3(0.50, 0.98, 0.35), Vector3(0.04, 0.34, 0.66), Color(0.20, 0.42, 0.55))
		_caja(o, Vector3(-0.50, 0.98, 0.35), Vector3(0.04, 0.34, 0.66), Color(0.20, 0.42, 0.55))
		_caja(o, Vector3(0, 1.38, 0.35), Vector3(1.26, 0.12, 1.50), faja, faja * 1.1, 0.9)
		_caja(o, Vector3(0.22, 1.66, 0.05), Vector3(0.20, 0.50, 0.20), Color(0.25, 0.22, 0.28), Color(0.15, 0.13, 0.17), 0.85)
		_caja(o, Vector3(0, 0.55, -2.62), Vector3(0.36, 0.62, 0.34), Color(0.25, 0.22, 0.28), Color(0.95, 0.72, 0.25), 0.85)
		_caja(o, Vector3(-0.42, 0.50, -1.45), Vector3(0.52, 0.40, 0.52), Color(0.70, 0.48, 0.30), Color(0.80, 0.58, 0.38))
		_caja(o, Vector3(0.45, 0.46, -1.10), Vector3(0.42, 0.32, 0.42), Color(0.60, 0.40, 0.26), Color(0.72, 0.50, 0.32))
		_caja(o, Vector3(0, 1.86, 0.62), Vector3(0.07, 0.86, 0.07), Color(0.40, 0.28, 0.26))
		_caja(o, Vector3(0, 2.18, 0.42), Vector3(0.03, 0.22, 0.40), Color(0.98, 0.80, 0.35))
		_malla_barco = _plana(o)
	var n := MeshInstance3D.new()
	n.mesh = _malla_barco
	n.material_override = mat
	n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	n.set_instance_shader_parameter("sola", 2.0)
	return n

static func bomba() -> ArrayMesh:
	var o := []
	var ico := _ico(1)
	for i in range(0, ico[1].size(), 3):
		var a: Vector3 = ico[0][ico[1][i]]
		var b: Vector3 = ico[0][ico[1][i + 1]]
		var c: Vector3 = ico[0][ico[1][i + 2]]
		var banda := absf((a.y + b.y + c.y) / 3.0) < 0.30
		o.append([a, c, b, Color(0.95, 0.40, 0.25) if banda else Color(0.20, 0.17, 0.25)])
	_caja(o, Vector3(0, 1.08, 0), Vector3(0.42, 0.30, 0.42), Color(0.45, 0.40, 0.45))
	_caja(o, Vector3(0, 1.42, 0), Vector3(0.12, 0.45, 0.12), Color(1.0, 0.80, 0.35))
	return _plana(o)
