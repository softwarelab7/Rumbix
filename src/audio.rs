//! Lectura de archivos de música con Symphonia.

use std::fs::File;
use std::path::Path;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTag, StandardVisualKey};

pub const EXTENSIONES: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "aac", "mp4"];

#[derive(Default, Debug)]
pub struct Etiquetas {
    pub titulo: Option<String>,
    pub artista: Option<String>,
    pub genero: Option<String>,
    /// Qué tiene malo el archivo, si algo.
    pub falla: Option<String>,
}

/// Canción completa en memoria, lista para sonar. En i16 para gastar la mitad de RAM.
pub struct Pista {
    pub rate: u32,
    pub pcm: Vec<[i16; 2]>,
}

impl Pista {
    pub fn cargar(ruta: &Path) -> Result<Self, String> {
        let mut pcm = Vec::new();
        let mut rate = 0;
        recorrer(ruta, |bloque, canales, r| {
            rate = r;
            let a_i16 = |x: f32| (x.clamp(-1.0, 1.0) * 32767.0) as i16;
            for f in bloque.chunks_exact(canales) {
                pcm.push([a_i16(f[0]), a_i16(f[1.min(canales - 1)])]);
            }
        })?;
        Ok(Self { rate, pcm })
    }

    /// Onda para la pantalla, separada en lo que el oído separa: bajos, voces y brillos,
    /// `por_seg` puntos por segundo. Cada golpe entra de una y se apaga rápido, para que se vea nítido.
    pub fn onda(&self, por_seg: u32) -> [Vec<u8>; 3] {
        let r = self.rate as f32;
        let paso = (self.rate / por_seg).max(1) as usize;
        let mut bajo = [Filtro::nuevo(200.0 / r, false); 2];
        let mut medio = [Filtro::nuevo(200.0 / r, true), Filtro::nuevo(2500.0 / r, false)];
        let mut brillo = [Filtro::nuevo(2500.0 / r, true); 2];
        let cae = [0.045f32, 0.022, 0.010].map(|s| (-1.0 / (s * r)).exp());
        let mut sigue = [0.0f32; 3];
        let mut v: [Vec<f32>; 3] = Default::default();
        for b in self.pcm.chunks(paso) {
            let mut pico = [0.0f32; 3];
            for s in b {
                let x = (s[0] as f32 + s[1] as f32) * 0.5;
                let y = [&mut bajo, &mut medio, &mut brillo].map(|f| f.iter_mut().fold(x, |x, f| f.pasar(x)).abs());
                for i in 0..3 {
                    sigue[i] = y[i].max(sigue[i] * cae[i]);
                    pico[i] = pico[i].max(sigue[i]);
                }
            }
            for i in 0..3 {
                v[i].push(pico[i]);
            }
        }
        // Cada franja llena su altura por su cuenta: los brillos son débiles, pero se oyen igual de claro.
        // Se mide contra lo más fuerte sin contar los picos sueltos.
        v.map(|v| {
            let mut o = v.clone();
            let k = ((o.len() as f32 * 0.985) as usize).min(o.len().saturating_sub(1));
            let tope = if o.is_empty() { 1.0 } else { *o.select_nth_unstable_by(k, f32::total_cmp).1 }.max(40.0);
            v.iter().map(|x| (x / tope * 235.0).min(255.0) as u8).collect()
        })
    }
}

