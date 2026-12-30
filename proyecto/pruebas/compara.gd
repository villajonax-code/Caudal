extends Node
## Misma toma, misma agua, mismo reloj: para grabar la 1.0 contra la 1.1 con --write-movie.
## Argumento: tomas=0,1,2. Imprime en qué cuadro empieza cada una.
# nombre, ojo al empezar, ojo al terminar, mira al empezar, mira al terminar, segundos
const TOMAS := [
	["Laguna", Vector3(70, 30.6, 86), Vector3(78, 29.7, 83), Vector3(90, 28.0, 76), Vector3(98, 28.0, 71), 5.0],
	["Al ras", Vector3(73, 28.85, 81), Vector3(80, 28.95, 80), Vector3(106, 28.8, 73), Vector3(108, 28.8, 72), 5.0],
	["Rio", Vector3(106, 32.0, 88), Vector3(112, 30.6, 91), Vector3(122, 27.0, 101), Vector3(127, 26.0, 105), 5.0],
	["Cascada", Vector3(155, 21, 135), Vector3(148, 18.6, 131), Vector3(142, 20, 122), Vector3(141, 19, 121), 5.0],
	["Bomba", Vector3(100, 32.5, 92), Vector3(98, 31.8, 91), Vector3(85, 28.5, 78), Vector3(85, 28.5, 78), 6.0],
	["Barco", Vector3(9, 4.5, 8), Vector3(-5, 3.4, 10), Vector3.ZERO, Vector3.ZERO, 6.5],
	["Mar", Vector3(228, 7.4, 247), Vector3(220, 7.2, 243), Vector3(203, 7, 214), Vector3(196, 7, 212), 5.0],
]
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
	v.poner_mar(true)
	v.agua.flow = 60.0
	v.agua.speed = 8.0
	seed(7)
	while v.agua.stats().sim_time < 70.0:
		await get_tree().process_frame
	v.agua.flow = 24.0
	v.agua.speed = 1.0
	for q in arg.get("tomas", "0,1,2,3,4,5,6").split(","):
		await _toma(TOMAS[int(q)])
	get_tree().quit()

func _toma(k: Array) -> void:
	v.toma_ojo = k[1]
	v.toma_mira = k[3]
	if k[0] == "Barco":
		v._g = -0.78
		v.poner_barco(Vector3(222, v.agua.ground_height(222, 246), 246))
	for i in 40: # que se asiente
		if k[0] == "Barco":
			v.mando = Vector2(0.0, 1.0)
		await _paso(k, 0.0)
	print("INICIO %s %d" % [k[0], Engine.get_process_frames()])
	var n := int(k[5] * 30.0)
	for i in n:
		if k[0] == "Bomba" and i in [15, 80]:
			v.tamano = 1.0 if i == 15 else 1.4
			v.tirar_bomba(Vector3(86, 28.2, 80) if i == 15 else Vector3(90, 28.2, 75))
		if k[0] == "Barco":
			v.mando = Vector2(0.45 if i > 60 else 0.0, 1.0)
		await _paso(k, smoothstep(0.0, 1.0, float(i) / n))
	v.mando = Vector2.ZERO

func _paso(k: Array, f: float) -> void:
	var o: Vector3 = k[1].lerp(k[2], f)
	var m: Vector3 = k[3].lerp(k[4], f)
	if k[0] == "Barco" and v._barcos.has(v.barco_activo):
		var p: Vector3 = v._barcos[v.barco_activo].nodo.position
		o += p
		m += p + Vector3.UP * 0.5
	v.toma_ojo = o
	v.toma_mira = m
	await get_tree().process_frame
