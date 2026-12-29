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

    /// Onda detallada para la pantalla: (todo, graves), `por_seg` puntos por segundo.
    pub fn onda(&self, por_seg: u32) -> (Vec<u8>, Vec<u8>) {
        let paso = (self.rate / por_seg).max(1) as usize;
        let k = 1.0 - (-std::f32::consts::TAU * 160.0 / self.rate as f32).exp();
        let mut g = 0.0f32;
        let puntos: Vec<(f32, f32)> = self
            .pcm
            .chunks(paso)
            .map(|b| {
                b.iter().fold((0.0f32, 0.0f32), |(t, gr), s| {
                    let x = (s[0] as f32 + s[1] as f32) * 0.5;
                    g += k * (x - g);
                    (t.max(x.abs()), gr.max(g.abs()))
                })
            })
            .collect();
        let max = puntos.iter().fold(1.0f32, |m, p| m.max(p.0));
        let a_u8 = |x: f32| (x / max * 255.0).min(255.0) as u8;
        (puntos.iter().map(|p| a_u8(p.0)).collect(), puntos.iter().map(|p| a_u8(p.1)).collect())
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
        .map_err(|e| format!("formato no reconocido: {e}"))?;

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
            }
            Err(Error::DecodeError(_) | Error::IoError(_)) => continue,
            Err(_) => break,
        }
    }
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
