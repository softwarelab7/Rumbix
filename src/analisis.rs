//! Análisis de cada canción: BPM, posición de los golpes, tonalidad, energía y puntos de mezcla.

use std::f32::consts::TAU;
use std::path::Path;
use std::sync::Arc;

use rustfft::{Fft, FftPlanner, num_complex::Complex};
use serde::{Deserialize, Serialize};

use crate::audio;

pub const BPM_MIN: f32 = 70.0;
pub const BPM_MAX: f32 = 180.0;

/// Cada cuántos segundos se mide la posición de un golpe.
const PASO_GOLPES: f32 = 10.0;

/// Sube cuando el análisis cambia, para repetirlo en bibliotecas guardadas con una versión vieja.
pub const VERSION: u32 = 4;

const RATE_OBJETIVO: u32 = 11_025;
const N_GOLPE: usize = 1024;
const SALTO: usize = 128;
const N_TONO: usize = 8192;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tonalidad {
    /// 0 = Do, 1 = Do#, … 11 = Si
    pub nota: u8,
    pub menor: bool,
}

impl Tonalidad {
    /// Posición en la rueda de Camelot, 1 a 12.
    pub fn numero(self) -> u8 {
        let mayor = if self.menor { (self.nota + 3) % 12 } else { self.nota };
        (mayor * 7 + 7) % 12 + 1
    }
    pub fn camelot(self) -> String {
        format!("{}{}", self.numero(), if self.menor { 'A' } else { 'B' })
    }
    pub fn nombre(self) -> String {
        const N: [&str; 12] =
            ["Do", "Do#", "Re", "Mib", "Mi", "Fa", "Fa#", "Sol", "Lab", "La", "Sib", "Si"];
        format!("{} {}", N[self.nota as usize], if self.menor { "menor" } else { "mayor" })
    }
}

