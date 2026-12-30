extends Node
## Medición por escena y por capa, sin manos: el juego recorre tomas fijas y anota
## en qué cuadros estuvo cada una. FerroDroid (o el teléfono) pone los milisegundos.
## Argumentos: medir [escenas=laguna,rio] [capas=todas|nombre,nombre] [cuadros=6]

const TOMAS := {
	"laguna": [Vector3(66, 30.2, 93), Vector3(100, 28.2, 68)],
	"ras": [Vector3(74, 28.7, 80), Vector3(106, 28.4, 73)],
	"rio": [Vector3(108, 31.5, 89), Vector3(124, 26.5, 103)],
	"cascada": [Vector3(153, 21, 133), Vector3(143, 21, 123)],
	"playa": [Vector3(192, 10, 196), Vector3(215, 5.6, 225)],
	"mar": [Vector3(225, 8, 246), Vector3(200, 8, 212)],
	"valle": [Vector3(128, 95, 200), Vector3(110, 25, 90)],
}
var v: Node
var arg := {}

func _ready() -> void:
	v = get_parent()
	for a in OS.get_cmdline_user_args():
		var k := a.split("=")
		arg[k[0]] = k[1] if k.size() > 1 else ""
	_correr()

func _correr() -> void:
	v.ui.oculto = true
	v.ui.marcas_visibles = false
	v.lienzo.escala = float(arg.get("escala", "0.8"))
	v.ui._auto = false
	v.poner_manantial(Vector3(36, v.agua.ground_height(36, 27), 27))
	v.poner_mar(true)
	v.lienzo.vista3d.render_target_update_mode = SubViewport.UPDATE_DISABLED
	if v.agua.has_method("load_state") and not arg.has("llenar"):
		# El valle ya lleno viene guardado: la medición arranca enseguida.
		v.agua.load_state(FileAccess.get_file_as_bytes("res://demo/lleno.agua").decompress(16000000, FileAccess.COMPRESSION_ZSTD))
		for i in 12:
			await get_tree().process_frame
	else:
		v.agua.flow = 60.0
		v.agua.speed = 8.0
		while v.agua.stats().sim_time < float(arg.get("llenar", "60")):
			await get_tree().process_frame
	v.lienzo.vista3d.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	v.agua.flow = 24.0
	v.agua.speed = 1.0
	if arg.has("hondo"):
		v.agua.opaque_depth = float(arg.hondo)
	if arg.has("calidad") and "vista" in v:
		v.vista.calidad = float(arg.calidad)
	var n := int(arg.get("cuadros", "6"))
	var filas := []
	var capas := [""]
	if arg.has("capas") and ("vista" in v) :
		capas = v.vista.lista_medicion(arg.capas)
	for e in arg.get("escenas", ",".join(TOMAS.keys())).split(","):
		v.toma_ojo = TOMAS[e][0]
		v.toma_mira = TOMAS[e][1]
		for c in capas:
			if ("vista" in v):
				v.vista.medir(c)
			for i in 6:
				await _cuadro(TOMAS[e][0], i)
			var a := Engine.get_frames_drawn()
			for i in n:
				await _cuadro(TOMAS[e][0], i)
			filas.append("%s;%s;%d;%d" % [e, c, a, Engine.get_frames_drawn()])
			print("MEDIR ", filas[-1])
			var q: Dictionary = v.agua.stats()
			print("SIMULA paso %.2f ms, malla %.2f ms, subida %.2f ms, bloques %d" % [q.step_ms, q.mesh_ms, q.upload_ms, q.active_tiles])
	var f := FileAccess.open("user://medicion.csv", FileAccess.WRITE)
	f.store_string("\n".join(filas))
	f.close()
	get_tree().quit()

## La cámara tiembla medio centímetro: si no, el reflejo se reusa y no se mide.
func _cuadro(ojo: Vector3, i: int) -> void:
	v.toma_ojo = ojo + Vector3(0.0, 0.005 * (i % 2), 0.0)
	await get_tree().process_frame
