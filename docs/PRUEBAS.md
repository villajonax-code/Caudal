# Qué se probó y dónde

Estado al 24 de diciembre de 2026, versión 1.1.

| Qué | Dónde se probó |
|---|---|
| Extensión de Rust en Godot 4.8 estable, en un hilo aparte | Linux, Wine, emulador de Android y, en la primera versión, un Moto G60s |
| Río, lago, cascada, mar, piedras, erosión, bombas y barcos | Linux, con capturas, video y 17 pruebas automáticas |
| Sliders, herramientas, botón **Capas** y **Medir FPS** | Linux, con dedos simulados (`pruebas/dedos.tscn`) |
| Reflejos sin parpadeos al mover la cámara | Linux (`pruebas/espejo_relevo.tscn`) |
| Plugin suelto en un proyecto vacío, con y sin `CaudalVista` | Linux |
| Ejecutable de Windows | Wine. **No se probó en un Windows real** |
| APK de la versión 1.1 | Emulador FerroDroid, sin placa gráfica. **Faltan mediciones en un celular real** |

## Placa gráfica, 1.0 contra 1.1

Milisegundos por cuadro en FerroDroid, perfil Moto G60s, 3D al 80 %. **Es una estimación:**
el emulador calcula lo que tardaría la placa. Para 60 FPS firmes conviene quedar cerca de 13.

| Vista | 1.0 | 1.1 completa | 1.1 sin reflejos | 1.1 con reflejo a resolución completa |
|---|---|---|---|---|
| Laguna | 24,1 | 17,8 | 15,0 | 20,2 |
| Al ras del agua | 23,7 | 14,9 | 12,5 | 17,7 |
| Río | 18,6 | 16,7 | 14,6 | 17,7 |
| Cascada | 16,2 | 16,4 | 16,1 | 16,2 |
| Playa | 21,7 | 17,3 | 15,4 | 19,6 |
| Mar | 24,6 | 17,3 | 14,1 | 19,6 |
| Valle entero | 13,8 | 12,3 | 12,2 | 12,3 |

El juego sale con la resolución 3D en automático: si la placa no llega a 60, la baja de a
poco, hasta el 50 %.

## Cuánto cuesta cada capa

Apagando una por vez, en siete vistas: reflejos hasta 3,2 ms; fondo 0,4 a 1,0; cáusticas
0,3 a 0,6; refracción 0,2 a 0,5; rayos 0,3 a 0,5; borde 0,1 a 0,5; ondas 0,1 a 0,3; espuma
hasta 0,3; brillo y gotas, casi nada. Todas juntas, de 3,5 a 5,1 ms.

## Procesador y celular real

| Qué | Cuánto | Dónde |
|---|---|---|
| FPS promedio, primera versión: solo río y lago | 59,2 | **Moto G60s real**, 2460×1080 |
| FPS del 1 % más lento, primera versión | 38 | Moto G60s real |
| Simulación, primera versión, 193 bloques | 3,16 ms por paso | Moto G60s real |
| Simulación, valle lleno con mar, 1.0 y 1.1 | 6,9 y 7,4 ms por paso (259 y 271 bloques) | FerroDroid, misma recorrida: estimación |
| Armar la malla, 1.0 y 1.1 | 10,7 y 13,5 ms, 30 veces por segundo | FerroDroid, igual |
| Simulación 1.1, 233 bloques | 2,5 ms por paso | Wine, Xeon de 2,6 GHz, con otras tareas corriendo |

El presupuesto por paso es de 16,7 ms, en un núcleo que no es el del juego. La 1.1 le pide un 15 % más, por el
mapa que usan el fondo y la orilla. Si no llega, la malla pierde detalle antes de que el agua
vaya más lenta.

**Los FPS de la 1.1 en un celular real no están medidos.** El botón **Medir FPS** del valle
lo hace en unos 40 segundos: cascada, valle entero, al ras del agua con y sin reflejos, y
bombas. Al final copia el resultado.

## Límites conocidos

- La primera vez que se importa el proyecto sin ventana (`--headless --import`), Godot termina de importar y se cierra con error. La segunda pasa limpia, y con el editor abierto no ocurre.
- Es un modelo de aguas someras: las olas se levantan y rompen, pero no se enrulan en tubo.
- El agua no puede pasar por debajo de algo: no hay cuevas ni puentes de roca.
- Las lenguas y las gotas de una bomba son un efecto que acompaña; el golpe, las olas y la espuma son de la simulación.
- Mientras el mar entra, unos 15 segundos, se ve recto el borde entre el mapa y el océano. Después queda una línea tenue.
- La luz del terreno es horneada: al cavar se corrige la del suelo, pero no hay sombras nuevas de lejos.
- El reflejo es de un plano: en el río en pendiente y en olas altas se acomoda, pero no es exacto.
- El reflejo toma un nivel de agua por vez. Si se ven la laguna y el mar juntos, refleja la que más se ve.
