//! Hace una mezcla sin abrir la ventana y la guarda en un WAV:
//! `cargo run --release --example mezclar -- a.mp3 b.mp3 salida.wav [segundo de a donde empezar]`
use std::{path::Path, sync::Arc};

use mezclador::{analisis::analizar_archivo, audio::Pista, motor::Motor};

fn main() -> Result<(), String> {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let [a, b, salida, resto @ ..] = &v[..] else { return Err("uso: a b salida.wav [segundo]".into()) };
    let (ca, cb) = (Arc::new(analizar_archivo(Path::new(a))?), Arc::new(analizar_archivo(Path::new(b))?));
    let fin = ca.a.fin as f64;
    let desde: f64 = resto.first().and_then(|s| s.parse().ok()).unwrap_or(fin - 35.0);
    let mut m = Motor::nuevo(44100);
    m.cargar(ca.clone(), Arc::new(Pista::cargar(Path::new(a))?));
    m.entrar(desde, 8.0);
    m.cargar(cb.clone(), Arc::new(Pista::cargar(Path::new(b))?));
    m.citar(&cb, cb.a.inicio as f64, 8.0, fin, resto.len() > 1);
    println!("entra en el segundo {:.2} de la primera", m.cita.unwrap().en);
    let mut out: Vec<[f32; 2]> = vec![];
    let mut bloque = [[0.0f32; 2]; 512];
    let mut quedan = 30 * 44100 / 512;
    while quedan > 0 {
        m.generar(&mut bloque);
        out.extend(bloque);
        if m.en_transicion() {
            let (d, e) = (&m.decks[1 - m.activo], &m.decks[m.activo]);
            println!("T {:.4} {:.4} {:.4} {:.4}", out.len() as f64 / 44100.0, d.segundos(), e.segundos(), e.velocidad);
        } else if m.entro {
            quedan -= 1;
        }
    }
    let mut w: Vec<u8> = b"RIFF".to_vec();
    let n = out.len() as u32 * 4;
    w.extend((36 + n).to_le_bytes());
    w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    w.extend(44100u32.to_le_bytes());
    w.extend(176400u32.to_le_bytes());
    w.extend(b"\x04\0\x10\0data");
    w.extend(n.to_le_bytes());
    w.extend(out.iter().flatten().flat_map(|x| ((x * 32767.0) as i16).to_le_bytes()));
    std::fs::write(salida, w).map_err(|e| e.to_string())
}
