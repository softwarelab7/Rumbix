//! Los parlantes. Un hilo cuida la salida de sonido: si se desconecta o se traba, la vuelve a abrir
//! y la música sigue donde iba. También maneja los audífonos para escuchar la que sigue.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample};

use crate::audio::Pista;
use crate::motor::Motor;

/// Lo que suena en los audífonos: una canción aparte, sin tocar la fiesta.
#[derive(Default)]
pub struct Previa {
    pub ruta: Option<String>,
    pista: Option<Arc<Pista>>,
    pos: f64,
    ganancia: f32,
    rate: f64,
}

impl Previa {
    pub fn poner(&mut self, ruta: String, pista: Arc<Pista>, ganancia: f32, desde: f64) {
        self.pos = desde.max(0.0) * pista.rate as f64;
        (self.ruta, self.pista, self.ganancia) = (Some(ruta), Some(pista), ganancia);
    }
    pub fn quitar(&mut self) {
        (self.ruta, self.pista) = (None, None);
    }
    pub fn segundos(&self) -> f64 {
        self.pista.as_ref().map_or(0.0, |p| self.pos / p.rate as f64)
    }
    pub fn saltar(&mut self, cuanto: f64) {
        if let Some(p) = &self.pista {
            self.pos = (self.pos + cuanto * p.rate as f64).max(0.0);
        }
    }
    pub fn generar(&mut self, salida: &mut [[f32; 2]]) {
        salida.fill([0.0; 2]);
        let Some(p) = &self.pista else { return };
        let paso = p.rate as f64 / self.rate.max(1.0);
        for s in salida {
            let i = self.pos as usize;
            if i + 1 >= p.pcm.len() {
                return self.quitar();
            }
            let f = (self.pos - i as f64) as f32;
            for c in 0..2 {
                let x = p.pcm[i][c] as f32 * (1.0 - f) + p.pcm[i + 1][c] as f32 * f;
                s[c] = (x / 32768.0 * self.ganancia * 0.8).clamp(-1.0, 1.0);
            }
            self.pos += paso;
        }
    }
}

pub struct Salida {
    pub previa: Arc<Mutex<Previa>>,
    /// Tarjeta escogida para los audífonos.
    pub audifonos: Arc<Mutex<Option<String>>>,
    /// Los parlantes están abiertos y pidiendo sonido.
    pub bien: Arc<AtomicBool>,
    /// Los audífonos quedaron abiertos.
    pub oyendo: Arc<AtomicBool>,
}

/// Una salida abierta y las señales para saber si sigue viva.
struct Abierta {
    _stream: cpal::Stream,
    roto: Arc<AtomicBool>,
    latidos: Arc<AtomicU64>,
    visto: (u64, Instant),
}

impl Abierta {
    fn viva(&mut self) -> bool {
        let n = self.latidos.load(Ordering::Relaxed);
        if n != self.visto.0 {
            self.visto = (n, Instant::now());
        }
        // Tres segundos sin pedir sonido: se trabó, aunque no avise.
        !self.roto.load(Ordering::Relaxed) && self.visto.1.elapsed() < Duration::from_secs(3)
    }
}

/// Las salidas a las que se pueden conectar unos audífonos: (identificador, nombre).
pub fn salidas() -> Vec<(String, String)> {
    let Ok(v) = cpal::default_host().output_devices() else { return vec![] };
    let mut v: Vec<(String, String)> = v
        .filter_map(|d| {
            let id = d.id().ok()?.to_string();
            // ALSA repite cada tarjeta con muchos nombres; este es el que convierte formatos solo.
            if !id.contains("sysdefault:CARD=") {
                return None;
            }
            let n = d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| id.clone());
            Some((id, n.split(',').next().unwrap_or(&n).trim().to_string()))
        })
        .collect();
    v.dedup();
    v
}