/// Filtro de segundo orden (Butterworth). `f` es la frecuencia de corte sobre la de muestreo.
#[derive(Clone, Copy)]
struct Filtro {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Filtro {
    fn nuevo(f: f32, alto: bool) -> Self {
        let w = std::f32::consts::TAU * f.min(0.45);
        let (cos, alfa) = (w.cos(), w.sin() / std::f32::consts::SQRT_2);
        let m = if alto { (1.0 + cos) / 2.0 } else { (1.0 - cos) / 2.0 };
        let n = 1.0 + alfa;
        let b1 = if alto { -2.0 * m } else { 2.0 * m };
        Self { b: [m / n, b1 / n, m / n], a: [-2.0 * cos / n, (1.0 - alfa) / n], z: [0.0; 2] }
    }
    fn pasar(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Decodifica el archivo entero y entrega bloques intercalados: (muestras, canales, frecuencia).
pub fn recorrer(
    ruta: &Path,
    mut f: impl FnMut(&[f32], usize, u32),
) -> Result<Etiquetas, String> {
    let archivo = File::open(ruta).map_err(|e| format!("no se pudo abrir: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(archivo), Default::default());
    let mut pista_hint = Hint::new();
    if let Some(ext) = ruta.extension().and_then(|e| e.to_str()) {
        pista_hint.with_extension(ext);
    }
    let mut formato = symphonia::default::get_probe()
        .probe(&pista_hint, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|_| "no es una canción, o está muy dañada".to_string())?;

    let mut etiquetas = Etiquetas::default();
    if let Some(rev) = formato.metadata().skip_to_latest() {
        leer_etiquetas(rev, &mut etiquetas);
    }

    let track = formato.default_track(TrackType::Audio).ok_or("el archivo no tiene audio")?;
    let id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or("códec desconocido")?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|e| format!("códec no soportado: {e}"))?;

    let mut muestras: Vec<f32> = Vec::new();
    let mut hubo_audio = false;
    let (mut saltos, mut cuadros) = (0u32, 0u64);
    let promete = track.num_frames;
    let mut formato_fijo: Option<(usize, u32)> = None;
    // Un error de lectura a mitad de archivo se trata como el final: se usa lo que se alcanzó a leer.
    while let Ok(Some(paquete)) = formato.next_packet() {
        if paquete.track_id != id {
            continue;
        }
        match decoder.decode(&paquete) {
            Ok(buf) => {
                let actual = (buf.spec().channels().count(), buf.spec().rate());
                if actual.0 == 0 || *formato_fijo.get_or_insert(actual) != actual {
                    continue;
                }
                muestras.resize(buf.samples_interleaved(), 0.0);
                buf.copy_to_slice_interleaved(&mut muestras);
                f(&muestras, actual.0, actual.1);
                hubo_audio |= !muestras.is_empty();
                cuadros += (muestras.len() / actual.0) as u64;
            }
            Err(Error::DecodeError(_) | Error::IoError(_)) => {
                saltos += 1;
                continue;
            }
            Err(_) => break,
        }
    }
    let rate = formato_fijo.map_or(1, |f| f.1).max(1) as u64;
    let min = |c: u64| format!("{}:{:02}", c / rate / 60, c / rate % 60);
    etiquetas.falla = match promete {
        Some(p) if cuadros + 15 * rate < p && (cuadros as f64) < p as f64 * 0.9 => {
            Some(format!("está incompleta: dura {} de {}", min(cuadros), min(p)))
        }
        _ if saltos > 4 => Some(format!("tiene {saltos} pedazos dañados")),
        _ => None,
    };
    if hubo_audio { Ok(etiquetas) } else { Err("no se pudo leer el audio".into()) }
}

/// Lee solo las etiquetas, sin decodificar el audio.
pub fn etiquetas(ruta: &Path) -> Etiquetas {
    let mut e = Etiquetas::default();
    con_metadatos(ruta, |rev| leer_etiquetas(rev, &mut e));
    e
}

/// La carátula tal como viene: dentro del archivo o, si no, la imagen que acompaña al álbum.
pub fn caratula(ruta: &Path) -> Option<Vec<u8>> {
    let mut v = None;
    con_metadatos(ruta, |rev| {
        let todas = &rev.media.visuals;
        let frente = todas.iter().find(|x| x.usage == Some(StandardVisualKey::FrontCover));
        v = frente.or(todas.first()).map(|x| x.data.to_vec());
    });
    v.or_else(|| {
        let dentro = std::fs::read_dir(ruta.parent()?).ok()?.flatten().map(|e| e.path());
        let p = dentro.into_iter().find(|p| {
            let n = |x: Option<&std::ffi::OsStr>| x.map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            ["cover", "folder", "front", "portada", "caratula"].contains(&n(p.file_stem()).as_str())
                && ["jpg", "jpeg", "png"].contains(&n(p.extension()).as_str())
        })?;
        std::fs::read(p).ok()
    })
}

fn con_metadatos(ruta: &Path, usar: impl FnOnce(&MetadataRevision)) {
    let Ok(archivo) = File::open(ruta) else { return };
    let mss = MediaSourceStream::new(Box::new(archivo), Default::default());
    let mut pista = Hint::new();
    if let Some(ext) = ruta.extension().and_then(|e| e.to_str()) {
        pista.with_extension(ext);
    }
    let r = symphonia::default::get_probe().probe(&pista, mss, FormatOptions::default(), MetadataOptions::default());
    if let Ok(mut f) = r
        && let Some(rev) = f.metadata().skip_to_latest()
    {
        usar(rev);
    }
}

fn leer_etiquetas(rev: &MetadataRevision, e: &mut Etiquetas) {
    for tag in &rev.media.tags {
        match &tag.std {
            Some(StandardTag::TrackTitle(t)) => e.titulo = Some(t.trim().to_string()),
            Some(StandardTag::Artist(a)) => e.artista = Some(a.trim().to_string()),
            Some(StandardTag::Genre(g)) => e.genero = Some(g.trim().to_string()),
            _ => {}
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_onda_separa_bajos_voces_y_brillos() {
        let tono = |hz: f32, desde: f32, i: usize| {
            let t = i as f32 / 44100.0;
            if t >= desde && t < desde + 0.5 { (t * hz * std::f32::consts::TAU).sin() * 9000.0 } else { 0.0 }
        };
        let pcm = (0..44100 * 3).map(|i| [(tono(60.0, 0.0, i) + tono(800.0, 1.0, i) + tono(8000.0, 2.0, i)) as i16; 2]).collect();
        let v = Pista { rate: 44100, pcm }.onda(200);
        for (franja, seg) in [(0, 0.25), (1, 1.25), (2, 2.25)] {
            let i = (seg * 200.0) as usize;
            assert!(v[franja][i] > 200, "{franja}: {}", v[franja][i]);
            for otra in (0..3).filter(|o| *o != franja) {
                assert!(v[otra][i] < 40, "{otra} se cuela en {franja}: {}", v[otra][i]);
            }
            // El golpe empieza y termina donde es.
            assert!(v[franja][i + 100] < 20 && v[franja][(seg * 200.0) as usize - 45] > 150);
        }
    }
}
