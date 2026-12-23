class_name CaudalSonido
extends Node3D
## Sonido del agua. No hay emisores puestos a mano: la simulación dice dónde cae,
## corre o rompe el agua y con cuánta fuerza, y cada lazo se mueve hacia ahí.
## Los archivos van en `sonidos/` y son opcionales: el que falta no suena, y nada
## más cambia. `sonidos/LEEME.md` dice qué archivo es cada uno.

const RUTA := "res://addons/caudal/sonidos/"

@export var agua: CaudalWater
@export_range(0.0, 1.0) var volumen := 0.8

var _lazos: Array[AudioStreamPlayer3D] = []
var _nivel := [0.0, 0.0, 0.0, 0.0]
var _golpes: Array[AudioStreamPlayer3D] = []
var _motores := {}
var _son := {}
const GANA := [-3.0, 0.0, -2.0, 6.0]

func _ready() -> void:
	for n in ["cascada", "rio", "mar", "orilla", "motor", "bomba_agua", "bomba_tierra", "chapuzon_grande", "chapuzon_chico", "derrumbe", "manantial"]:
		if ResourceLoader.exists(RUTA + n + ".ogg"):
			_son[n] = load(RUTA + n + ".ogg")
	for n in ["cascada", "rio", "mar", "orilla", "motor"]:
		if _son.has(n):
			_son[n].loop = true
	for i in 4:
		var p := _parlante()
		p.stream = _son.get(["cascada", "rio", "mar", "orilla"][i])
		p.volume_db = -80.0
		_lazos.append(p)
	for i in 8:
		_golpes.append(_parlante())

func _parlante() -> AudioStreamPlayer3D:
	var p := AudioStreamPlayer3D.new()
	# El volumen por distancia lo calculamos acá: una bomba se oye en todo el valle.
	p.attenuation_model = AudioStreamPlayer3D.ATTENUATION_DISABLED
	p.panning_strength = 0.8
	add_child(p)
	return p

func _oido() -> Vector3:
	var c := get_viewport().get_camera_3d()
	return c.global_position if c else Vector3.ZERO

func _process(dt: float) -> void:
	if not agua:
		return
	var s := agua.sound_sources()
	for i in mini(4, s.size() / 4):
		var quiero: float = s[i * 4] if not agua.paused else 0.0
		_nivel[i] = lerpf(_nivel[i], quiero, 1.0 - exp(-dt * 5.0))
		var p := _lazos[i]
		var v: float = _nivel[i] * volumen
		if v > 0.004 and p.stream:
			if not p.playing:
				p.play(randf() * 3.0)
				p.global_position = Vector3(s[i * 4 + 1], s[i * 4 + 2], s[i * 4 + 3])
			var q := Vector3(s[i * 4 + 1], s[i * 4 + 2], s[i * 4 + 3])
			if quiero > 0.002:
				p.global_position = p.global_position.lerp(q, 1.0 - exp(-dt * 6.0))
			p.volume_db = linear_to_db(v) + GANA[i]
		elif p.playing:
			p.stop()

func _golpe(n: String, p: Vector3, db: float, tono: float, alcance: float) -> void:
	if not _son.has(n):
		return
	var d := _oido().distance_to(p)
	db += linear_to_db(volumen + 0.0001) - 20.0 * log(1.0 + d / alcance) / log(10.0)
	if db < -45.0:
		return
	var q := _golpes[0]
	for g in _golpes:
		if not g.playing:
			q = g
			break
		if g.get_playback_position() > q.get_playback_position():
			q = g
	q.stream = _son[n]
	q.global_position = p
	q.volume_db = db
	q.pitch_scale = tono * randf_range(0.93, 1.07)
	# Lejos, los agudos se pierden.
	q.attenuation_filter_db = 0.0
	q.play()

func explosion(p: Vector3, t: float, hondo: float) -> void:
	var tono := 1.0 / sqrt(clampf(t, 0.5, 2.5))
	if hondo > 0.25:
		_golpe("bomba_agua", p, 3.0, tono, 30.0)
	if hondo < 0.6:
		_golpe("bomba_tierra", p, 5.0, tono, 32.0)

func chapuzon(p: Vector3, t: float) -> void:
	if t > 0.9:
		_golpe("chapuzon_grande", p, 2.0, 1.1 / sqrt(clampf(t, 0.7, 3.0)), 20.0)
	else:
		_golpe("chapuzon_chico", p, 0.0, 1.0, 16.0)

func derrumbe(p: Vector3, t: float) -> void:
	_golpe("derrumbe", p, linear_to_db(clampf(t, 0.05, 1.0)) + 4.0, 0.95, 14.0)

func manantial(p: Vector3) -> void:
	_golpe("manantial", p, 0.0, 1.0, 22.0)

## `lista`: id -> {nodo, v, flota}. El motor sube de tono con la velocidad.
func barcos(lista: Dictionary, activo: int, acelera: float) -> void:
	for id in _motores.keys():
		if not lista.has(id):
			_motores[id].queue_free()
			_motores.erase(id)
	for id in lista:
		var b: Dictionary = lista[id]
		var fuerza := (absf(acelera) if id == activo else 0.0) + clampf(b.v.length() * 0.06, 0.0, 0.4)
		if not _motores.has(id):
			if fuerza < 0.1 or not _son.has("motor"):
				continue
			var p := _parlante()
			p.stream = _son.motor
			p.volume_db = -60.0
			p.play(randf() * 2.0)
			_motores[id] = p
		var m: AudioStreamPlayer3D = _motores[id]
		m.global_position = b.nodo.global_position
		var d := _oido().distance_to(m.global_position)
		var db := linear_to_db(clampf(fuerza, 0.0001, 1.0) * volumen) - 13.0 - 20.0 * log(1.0 + d / 14.0) / log(10.0)
		m.volume_db = lerpf(m.volume_db, maxf(db, -70.0), 0.12)
		m.pitch_scale = lerpf(m.pitch_scale, 0.75 + 0.35 * fuerza + clampf(b.v.length() * 0.035, 0.0, 0.25), 0.1)