/// Abre los parlantes y los cuida. Nunca falla: si no hay, sigue intentando hasta que aparezcan.
pub fn abrir(motor: Arc<Mutex<Motor>>) -> Salida {
    let s = Salida {
        previa: Default::default(),
        audifonos: Default::default(),
        bien: Default::default(),
        oyendo: Default::default(),
    };
    let (previa, quiere, bien, oyendo) = (s.previa.clone(), s.audifonos.clone(), s.bien.clone(), s.oyendo.clone());
    std::thread::spawn(move || {
        let mut parlantes: Option<Abierta> = None;
        let mut orejas: Option<(String, Abierta)> = None;
        let mut espera = Instant::now();
        loop {
            if parlantes.as_mut().is_some_and(|p| !p.viva()) {
                parlantes = None;
                espera = Instant::now();
            }
            if parlantes.is_none() && Instant::now() >= espera {
                let m = motor.clone();
                let r = conectar_en(None, move |rate| m.lock().unwrap().cambiar_rate(rate), {
                    let m = motor.clone();
                    move |b| m.lock().unwrap().generar(b)
                });
                match r {
                    Ok(p) => parlantes = Some(p),
                    Err(e) => {
                        eprintln!("Audio: {e}");
                        espera = Instant::now() + Duration::from_secs(1);
                    }
                }
            }
            bien.store(parlantes.is_some(), Ordering::Relaxed);

            let cual = quiere.lock().unwrap().clone();
            if orejas.as_mut().is_some_and(|(id, a)| Some(&*id) != cual.as_ref() || !a.viva()) {
                orejas = None;
            }
            // Los audífonos solo se abren mientras se usan: así no le quitan la tarjeta a nadie.
            let usa = previa.lock().unwrap().ruta.is_some();
            if !usa {
                orejas = None;
            } else if orejas.is_none()
                && let Some(id) = cual
            {
                let p = previa.clone();
                let r = conectar_en(Some(&id), move |rate| p.lock().unwrap().rate = rate as f64, {
                    let p = previa.clone();
                    move |b| p.lock().unwrap().generar(b)
                });
                match r {
                    Ok(a) => orejas = Some((id, a)),
                    Err(e) => {
                        eprintln!("Audífonos: {e}");
                        previa.lock().unwrap().quitar();
                    }
                }
            }
            oyendo.store(orejas.is_some(), Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(150));
        }
    });
    s
}

fn conectar_en(
    id: Option<&str>,
    preparar: impl FnOnce(u32),
    llenar: impl FnMut(&mut [[f32; 2]]) + Send + 'static,
) -> Result<Abierta, String> {
    let host = cpal::default_host();
    let dev = match id {
        None => host.default_output_device(),
        Some(id) => host.output_devices().ok().and_then(|mut v| v.find(|d| d.id().is_ok_and(|x| x.to_string() == id))),
    }
    .ok_or("no hay parlantes ni audífonos conectados")?;
    let conf = dev.default_output_config().map_err(|e| e.to_string())?;
    preparar(conf.sample_rate());
    let (roto, latidos) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
    let f = conf.sample_format();
    let c: cpal::StreamConfig = conf.into();
    let s = (roto.clone(), latidos.clone());
    let stream = match f {
        SampleFormat::F32 => conectar::<f32>(&dev, c, llenar, s),
        SampleFormat::I16 => conectar::<i16>(&dev, c, llenar, s),
        SampleFormat::U16 => conectar::<u16>(&dev, c, llenar, s),
        SampleFormat::I32 => conectar::<i32>(&dev, c, llenar, s),
        SampleFormat::U8 => conectar::<u8>(&dev, c, llenar, s),
        otro => Err(format!("la salida usa un formato no soportado: {otro}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Abierta { _stream: stream, roto, latidos, visto: (0, Instant::now()) })
}

fn conectar<T: SizedSample + FromSample<f32>>(
    dev: &cpal::Device,
    conf: cpal::StreamConfig,
    mut llenar: impl FnMut(&mut [[f32; 2]]) + Send + 'static,
    (roto, latidos): (Arc<AtomicBool>, Arc<AtomicU64>),
) -> Result<cpal::Stream, String> {
    let canales = conf.channels as usize;
    let mut buf: Vec<[f32; 2]> = Vec::new();
    dev.build_output_stream(
        conf,
        move |datos: &mut [T], _: &cpal::OutputCallbackInfo| {
            latidos.fetch_add(1, Ordering::Relaxed);
            buf.resize(datos.len() / canales, [0.0; 2]);
            llenar(&mut buf);
            for (cuadro, x) in datos.chunks_mut(canales).zip(&buf) {
                for (i, s) in cuadro.iter_mut().enumerate() {
                    *s = T::from_sample(match (canales, i) {
                        (1, _) => (x[0] + x[1]) * 0.5,
                        (_, 0 | 1) => x[i],
                        _ => 0.0,
                    });
                }
            }
        },
        move |e| {
            eprintln!("Audio: {e}");
            // Un tropiezo se recupera solo; estos no.
            if matches!(e.kind(), ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated | ErrorKind::DeviceChanged) {
                roto.store(true, Ordering::Relaxed);
            }
        },
        None,
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_audifonos_suenan_desde_donde_se_pide_y_se_callan_al_final() {
        let mut p = Previa { rate: 100.0, ..Default::default() };
        let pista = Pista { rate: 200, pcm: (0..1000).map(|i| [i * 10; 2]).collect() };
        p.poner("a".into(), Arc::new(pista), 1.0, 2.0);
        let mut b = vec![[0.0; 2]; 10];
        p.generar(&mut b);
        assert!((b[0][0] - 4000.0 / 32768.0 * 0.8).abs() < 1e-3);
        assert!((p.segundos() - 2.1).abs() < 0.01);
        p.generar(&mut vec![[0.0; 2]; 400]);
        assert!(p.ruta.is_none());
        p.generar(&mut b);
        assert_eq!(b[5], [0.0; 2]);
    }
}
