mod ui;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rumbix::{analisis, dj, motor};

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // `rumbix analizar cancion.mp3 …` muestra el análisis sin abrir la ventana.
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
    let motor = if std::env::var_os("RUMBIX_SIN_AUDIO").is_some() {
        motor::salida_simulada()
    } else {
        Arc::new(Mutex::new(motor::Motor::nuevo(44100)))
    };
    let _salida = std::env::var_os("RUMBIX_SIN_AUDIO").is_none().then(|| rumbix::salida::abrir(motor.clone()));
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
            .with_title("Rumbix")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1040.0, 680.0]),
        ..Default::default()
    };
    let d = dj.clone();
    let r = eframe::run_native(
        "rumbix",
        opciones,
        Box::new(move |cc| Ok(Box::new(ui::Ventana::nueva(cc, d, motor)))),
    );
    dj::guardar(&dj);
    r
}
