//! Caudal: agua en tiempo real para Godot. Este módulo solo une Godot con el
//! núcleo (`caudal_nucleo`), que simula y arma la malla en su propio hilo.

use godot::prelude::*;

mod demo;
mod terrain;
mod water;

struct Caudal;

#[gdextension]
unsafe impl ExtensionLibrary for Caudal {}
