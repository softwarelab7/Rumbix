#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use mezclador::{analisis, dj, motor};

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // `mezclador analizar cancion.mp3 …` muestra el análisis sin abrir la ventana.
    if args.first().is_some_and(|a| a == "analizar") {
        for r in &args[1..] {
            match analisis::analizar_archivo(Path::new(r)) {
                Ok(c) => println!(
                    "{:6.2} BPM  {:>3} {:<10}  energía {:4.1}  música {:.1}–{:.1} s  clímax {:.0} s  {}",
                    c.a.bpm,
                    c.a.tonalidad.camelot(),
                    c.a.tonalidad.nombre(),
                    c.a.energia,
                    c.a.inicio,
                    c.a.fin,
                    c.a.climax,
                    c.titulo
                ),
                Err(e) => println!("{r}: {e}"),
            }
        }
        return Ok(());
    }

    let dj = Arc::new(Mutex::new(dj::Dj::abrir()));
    let (motor, _stream) = if std::env::var_os("MEZCLADOR_SIN_AUDIO").is_some() {
        (motor::salida_simulada(), None)
    } else {
        match motor::abrir_salida() {
            Ok((m, s)) => (m, Some(s)),
            Err(e) => {
                dj.lock().unwrap().avisos.push(format!("Sin sonido: {e} Conéctalos y vuelve a abrir."));
                (Arc::new(Mutex::new(motor::Motor::nuevo(44100))), None)
            }
        }
    };
    dj::correr(dj.clone(), motor.clone());
    let viejas = dj.lock().unwrap().por_actualizar();
    if !viejas.is_empty() {
        dj::agregar(dj.clone(), viejas);
    }
    if !args.is_empty() {
        dj::agregar(dj.clone(), args.iter().map(PathBuf::from).collect());
    }

    let opciones = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Mezclador")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1040.0, 680.0]),
        ..Default::default()
    };
    let d = dj.clone();
    let r = eframe::run_native(
        "mezclador",
        opciones,
        Box::new(move |cc| Ok(Box::new(ui::Ventana::nueva(cc, d, motor)))),
    );
    dj::guardar(&dj);
    r
}