/// Comienzo de un bloque musical (casi siempre de 16 golpes).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Frase {
    pub t: f32,
    /// 0 a 1: qué tanto cambia la música ahí. Un coro que entra o termina queda cerca de 1.
    pub fuerza: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Analisis {
    pub bpm: f32,
    /// Todos los golpes, uno por uno: el tempo puede moverse a lo largo de la canción.
    pub golpes: Vec<f32>,
    #[serde(default)]
    pub frases: Vec<Frase>,
    pub tonalidad: Tonalidad,
    /// 1 (suave) a 10 (a tope)
    pub energia: f32,
    /// Dónde empieza y termina la música de verdad, sin silencios ni la cola del final.
    pub inicio: f32,
    pub fin: f32,
    /// Comienzo de los 30 segundos más intensos.
    pub climax: f32,
    /// Ganancia para que todas suenen a un volumen parecido.
    pub ganancia: f32,
    pub onda: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cancion {
    pub ruta: String,
    pub modificado: u64,
    #[serde(default)]
    pub version: u32,
    /// Identifica el contenido del archivo, para reconocer copias en otra carpeta.
    #[serde(default)]
    pub huella: u64,
    pub titulo: String,
    pub artista: String,
    pub duracion: f32,
    /// Género escrito en el archivo. `None`: todavía no se ha mirado.
    #[serde(default)]
    pub genero: Option<String>,
    /// Qué tiene malo el archivo: incompleto, con pedazos dañados.
    #[serde(default)]
    pub falla: Option<String>,
    pub a: Analisis,
}

pub fn fecha_modificado(ruta: &Path) -> u64 {
    std::fs::metadata(ruta)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// Resumen del archivo: tamaño y tres pedazos. Basta para reconocer una copia sin leerla toda.
pub fn huella(ruta: &Path) -> u64 {
    use std::io::{Read, Seek, SeekFrom};
    const PEDAZO: u64 = 64 * 1024;
    let leer = || -> std::io::Result<u64> {
        let mut f = std::fs::File::open(ruta)?;
        let largo = f.metadata()?.len();
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut mezclar = |bytes: &[u8]| {
            for b in bytes {
                h = (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3);
            }
        };
        mezclar(&largo.to_le_bytes());
        let mut buf = Vec::new();
        for desde in [0, largo / 2, largo.saturating_sub(PEDAZO)] {
            f.seek(SeekFrom::Start(desde))?;
            buf.clear();
            f.by_ref().take(PEDAZO).read_to_end(&mut buf)?;
            mezclar(&buf);
        }
        Ok(h.max(1))
    };
    leer().unwrap_or(0)
}

/// Quita la basura de las descargas: "Era Mentira(MP3_160K)" → "Era Mentira".
fn limpiar(s: &str) -> String {
    let mut s = s.trim();
    while let Some((antes, resto)) = s.rsplit_once('(') {
        let Some(dentro) = resto.strip_suffix(')') else { break };
        let d = dentro.to_uppercase();
        let calidad = d.trim_start_matches("MP3").trim_start_matches(['_', ' ', '-']).trim_end_matches("KBPS").trim_end_matches('K');
        let es_calidad = d == "MP3" || (2..=3).contains(&calidad.len()) && calidad.chars().all(|c| c.is_ascii_digit());
        if !es_calidad || antes.trim().is_empty() {
            break;
        }
        s = antes.trim_end();
    }
    if s.contains(' ') { s.to_string() } else { s.replace('_', " ").trim().to_string() }
}

/// (artista, título) a partir de "03 - Artista - Título(MP3_160K)".
fn partir_nombre(nombre: &str) -> (String, String) {
    let n = limpiar(nombre);
    let n = match n.split_once(" - ") {
        Some((a, t)) if a.trim().chars().all(|c| c.is_ascii_digit()) => t.trim().to_string(),
        _ => n,
    };
    match n.split_once(" - ") {
        Some((a, t)) => (a.trim().to_string(), t.trim().to_string()),
        None => (String::new(), n),
    }
}

pub fn analizar_archivo(ruta: &Path) -> Result<Cancion, String> {
    // Se pasa a mono y se baja la frecuencia promediando grupos de muestras.
    let mut mono: Vec<f32> = Vec::new();
    let (mut suma, mut cuantas, mut factor, mut rate) = (0.0f32, 0u32, 1u32, 0u32);
    let mut medidor: Option<(usize, ebur128::EbuR128)> = None;
    let etiquetas = audio::recorrer(ruta, |bloque, canales, r| {
        let m = medidor.get_or_insert_with(|| {
            use ebur128::{EbuR128, Mode};
            let c = canales.clamp(1, 8) as u32;
            (canales, EbuR128::new(c, r, Mode::I | Mode::SAMPLE_PEAK).unwrap_or_else(|_| EbuR128::new(2, 48000, Mode::I | Mode::SAMPLE_PEAK).unwrap()))
        });
        if m.0 == canales && m.1.channels() as usize == canales {
            let _ = m.1.add_frames_f32(bloque);
        }
        rate = r;
        factor = (r as f32 / RATE_OBJETIVO as f32).round().max(1.0) as u32;
        for cuadro in bloque.chunks_exact(canales) {
            suma += cuadro.iter().sum::<f32>() / canales as f32;
            cuantas += 1;
            if cuantas == factor {
                mono.push(suma / factor as f32);
                suma = 0.0;
                cuantas = 0;
            }
        }
    })?;
    let sr = rate as f32 / factor as f32;
    let mut a = analizar(&mono, sr)?;
    if let Some(g) = medidor.and_then(|(_, m)| parejo(&m)) {
        a.ganancia = g;
    }

    // Sin etiquetas se usa el nombre del archivo, que suele ser "Artista - Título".
    let nombre = ruta.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (art, tit) = partir_nombre(&nombre);
    let no_vacio = |s: Option<String>| s.map(|s| limpiar(&s)).filter(|s| !s.is_empty());
    Ok(Cancion {
        ruta: ruta.to_string_lossy().into_owned(),
        modificado: fecha_modificado(ruta),
        version: VERSION,
        huella: huella(ruta),
        titulo: no_vacio(etiquetas.titulo).unwrap_or(tit),
        artista: no_vacio(etiquetas.artista).unwrap_or(art),
        duracion: mono.len() as f32 / sr,
        genero: Some(etiquetas.genero.unwrap_or_default()),
        falla: etiquetas.falla,
        a,
    })
}

/// Cuánto subir o bajar para que todas suenen igual de fuerte al oído (norma EBU R128, -14 LUFS).
fn parejo(m: &ebur128::EbuR128) -> Option<f32> {
    let fuerza = m.loudness_global().ok().filter(|x| x.is_finite() && *x > -60.0)?;
    let pico = (0..m.channels()).filter_map(|c| m.sample_peak(c).ok()).fold(0.0f64, f64::max).max(0.05);
    let g = 10f64.powf((-14.0 - fuerza) / 20.0);
    // A una muy bajita no se la sube tanto que los golpes se revienten.
    Some(g.min(1.35 / pico).clamp(0.25, 4.0) as f32)
}

pub fn analizar(mono: &[f32], sr: f32) -> Result<Analisis, String> {
    let duracion = mono.len() as f32 / sr;
    if duracion < 10.0 {
        return Err("dura menos de 10 segundos".into());
    }

    // --- Volumen por bloques de 0,1 s ---
    let bloque = (sr / 10.0) as usize;
    let rms: Vec<f32> = mono
        .chunks(bloque)
        .map(|b| (b.iter().map(|x| x * x).sum::<f32>() / b.len() as f32).sqrt())
        .collect();
    let mut orden = rms.clone();
    orden.sort_by(f32::total_cmp);
    let mediana = orden[orden.len() / 2];
    if mediana < 1e-4 {
        return Err("casi todo es silencio".into());
    }
    let suave = suavizar(&rms, 5);
    let seg = bloque as f32 / sr;
    let inicio = rms.iter().position(|&r| r > mediana * 0.08).unwrap_or(0) as f32 * seg;
    let fin = suave
        .iter()
        .rposition(|&r| r > mediana * 0.35)
        .map_or(duracion, |i| ((i + 1) as f32 * seg).min(duracion));

    let ventana = (30.0 / seg) as usize;
    let climax = if rms.len() > ventana * 2 {
        let mut s: f32 = rms[..ventana].iter().sum();
        let (mut mejor, mut donde) = (s, 0);
        // No se busca en el último minuto para que siempre quede canción por delante.
        let tope = rms.len().saturating_sub(ventana * 2);
        for i in 0..tope {
            s += rms[i + ventana] - rms[i];
            if s > mejor * 1.001 {
                (mejor, donde) = (s, i + 1);
            }
        }
        donde as f32 * seg
    } else {
        inicio
    };

    // Volumen de las partes fuertes (percentil 75).
    let fuerte = orden[orden.len() * 3 / 4];
    let db = 20.0 * fuerte.log10();
    let ganancia = 10f32.powf((-14.0 - db) / 20.0).clamp(0.4, 2.5);

    // --- Golpes y tempo ---
    let (todo, graves, fps) = golpes(mono, sr);
    let bpm = tempo(&todo, fps);
    let mezcla: Vec<f32> = todo.iter().zip(&graves).map(|(t, g)| 0.5 * t + g).collect();
    let local = tempo_local(&todo, fps, bpm);
    let (bpm, golpes) = match local {
        // Tocada por músicos: el tempo se mueve y hay que seguirlo golpe a golpe.
        Some(curva) => {
            let mut o = curva.clone();
            o.sort_by(f32::total_cmp);
            (o[o.len() / 2], seguir(&mezcla, fps, &curva, duracion))
        }
        None => (bpm, pulso(&anclas(&mezcla, fps, bpm, duracion), bpm, duracion)),
    };
    let frases = frases(mono, sr, &golpes, inicio, fin);

    let limite = 1.5 * todo.iter().sum::<f32>() / todo.len() as f32;
    let ataques = todo.windows(3).filter(|w| w[1] > w[0] && w[1] >= w[2] && w[1] > limite).count();
    let densidad = (ataques as f32 / duracion / 7.0).min(1.0);
    let volumen = ((db + 28.0) / 20.0).clamp(0.0, 1.0);
    let energia = 1.0 + 9.0 * (0.6 * volumen + 0.4 * densidad);

    // --- Dibujo de la onda ---
    let paso = (mono.len() / 500).max(1);
    let picos: Vec<f32> =
        mono.chunks(paso).map(|b| b.iter().fold(0.0f32, |m, x| m.max(x.abs()))).collect();
    let max = picos.iter().fold(1e-6f32, |m, &x| m.max(x));
    let onda = picos.iter().map(|p| (p / max * 255.0) as u8).collect();

    Ok(Analisis {
        bpm,
        golpes,
        frases,
        tonalidad: tonalidad(mono, sr),
        energia,
        inicio,
        fin,
        climax,
        ganancia,
        onda,
    })
}

fn suavizar(v: &[f32], radio: usize) -> Vec<f32> {
    let mut acum = vec![0.0f64; v.len() + 1];
    for (i, x) in v.iter().enumerate() {
        acum[i + 1] = acum[i] + *x as f64;
    }
    (0..v.len())
        .map(|i| {
            let (a, b) = (i.saturating_sub(radio), (i + radio + 1).min(v.len()));
            ((acum[b] - acum[a]) / (b - a) as f64) as f32
        })
        .collect()
}

fn hann(n: usize) -> Vec<f32> {
    (0..n).map(|i| 0.5 - 0.5 * (TAU * i as f32 / n as f32).cos()).collect()
}

/// Curvas de "aquí entró un golpe": una con todo el espectro y otra solo con graves (bombo).
fn golpes(x: &[f32], sr: f32) -> (Vec<f32>, Vec<f32>, f32) {
    let fft: Arc<dyn Fft<f32>> = FftPlanner::new().plan_fft_forward(N_GOLPE);
    let hann = hann(N_GOLPE);
    let grave_hasta = (160.0 * N_GOLPE as f32 / sr) as usize;
    let mut antes = vec![0.0f32; N_GOLPE / 2];
    let mut buf = vec![Complex::default(); N_GOLPE];
    let (mut todo, mut graves) = (Vec::new(), Vec::new());
    let cuadros = (x.len() - N_GOLPE) / SALTO;
    for i in 0..cuadros {
        for (j, b) in buf.iter_mut().enumerate() {
            *b = Complex::new(x[i * SALTO + j] * hann[j], 0.0);
        }
        fft.process(&mut buf);
        let (mut t, mut g) = (0.0, 0.0);
        for k in 1..N_GOLPE / 2 {
            let m = (1.0 + buf[k].norm()).ln();
            let sube = (m - antes[k]).max(0.0);
            antes[k] = m;
            t += sube;
            if k <= grave_hasta {
                g += sube;
            }
        }
        if i == 0 {
            (t, g) = (0.0, 0.0);
        }
        todo.push(t);
        graves.push(g);
    }
    let fps = sr / SALTO as f32;
    let limpiar = |v: Vec<f32>| {
        let media = suavizar(&v, (fps * 0.4) as usize);
        let r: Vec<f32> = v.iter().zip(&media).map(|(a, m)| (a - m).max(0.0)).collect();
        let prom = r.iter().sum::<f32>() / r.len() as f32 + 1e-9;
        r.iter().map(|x| (x / prom).min(12.0)).collect::<Vec<_>>()
    };
    (limpiar(todo), limpiar(graves), fps)
}

fn en(v: &[f32], pos: f32) -> f32 {
    let i = pos as usize;
    if pos < 0.0 || i + 1 >= v.len() {
        return 0.0;
    }
    let f = pos - i as f32;
    v[i] * (1.0 - f) + v[i + 1] * f
}

fn tempo(env: &[f32], fps: f32) -> f32 {
    // Autocorrelación: ¿cada cuánto se repite el patrón de golpes?
    let n = (env.len() * 2).next_power_of_two();
    let mut plan = FftPlanner::new();
    let media = env.iter().sum::<f32>() / env.len() as f32;
    let mut b: Vec<Complex<f32>> = env.iter().map(|x| Complex::new(x - media, 0.0)).collect();
    b.resize(n, Complex::default());
    plan.plan_fft_forward(n).process(&mut b);
    b.iter_mut().for_each(|c| *c = Complex::new(c.norm_sqr(), 0.0));
    plan.plan_fft_inverse(n).process(&mut b);
    let ac: Vec<f32> = b[..env.len().min((fps * 8.0) as usize)].iter().map(|c| c.re).collect();

    // Los ritmos cruzados (vallenato, salsa, reguetón) repiten casi todo cada pocas semicorcheas.
    // Se resta ese fondo parejo para que cuente lo que sobresale: el pulso y el compás.
    let zona = &ac[(fps * 0.3) as usize..];
    let fondo = zona.iter().sum::<f32>() / zona.len() as f32;

    // El pulso verdadero coincide en 1, 2, 3… 8 repeticiones; los falsos solo en algunas.
    let mut mejor = (f32::MIN, 120.0);
    let mut bpm = BPM_MIN;
    while bpm <= BPM_MAX {
        let lag = 60.0 / bpm * fps;
        let peine: f32 = (1..=8).map(|k| en(&ac, lag * k as f32) - fondo).sum();
        let octavas = (bpm / 115.0).log2() / 1.1;
        let puntos = peine * (-0.5 * octavas * octavas).exp();
        if puntos > mejor.0 {
            mejor = (puntos, bpm);
        }
        bpm *= 1.002;
    }

    // Ajuste fino: se busca la frecuencia exacta en tramos largos de la canción.
    let tramo = (fps * 45.0) as usize;
    let base = mejor.1;
    let mut fino = (f32::MIN, base);
    for paso in -100..=100 {
        let bpm = base * (1.0 + paso as f32 * 0.0002);
        let mut total = 0.0;
        for t in env.chunks(tramo).filter(|t| t.len() * 2 > tramo || env.len() < tramo) {
            for arm in [1.0, 2.0, 4.0] {
                let giro = Complex::from_polar(1.0f64, (TAU * arm * bpm / 60.0 / fps) as f64);
                let (mut fase, mut s) = (Complex::new(1.0f64, 0.0), Complex::new(0.0f64, 0.0));
                for x in t {
                    s += fase * *x as f64;
                    fase *= giro;
                }
                total += s.norm_sqr() as f32;
            }
        }
        if total > fino.0 {
            fino = (total, bpm);
        }
    }
    fino.1
}

/// Busca, en ventanas de 20 s, en qué instante exacto cae un golpe.
fn anclas(env: &[f32], fps: f32, bpm: f32, duracion: f32) -> Vec<f32> {
    let periodo = 60.0 / bpm * fps;
    let centro = N_GOLPE as f32 / 2.0 / SALTO as f32;
    let n = (duracion / PASO_GOLPES).ceil() as usize;
    (0..n)
        .map(|i| {
            let medio = (i as f32 + 0.5) * PASO_GOLPES * fps;
            let desde = (medio - 10.0 * fps).max(0.0).min((env.len() as f32 - 20.0 * fps).max(0.0));
            let cuantos = (20.0 * fps / periodo) as usize;
            let mut mejor = (f32::MIN, 0.0);
            for p in 0..96 {
                let f = desde + periodo * p as f32 / 96.0;
                let s: f32 = (0..cuantos).map(|k| en(env, f + k as f32 * periodo)).sum();
                if s > mejor.0 {
                    mejor = (s, f);
                }
            }
            (mejor.1 + centro) / fps
        })
        .collect()
}

/// Cada cuántos segundos se mide el tempo local.
const PASO_TEMPO: f32 = 4.0;

/// BPM a lo largo de la canción, o None si es constante (hecha con máquina o con metrónomo).
fn tempo_local(env: &[f32], fps: f32, bpm: f32) -> Option<Vec<f32>> {
    const N: usize = 81;
    let cand: [f32; N] = std::array::from_fn(|i| bpm * (0.92 + 0.002 * i as f32));
    let medio = (6.0 * fps) as usize;
    let n = (env.len() as f32 / fps / PASO_TEMPO) as usize;
    if n < 4 {
        return None;
    }
    let puntos: Vec<[f32; N]> = (0..n)
        .map(|v| {
            let c = ((v as f32 + 0.5) * PASO_TEMPO * fps) as usize;
            let t = &env[c.saturating_sub(medio)..(c + medio).min(env.len())];
            let p: [f32; N] = std::array::from_fn(|i| {
                [1.0f32, 2.0, 4.0]
                    .iter()
                    .map(|arm| {
                        let giro = Complex::from_polar(1.0f64, (TAU * arm * cand[i] / 60.0 / fps) as f64);
                        let (mut f, mut s) = (Complex::new(1.0f64, 0.0), Complex::new(0.0f64, 0.0));
                        for x in t {
                            s += f * *x as f64;
                            f *= giro;
                        }
                        s.norm_sqr() as f32
                    })
                    .sum()
            });
            let max = p.iter().fold(1e-9f32, |a, &b| a.max(b));
            p.map(|x| x / max)
        })
        .collect();
    // El tempo de una banda se mueve de a poco: se busca el camino más suave que explique los golpes.
    let mut total = puntos[0];
    let mut previo: Vec<[usize; N]> = vec![];
    for p in &puntos[1..] {
        let mut de = [0; N];
        let nuevo: [f32; N] = std::array::from_fn(|i| {
            let (s, j) = (0..N)
                .map(|j| (total[j] - 0.04 * i.abs_diff(j) as f32, j))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap();
            de[i] = j;
            s + p[i]
        });
        total = nuevo;
        previo.push(de);
    }
    let mut i = (0..N).max_by(|&a, &b| total[a].total_cmp(&total[b])).unwrap();
    let mut curva = vec![cand[i]];
    for de in previo.iter().rev() {
        i = de[i];
        curva.push(cand[i]);
    }
    curva.reverse();
    let curva = suavizar(&curva, 1);
    let mut o = curva.clone();
    o.sort_by(f32::total_cmp);
    let varia = (o[(n - 1) * 9 / 10] - o[n / 10]) / bpm;
    (varia > 0.006).then_some(curva)
}

/// Sigue los golpes uno por uno: cada uno cae en un ataque y a la distancia que pide el tempo local.
fn seguir(env: &[f32], fps: f32, curva: &[f32], duracion: f32) -> Vec<f32> {
    let n = env.len();
    let suave: Vec<f32> = (0..n)
        .map(|i| 0.25 * env[i.saturating_sub(1)] + 0.5 * env[i] + 0.25 * env[(i + 1).min(n - 1)])
        .collect();
    let media = suave.iter().sum::<f32>() / n as f32;
    let desv = (suave.iter().map(|x| (x - media).powi(2)).sum::<f32>() / n as f32).sqrt().max(1e-6);
    let periodo = |i: usize| {
        let x = (i as f32 / fps / PASO_TEMPO - 0.5).clamp(0.0, (curva.len() - 1) as f32);
        let (a, f) = (x as usize, x.fract());
        60.0 * fps / (curva[a] * (1.0 - f) + curva[(a + 1).min(curva.len() - 1)] * f)
    };
    let mut total = vec![0.0f32; n];
    let mut previo = vec![usize::MAX; n];
    for i in 0..n {
        let p = periodo(i);
        let mut mejor = (0.0, usize::MAX);
        for g in (p * 0.85) as usize..=(p * 1.15) as usize {
            if g > i {
                break;
            }
            let s = total[i - g] - 300.0 * (g as f32 / p).ln().powi(2);
            if s > mejor.0 {
                mejor = (s, i - g);
            }
        }
        (total[i], previo[i]) = (mejor.0 + suave[i] / desv, mejor.1);
    }
    let cola = n.saturating_sub((periodo(n - 1) * 1.5) as usize);
    let mut i = (cola..n).max_by(|&a, &b| total[a].total_cmp(&total[b])).unwrap();
    let mut v = vec![];
    while i != usize::MAX {
        v.push(i as f32);
        i = previo[i];
    }
    v.reverse();
    // Un músico no es exacto y la medida tampoco: cada golpe se ajusta a la recta de sus vecinos.
    let centro = N_GOLPE as f32 / 2.0 / SALTO as f32;
    let mut g: Vec<f32> = (0..v.len())
        .map(|k| {
            let (a, b) = (k.saturating_sub(4), (k + 5).min(v.len()));
            let m = (b - a) as f32;
            let (mx, my) = ((a + b - 1) as f32 / 2.0, v[a..b].iter().sum::<f32>() / m);
            let (mut xy, mut xx) = (0.0, 0.0);
            for (j, y) in v[a..b].iter().enumerate() {
                let x = (a + j) as f32 - mx;
                xy += x * (y - my);
                xx += x * x;
            }
            (my + if xx > 0.0 { xy / xx } else { 0.0 } * (k as f32 - mx) + centro) / fps
        })
        .collect();
    // Se completa hasta las puntas.
    let (p0, p1) = (periodo(0) / fps, periodo(n - 1) / fps);
    let mut antes = vec![];
    let mut t = g[0] - p0;
    while t >= 0.0 {
        antes.push(t);
        t -= p0;
    }
    antes.reverse();
    antes.append(&mut g);
    while antes[antes.len() - 1] + p1 < duracion {
        antes.push(antes[antes.len() - 1] + p1);
    }
    antes
}

/// Une los golpes sueltos en una sola fila continua, uno por uno, de principio a fin.
fn pulso(anclas: &[f32], bpm: f32, duracion: f32) -> Vec<f32> {
    let per = 60.0 / bpm;
    let error = |t: f32, i: usize| (t - anclas[i] + per / 2.0).rem_euclid(per) - per / 2.0;
    let tramo = |t: f32| ((t / PASO_GOLPES).max(0.0) as usize).min(anclas.len() - 1);
    // En algún tramo el contratiempo pudo ganarle al golpe: se parte del que más vecinos confirman.
    let base = (0..anclas.len())
        .max_by_key(|&i| {
            (0..anclas.len()).filter(|&j| j.abs_diff(i) <= 6 && error(anclas[i], j).abs() < per * 0.2).count()
        })
        .unwrap_or(0);
    let caminar = |sentido: f32| {
        let mut t = anclas[base];
        let mut v = vec![];
        while (0.0..duracion).contains(&t) {
            v.push(t);
            t += per * sentido;
            let e = error(t, tramo(t));
            if e.abs() < per * 0.2 {
                t -= e * 0.3;
            }
        }
        v
    };
    let mut v = caminar(-1.0);
    v.reverse();
    v.pop();
    v.extend(caminar(1.0));
    if v.is_empty() { vec![anclas[base]] } else { v }
}

/// Encuentra dónde empieza cada bloque: donde cambian los instrumentos o el acorde,
/// prefiriendo que los bloques midan 16 golpes.
fn frases(x: &[f32], sr: f32, pulso: &[f32], inicio: f32, fin: f32) -> Vec<Frase> {
    const N: usize = 2048;
    const BANDAS: usize = 8;
    const D: usize = BANDAS + 12;
    let golpes: Vec<f32> =
        pulso.iter().copied().filter(|&t| t >= inicio - 0.1 && t + 60.0 / 70.0 < fin).collect();
    let n = golpes.len();
    if n < 24 {
        return vec![];
    }

    // Qué suena en cada golpe: volumen por bandas y notas.
    let fft = FftPlanner::new().plan_fft_forward(N);
    let hann = hann(N);
    let mut buf = vec![Complex::default(); N];
    let hz = sr / N as f32;
    let per = (golpes[n - 1] - golpes[0]) / (n - 1) as f32;
    let mut m: Vec<[f32; D]> = Vec::with_capacity(n);
    for &t in &golpes {
        let mut v = [0.0f32; D];
        for parte in 0..4 {
            let i0 = ((t + per * (parte as f32 + 0.5) / 4.0) * sr) as isize - N as isize / 2;
            for (j, b) in buf.iter_mut().enumerate() {
                let i = i0 + j as isize;
                let s = if i >= 0 { x.get(i as usize).copied().unwrap_or(0.0) } else { 0.0 };
                *b = Complex::new(s * hann[j], 0.0);
            }
            fft.process(&mut buf);
            for (k, c) in buf.iter().enumerate().take(N / 2).skip(6) {
                let f = k as f32 * hz;
                let e = c.norm_sqr();
                let banda = ((f / 32.0).log2() * BANDAS as f32 / 7.5) as usize;
                v[banda.min(BANDAS - 1)] += e;
                if (180.0..1500.0).contains(&f) {
                    let nota = (69.0 + 12.0 * (f / 440.0).log2()).round() as i32;
                    v[BANDAS + nota.rem_euclid(12) as usize] += e.sqrt();
                }
            }
        }
        v[..BANDAS].iter_mut().for_each(|e| *e = (*e + 1e-3).ln());
        let s = v[BANDAS..].iter().map(|a| a * a).sum::<f32>().sqrt() + 1e-3;
        v[BANDAS..].iter_mut().for_each(|a| *a = *a / s * 1.5);
        m.push(v);
    }
    // Cada banda se compara con su propia variación; un piso evita inflar bandas quietas.
    for k in 0..BANDAS {
        let media = m.iter().map(|v| v[k]).sum::<f32>() / n as f32;
        let desv = (m.iter().map(|v| (v[k] - media).powi(2)).sum::<f32>() / n as f32).sqrt().max(0.3);
        m.iter_mut().for_each(|v| v[k] = (v[k] - media) / desv);
    }

    let cambio = |b: usize, ancho: usize, dims: std::ops::Range<usize>| -> f32 {
        let (a0, b1) = (b.saturating_sub(ancho), (b + ancho).min(n));
        if b - a0 < 2 || b1 - b < 2 {
            return 0.0;
        }
        let media = |r: std::ops::Range<usize>, k: usize| {
            let l = r.len() as f32;
            m[r].iter().map(|v| v[k]).sum::<f32>() / l
        };
        // Cerca de los extremos hay menos golpes para comparar: vale menos.
        let confianza = ((b - a0).min(b1 - b) as f32 / ancho as f32).sqrt();
        confianza * dims.map(|k| (media(b..b1, k) - media(a0..b, k)).powi(2)).sum::<f32>().sqrt()
    };
    let normal = |v: Vec<f32>| {
        // Se usa casi el máximo, para que un solo salto enorme no aplaste a los demás.
        let mut o = v.clone();
        o.sort_by(f32::total_cmp);
        let alto = o[o.len() * 98 / 100].max(1e-6);
        v.into_iter().map(|x| (x / alto).min(1.0)).collect::<Vec<_>>()
    };
    // Con 16 golpes a cada lado la vuelta de acordes se cancela y queda solo el cambio de sección.
    let largo = normal((0..n).map(|b| cambio(b, 16, 0..D)).collect());
    let corto = normal((0..n).map(|b| cambio(b, 2, 0..D)).collect());
    let acorde = normal((0..n).map(|b| cambio(b, 2, BANDAS..D)).collect());
    let mut puntos: Vec<f32> = (0..n)
        .map(|b| {
            // La música casi siempre arranca al comienzo de un bloque.
            let arranque = if b == 0 { 0.8 } else { 0.0 };
            2.0 * largo[b] * largo[b] + 0.5 * corto[b] + 0.35 * acorde[b] + arranque
        })
        .collect();
    // Restar el promedio evita que salga a cuenta meter bloques de más.
    let media = puntos.iter().sum::<f32>() / n as f32;
    puntos.iter_mut().for_each(|p| *p -= media);

    // El mejor camino de comienzo a comienzo: suma cambios y castiga bloques de tamaño raro.
    const TAMANOS: [(usize, f32); 8] =
        [(16, 0.0), (32, 0.3), (8, 1.2), (24, 1.4), (12, 1.8), (20, 1.8), (4, 2.2), (28, 2.2)];
    let mut total = vec![f32::MIN; n];
    let mut previo = vec![usize::MAX; n];
    for b in 0..n {
        if b < 16 {
            total[b] = puntos[b];
        }
        for (g, costo) in TAMANOS {
            if b >= g && total[b - g] > f32::MIN {
                let s = total[b - g] + puntos[b] - costo;
                if s > total[b] {
                    (total[b], previo[b]) = (s, b - g);
                }
            }
        }
    }
    let mut b = (n.saturating_sub(16)..n).max_by(|&a, &b| total[a].total_cmp(&total[b])).unwrap();
    let mut v = vec![];
    while b != usize::MAX {
        v.push(Frase { t: golpes[b], fuerza: largo[b] });
        b = previo[b];
    }
    v.reverse();
    v
}

fn tonalidad(x: &[f32], sr: f32) -> Tonalidad {
    // Perfiles de Sha'ath (KeyFinder): cuánto pesa cada nota en una tonalidad mayor o menor.
    const MAYOR: [f32; 12] = [6.6, 2.0, 3.5, 2.3, 4.6, 4.0, 2.5, 5.2, 2.4, 3.7, 2.3, 3.4];
    const MENOR: [f32; 12] = [6.5, 2.7, 3.5, 5.4, 2.6, 3.5, 2.5, 5.2, 4.0, 2.7, 4.3, 3.2];

    let fft = FftPlanner::new().plan_fft_forward(N_TONO);
    let hann = hann(N_TONO);
    let hz = sr / N_TONO as f32;
    let (desde, hasta) = ((90.0 / hz) as usize, (1000.0 / hz) as usize);
    let mut notas: Vec<(f32, f32)> = Vec::new();
    let mut buf = vec![Complex::default(); N_TONO];
    let mut i = 0;
    while i + N_TONO <= x.len() {
        for (j, b) in buf.iter_mut().enumerate() {
            *b = Complex::new(x[i + j] * hann[j], 0.0);
        }
        fft.process(&mut buf);
        let m: Vec<f32> = buf[..hasta + 2].iter().map(|c| c.norm()).collect();
        let max = m[desde..].iter().fold(1e-6f32, |a, &b| a.max(b));
        for k in desde.max(1)..=hasta {
            // Solo picos claros: así la percusión ensucia menos.
            if m[k] > m[k - 1] && m[k] >= m[k + 1] && m[k] > max * 0.05 {
                let d = 0.5 * (m[k - 1] - m[k + 1]) / (m[k - 1] - 2.0 * m[k] + m[k + 1] - 1e-9);
                let f = (k as f32 + d) * hz;
                notas.push((69.0 + 12.0 * (f / 440.0).log2(), (m[k] / max).sqrt()));
            }
        }
        i += N_TONO / 2;
    }
    // Muchas grabaciones no están afinadas exactamente a 440 Hz: se mide el corrimiento.
    let (s, c) = notas.iter().fold((0.0, 0.0), |(s, c), (n, p)| {
        (s + p * (TAU * n).sin(), c + p * (TAU * n).cos())
    });
    let desafine = s.atan2(c) / TAU;
    let mut croma = [0.0f32; 12];
    for (n, p) in notas {
        croma[((n - desafine).round() as i32).rem_euclid(12) as usize] += p;
    }

    let mut mejor = (f32::MIN, Tonalidad { nota: 0, menor: false });
    for (perfil, menor) in [(MAYOR, false), (MENOR, true)] {
        for nota in 0..12 {
            let girado: [f32; 12] = std::array::from_fn(|i| perfil[(i + 12 - nota) % 12]);
            let r = correlacion(&croma, &girado);
            if r > mejor.0 {
                mejor = (r, Tonalidad { nota: nota as u8, menor });
            }
        }
    }
    mejor.1
}

fn correlacion(a: &[f32; 12], b: &[f32; 12]) -> f32 {
    let (ma, mb) = (a.iter().sum::<f32>() / 12.0, b.iter().sum::<f32>() / 12.0);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for i in 0..12 {
        let (x, y) = (a[i] - ma, b[i] - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    ab / (aa * bb).sqrt().max(1e-9)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_bajita_y_una_dura_quedan_iguales() {
        let mide = |v: f32| {
            let mut m = ebur128::EbuR128::new(2, 44100, ebur128::Mode::I | ebur128::Mode::SAMPLE_PEAK).unwrap();
            let x: Vec<f32> = (0..44100 * 8).flat_map(|i| [(i as f32 * 0.09).sin() * v; 2]).collect();
            m.add_frames_f32(&x).unwrap();
            parejo(&m).unwrap() * v
        };
        let (a, b) = (mide(0.08), mide(0.8));
        assert!((a / b - 1.0).abs() < 0.03, "{a} y {b}");
    }

    /// Bloques de 32 golpes con instrumentos que entran y salen, después de `antes` golpes de entrada.
    #[test]
    fn encuentra_las_frases() {
        for (bpm, antes) in [(100.0f32, 0usize), (124.0, 3), (95.0, 6), (140.0, 8)] {
            let (sr, per) = (11025.0f32, 60.0 / bpm);
            let golpes = antes + 32 * 5;
            let x: Vec<f32> = (0..(golpes as f32 * per * sr) as usize)
                .map(|i| {
                    let t = i as f32 / sr;
                    let g = (t / per) as usize;
                    let en = t - g as f32 * per;
                    let tono = |f: f32| (TAU * f * t).sin();
                    let bombo = (TAU * 60.0 * en).sin() * (-en * 18.0).exp();
                    if g < antes {
                        return 0.5 * bombo;
                    }
                    let g = g - antes;
                    let acorde = [1.0, 1.335, 1.5, 1.335][g / 4 % 4];
                    let voz = 0.1 * (tono(262.0 * acorde) + tono(330.0 * acorde));
                    let coro = 0.12 * (tono(784.0 * acorde) + tono(1046.0 * acorde));
                    match g / 32 % 2 {
                        0 => 0.7 * bombo + voz,
                        _ => 0.7 * bombo + voz + coro,
                    }
                })
                .collect();
            let a = analizar(&x, sr).unwrap();
            let primero = antes as f32 * per;
            let bloque = 16.0 * per;
            let bien = a.frases.iter().filter(|f| f.t > primero - 0.2).all(|f| {
                let k = ((f.t - primero) / bloque).round();
                (f.t - primero - k * bloque).abs() < 0.08
            });
            assert!(a.frases.len() >= 5 && bien, "{bpm} BPM, entrada {antes}: {:?}", a.frases);
        }
    }

    /// Una banda que acelera de 139 a 146 y afloja: los golpes deben seguirla.
    #[test]
    fn sigue_un_tempo_que_se_mueve() {
        let sr = 11025.0f32;
        let (mut t, mut reales) = (0.4f32, vec![]);
        while t < 118.0 {
            reales.push(t);
            t += 60.0 / (142.5 - 3.5 * (t / 60.0 * std::f32::consts::PI).cos());
        }
        let mut x: Vec<f32> = (0..(120.0 * sr) as usize).map(|i| 0.01 * (i as f32 * 0.31).sin()).collect();
        for (k, g) in reales.iter().enumerate() {
            let fuerza = if k % 2 == 0 { 0.8 } else { 0.5 };
            for i in 0..600 {
                let s = i as f32 / sr;
                x[(g * sr) as usize + i] += fuerza * (TAU * 90.0 * s).sin() * (-s * 60.0).exp();
            }
        }
        let a = analizar(&x, sr).unwrap();
        let peor = reales[4..reales.len() - 4]
            .iter()
            .map(|r| a.golpes.iter().map(|g| (g - r).abs()).fold(9.0, f32::min))
            .fold(0.0, f32::max);
        assert!((a.bpm - 142.5).abs() < 2.5 && peor < 0.03, "{} BPM, error {peor}", a.bpm);
    }

    #[test]
    fn nombres_de_descargas() {
        let n = |s| { let (a, t) = partir_nombre(s); format!("{a}|{t}") };
        assert_eq!(n("01 - La Dueña del Swing(MP3_160K)"), "|La Dueña del Swing");
        assert_eq!(n("El amor que soñé - Rikarena(MP3_160K)"), "El amor que soñé|Rikarena");
        assert_eq!(n("Cancioncitas de Amor CD 1 TRACK 1 (320)"), "|Cancioncitas de Amor CD 1 TRACK 1");
        assert_eq!(n("Elvis Crespo - Suavemente (Merengue)"), "Elvis Crespo|Suavemente (Merengue)");
        assert_eq!(n("Haddaway - What Is Love (7 Mix)"), "Haddaway|What Is Love (7 Mix)");
        assert_eq!(n("25_Años,_25_Éxitos"), "|25 Años, 25 Éxitos");
    }

    #[test]
    fn camelot() {
        let t = |nota, menor| Tonalidad { nota, menor }.camelot();
        assert_eq!(t(0, false), "8B"); // Do mayor
        assert_eq!(t(9, true), "8A"); // La menor
        assert_eq!(t(7, false), "9B"); // Sol mayor
        assert_eq!(t(4, true), "9A"); // Mi menor
        assert_eq!(t(5, false), "7B"); // Fa mayor
        assert_eq!(t(8, true), "1A"); // Sol# menor
    }
}
