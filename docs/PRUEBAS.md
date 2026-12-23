# Qué se probó y dónde

Estado al 23 de diciembre de 2026, versión 1.0.

| Qué | Dónde se probó |
|---|---|
| Extensión de Rust en Godot 4.8 estable, en un hilo aparte | Linux, Wine, emulador de Android y, en una versión anterior, un Moto G60s |
| Río, lago, cascada, mar, piedras, erosión, bombas y barcos | Linux, con capturas y pruebas automáticas |
| 8 sliders y 6 herramientas al tacto | Linux, con dedos simulados (`pruebas/dedos.tscn`) |
| Plugin suelto en un proyecto vacío, con el código del README | Linux |
| Ejecutable de Windows | Wine. **No se probó en un Windows real** |
| APK de la versión 1.0 | Emulador FerroDroid, sin placa gráfica. **Faltan mediciones en un celular real** |

## Rendimiento

| Qué | Cuánto | Dónde |
|---|---|---|
| FPS promedio, primera versión: solo río y lago | 59,2 | **Moto G60s real**, 2460×1080 |
| FPS del 1 % más lento, primera versión | 38 | Moto G60s real |
| Simulación, primera versión, 193 bloques | 3,16 ms por paso | Moto G60s real |
| Simulación 1.0 con río, mar y barco, 234 bloques | 5,3 ms por paso | FerroDroid, perfil Moto G60s: es una estimación |
| Armar la malla, 1.0 | 5,6 ms | FerroDroid, igual |
| Simulación 1.0, 234 bloques | 1,2 ms por paso | Wine, Xeon de 2,1 GHz |

El presupuesto por paso es de 16,7 ms, en un núcleo que no es el del juego.

**Los FPS de la versión 1.0 en un celular real no están medidos.** Todo el desarrollo se
hizo sin placa gráfica, así que falta saber cuánto cuesta dibujarla. El botón
**Medir FPS** del valle lo mide en unos 32 segundos y copia el resultado.

## Límites conocidos

- Es un modelo de aguas someras: las olas se levantan y rompen, pero no se enrulan en tubo.
- El agua no puede pasar por debajo de algo: no hay cuevas ni puentes de roca.
- La columna y las gotas de una bomba son un efecto que acompaña; el golpe, las olas y la espuma son de la simulación.
- Mientras el mar entra, unos 15 segundos, se ve recto el borde entre el mapa y el océano. Después queda una línea tenue.
- La luz del terreno es horneada: al cavar se corrige la del suelo, pero no hay sombras nuevas de lejos.
