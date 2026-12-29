//! Graba la noche: lo que sale por los parlantes queda en un mp3, con la lista de canciones al lado.

use std::fs::File;
use std::io::Write;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};

use chrono::Local;
use mp3lame_encoder::{Bitrate, Builder, DualPcm, Encoder, FlushNoGap, Quality};

pub enum Trozo {
    /// Frecuencia y sonido.
    Sonido(u32, Vec<[f32; 2]>),
    Entra(String),
}

#[derive(Default)]
pub struct Estado {
    pub segundos: f64,
    pub archivo: PathBuf,
    pub error: Option<String>,
    pub lista: bool,
}

pub struct Grabacion {
    pub tubo: SyncSender<Trozo>,
    pub estado: Arc<Mutex<Estado>>,
}

/// Dónde quedan las grabaciones. Esa carpeta no se analiza como música.
pub fn carpeta() -> PathBuf {
    std::env::var_os("RUMBIX_GRABAR")
        .map(PathBuf::from)
        .or_else(|| dirs::audio_dir().or_else(dirs::home_dir).map(|d| d.join("Rumbix, noches grabadas")))
        .unwrap_or_else(|| PathBuf::from("."))
}

impl Grabacion {
    pub fn empezar() -> Result<Self, String> {
        let dir = carpeta();
        std::fs::create_dir_all(&dir).map_err(|e| format!("no pude crear la carpeta: {e}"))?;
        let base = dir.join(format!("Noche {}", Local::now().format("%Y-%m-%d %H-%M-%S")));
        let mp3 = base.with_extension("mp3");
        let archivo = File::create(&mp3).map_err(|e| format!("no pude crear el archivo: {e}"))?;
        let lista = File::create(base.with_extension("txt")).map_err(|e| e.to_string())?;
        let estado = Arc::new(Mutex::new(Estado { archivo: mp3, ..Default::default() }));
        // Unos segundos de aguante, por si el disco se demora.
        let (tubo, rx) = sync_channel(2048);
        let e = estado.clone();
        std::thread::spawn(move || {
            let r = escribir(rx, archivo, lista, &e);
            let mut e = e.lock().unwrap();
            e.error = r.err();
            e.lista = true;
        });
        Ok(Self { tubo, estado })
    }
}

fn codificador(rate: u32) -> Result<Encoder, String> {
    let mal = |e: mp3lame_encoder::BuildError| e.to_string();
    // Siempre a 48 kHz: si cambian los parlantes a mitad de noche, el archivo sigue siendo uno solo.
    let salida = NonZeroU32::new(48000);
    Builder::new()
        .ok_or("no pude preparar el mp3")?
        .with_num_channels(2)
        .and_then(|b| b.with_sample_rate(rate))
        .and_then(|b| b.with_output_sample_rate(salida))
        .and_then(|b| b.with_brate(Bitrate::Kbps192))
        .and_then(|b| b.with_quality(Quality::Good))
        // Sin la ficha del comienzo: así el archivo sirve aunque se vaya la luz a mitad de fiesta.
        .and_then(|b| b.with_to_write_vbr_tag(false))
        .and_then(|b| b.build())
        .map_err(mal)
}

fn escribir(rx: Receiver<Trozo>, mut mp3: File, mut lista: File, estado: &Mutex<Estado>) -> Result<(), String> {
    let lleno = |e: std::io::Error| format!("se detuvo la grabación: {e}");
    let mut cod: Option<(u32, Encoder)> = None;
    let mut fuera: Vec<u8> = vec![];
    let mut seg = 0.0f64;
    for t in rx {
        match t {
            Trozo::Entra(n) => {
                let s = (seg + 0.05) as u64;
                writeln!(lista, "{}:{:02}:{:02}  {n}", s / 3600, s / 60 % 60, s % 60).map_err(lleno)?;
            }
            Trozo::Sonido(rate, v) => {
                if cod.as_ref().is_none_or(|c| c.0 != rate) {
                    // Cambiaron los parlantes a mitad de noche: se sigue en el mismo archivo.
                    if let Some((_, mut c)) = cod.take() {
                        cerrar(&mut c, &mut mp3)?;
                    }
                    cod = Some((rate, codificador(rate)?));
                }
                let c = &mut cod.as_mut().unwrap().1;
                let lado = |i: usize| v.iter().map(|x| (x[i].clamp(-1.0, 1.0) * 32767.0) as i16).collect::<Vec<_>>();
                let (left, right) = (lado(0), lado(1));
                fuera.clear();
                fuera.reserve(mp3lame_encoder::max_required_buffer_size(v.len()));
                let n = c.encode(DualPcm { left: &left, right: &right }, fuera.spare_capacity_mut()).map_err(|e| e.to_string())?;
                // Segura: `encode` acaba de escribir esos `n` bytes.
                unsafe { fuera.set_len(n) };
                mp3.write_all(&fuera).map_err(lleno)?;
                seg += v.len() as f64 / rate as f64;
                estado.lock().unwrap().segundos = seg;
            }
        }
    }
    if let Some((_, mut c)) = cod {
        cerrar(&mut c, &mut mp3)?;
    }
    mp3.sync_all().map_err(lleno)
}

fn cerrar(c: &mut Encoder, mp3: &mut File) -> Result<(), String> {
    let mut v: Vec<u8> = Vec::with_capacity(7200);
    let n = c.flush::<FlushNoGap>(v.spare_capacity_mut()).map_err(|e| e.to_string())?;
    unsafe { v.set_len(n) };
    mp3.write_all(&v).map_err(|e| format!("se detuvo la grabación: {e}"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_noche_queda_en_un_mp3_que_se_puede_volver_a_leer() {
        let dir = std::env::temp_dir().join(format!("rumbix-graba-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("n.mp3");
        let (tx, rx) = sync_channel(4096);
        let e = Mutex::new(Estado::default());
        for (rate, n) in [(48000u32, 300), (44100, 300)] {
            tx.send(Trozo::Entra("Una canción".into())).unwrap();
            for k in 0..n {
                let v = (0..480).map(|i| [((k * 480 + i) as f32 * 0.06).sin() * 0.5; 2]).collect();
                tx.send(Trozo::Sonido(rate, v)).unwrap();
            }
        }
        drop(tx);
        escribir(rx, File::create(&p).unwrap(), File::create(dir.join("n.txt")).unwrap(), &e).unwrap();
        assert!((e.lock().unwrap().segundos - 6.26).abs() < 0.05);
        let leido = crate::audio::Pista::cargar(&p).unwrap();
        assert!((leido.pcm.len() as f32 / leido.rate as f32 - 6.0).abs() < 0.3);
        assert!(leido.pcm[60000][0] != 0 || leido.pcm[60007][0] != 0);
        assert!(std::fs::read_to_string(dir.join("n.txt")).unwrap().contains("0:00:03  Una canción"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
