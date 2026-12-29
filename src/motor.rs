//! Motor de sonido: dos decks, transición con golpes cuadrados y cambio de bajos.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::analisis::Cancion;
use crate::audio::Pista;
use crate::efectos::{Efecto, Efectos};
use crate::sugerir::{AJUSTE_MAX, velocidad};

/// Duración de la transición cuando los ritmos no se pueden cuadrar.
pub const CORTE_RAPIDO: f64 = 4.0;

#[derive(Default)]
pub struct Deck {
    pub cancion: Option<Arc<Cancion>>,
    pista: Option<Arc<Pista>>,
    /// Posición en cuadros del archivo. Negativa = espera en silencio antes de entrar.
    pos: f64,
    pub sonando: bool,
    pub velocidad: f64,
    /// Segundo de la canción en el que entró.
    pub entrada: f64,
    grave: [f32; 2],
}

impl Deck {
    pub fn pista(&self) -> Option<Arc<Pista>> {
        self.pista.clone()
    }

    pub fn segundos(&self) -> f64 {
        self.pista.as_ref().map_or(0.0, |p| self.pos / p.rate as f64)
    }
}

/// Mezcla programada para un punto exacto de la canción que suena.
#[derive(Clone, Copy)]
pub struct Cita {
    /// Segundo de la canción actual en el que entra la otra.
    pub en: f64,
    /// Desde dónde entra la nueva.
    pub cue: f64,
    pub mezcla: f64,
    /// La pidió la persona ("Mezclar ya"), no el final de la canción.
    pub pedida: bool,
}

/// Cómo se junta una canción con otra.
struct Plan {
    velocidad: f64,
    cuadra: bool,
    /// Segundos que dura la transición.
    dura: f64,
}

/// `bpm_de` y `bpm_a` son los tempos en el punto de la mezcla, no los promedios.
fn planear(bpm_de: f64, bpm_a: f64, mezcla: f64, corta: bool) -> Plan {
    let vel = velocidad(bpm_de as f32, bpm_a as f32) as f64;
    let cuadra = !corta && (vel - 1.0).abs() <= AJUSTE_MAX as f64;
    if !cuadra {
        return Plan { velocidad: 1.0, cuadra, dura: mezcla.min(CORTE_RAPIDO) };
    }
    // La mezcla dura un bloque entero, para que la saliente se vaya justo al acabar una frase.
    let golpe = 60.0 / bpm_de;
    let dura = [8.0, 16.0, 32.0]
        .map(|n| n * golpe)
        .into_iter()
        .min_by(|x, y| (x / mezcla).ln().abs().total_cmp(&(y / mezcla).ln().abs()))
        .unwrap();
    Plan { velocidad: vel, cuadra, dura }
}

struct Transicion {
    hacia: usize,
    /// En cuadros de salida.
    dura: f64,
    va: f64,
    /// Los golpes van pegados: se corrige durante toda la mezcla.
    cuadra: bool,
}

pub struct Motor {
    pub decks: [Deck; 2],
    pub activo: usize,
    pub pausado: bool,
    pub volumen: f32,
    /// Nivel de salida para el medidor.
    pub nivel: f32,
    transicion: Option<Transicion>,
    pub cita: Option<Cita>,
    /// La próxima entrada es un cruce corto, sin cuadrar: así arranca la hora loca.
    pub corta: bool,
    /// Avisa que la mezcla programada ya arrancó.
    pub entro: bool,
    pub efectos: Efectos,
    /// Rumbix mete efectos solo, en los cambios de frase.
    pub anima: bool,
    anima_turno: usize,
    /// Cuadros desde el último efecto automático.
    anima_hace: f64,
    rate: f64,
}

impl Motor {
    pub fn nuevo(rate: u32) -> Self {
        Self {
            decks: Default::default(),
            activo: 0,
            pausado: false,
            volumen: 0.9,
            nivel: 0.0,
            transicion: None,
            cita: None,
            corta: false,
            entro: false,
            efectos: Efectos::nuevo(rate as f64),
            anima: false,
            anima_turno: 0,
            anima_hace: 0.0,
            rate: rate as f64,
        }
    }

    pub fn en_transicion(&self) -> bool {
        self.transicion.is_some()
    }

    /// 0 = solo se oye A, 1 = solo se oye B.
    pub fn cruce(&self) -> f32 {
        let de = self.activo as f32;
        match &self.transicion {
            Some(t) => {
                let p = (t.va / t.dura) as f32;
                (1 - t.hacia) as f32 * (1.0 - p) + t.hacia as f32 * p
            }
            None => de,
        }
    }

    /// ¿Hay algo sonando en el deck activo?
    pub fn suena(&self) -> bool {
        self.decks[self.activo].sonando
    }

    /// Pone la canción en el deck libre. Devuelve lo que había, para soltarlo fuera del candado.
    pub fn cargar(&mut self, cancion: Arc<Cancion>, pista: Arc<Pista>) -> Deck {
        let libre = if self.suena() { 1 - self.activo } else { self.activo };
        std::mem::replace(
            &mut self.decks[libre],
            Deck { cancion: Some(cancion), pista: Some(pista), velocidad: 1.0, ..Default::default() },
        )
    }

    pub fn saltar(&mut self, deck: usize, segundos: f64) {
        self.cita = None;
        let d = &mut self.decks[deck];
        if let Some(p) = &d.pista {
            d.pos = (segundos * p.rate as f64).clamp(0.0, p.pcm.len() as f64);
        }
    }

    /// Busca el mejor punto para que entre `nueva` antes de `limite` (segundo de la actual).
    /// Con `pedida` entra en la próxima frase, sin esperar al final.
    pub fn citar(&mut self, nueva: &Cancion, cue: f64, mezcla: f64, limite: f64, pedida: bool) {
        let d = &self.decks[self.activo];
        let Some(c) = &d.cancion else { return };
        let ahora = d.segundos() + 0.3;
        let bpm = bpm_en(c, if pedida { ahora } else { limite - mezcla });
        let golpe = 60.0 / bpm;
        let tope = limite - planear(bpm * d.velocidad, bpm_en(nueva, cue), mezcla, self.corta).dura * d.velocidad;
        let frases = c.a.frases.iter().map(|f| (f.t as f64, f.fuerza as f64)).filter(|f| f.0 >= ahora);
        let frase = if pedida {
            frases.map(|f| f.0).next().filter(|t| *t < ahora + 17.0 * golpe && *t < c.a.fin as f64)
        } else {
            // Gana un cambio fuerte de la canción, pero sin cortarle demasiado al final.
            let valor = |f: &(f64, f64)| f.1 - 0.5 * (tope - f.0) / (16.0 * golpe);
            frases
                .filter(|f| f.0 <= tope + golpe && f.0 > tope - 40.0 * golpe)
                .max_by(|x, y| valor(x).total_cmp(&valor(y)))
                .map(|f| f.0)
        };
        // Sin frase a la vista, por lo menos entra en un golpe.
        let en = frase.unwrap_or_else(|| {
            golpe_tras(c, if pedida { ahora } else { tope.max(ahora) })
        });
        self.cita = Some(Cita { en, cue, mezcla, pedida });
    }

    /// Segundos reales que faltan para la mezcla programada.
    pub fn falta_cita(&self) -> Option<f64> {
        let d = &self.decks[self.activo];
        self.cita.map(|c| ((c.en - d.segundos()) / d.velocidad.max(0.5)).max(0.0))
    }

    /// Arranca la canción cargada desde `cue`, mezclándola con la actual si hay una sonando.
    pub fn entrar(&mut self, cue: f64, mezcla: f64) {
        self.entrar_en(cue, mezcla, None);
    }

    /// Igual que `entrar`, pero haciendo coincidir el comienzo de una frase de la nueva
    /// con el segundo `en` de la que suena.
    fn entrar_en(&mut self, cue: f64, mezcla: f64, en: Option<f64>) {
        self.cita = None;
        if !self.suena() {
            let d = &mut self.decks[self.activo];
            d.sonando = true;
            d.velocidad = 1.0;
            d.entrada = cue;
            let a = self.activo;
            self.saltar(a, cue);
            return;
        }
        let (de, a) = (self.activo, 1 - self.activo);
        let (Some(c_de), Some(c_a)) = (self.decks[de].cancion.clone(), self.decks[a].cancion.clone())
        else {
            return;
        };
        let vel_de = self.decks[de].velocidad;
        let Plan { velocidad: vel_a, cuadra, mut dura } = planear(
            bpm_en(&c_de, self.decks[de].segundos()) * vel_de,
            bpm_en(&c_a, cue),
            mezcla,
            self.corta,
        );
        let falta = (self.decks[de].cancion.as_ref().map_or(0.0, |c| c.duracion as f64)
            - self.decks[de].segundos())
            / vel_de;
        dura = dura.min(falta).min(c_a.duracion as f64 / 3.0).max(0.5);

        let mut pos = cue;
        let ahora = self.decks[de].segundos();
        if let Some(en) = en {
            pos = frase_desde(&c_a, cue) - (en - ahora) / vel_de * vel_a;
        } else if cuadra {
            // Cuánto falta para el próximo golpe de la que suena, y se entra justo ahí.
            let espera = (golpe_tras(&c_de, ahora) - ahora) / vel_de;
            pos = golpe_tras(&c_a, cue) - espera * vel_a;
        }
        let rate = self.decks[a].pista.as_ref().map_or(44100, |p| p.rate) as f64;
        let d = &mut self.decks[a];
        d.pos = pos * rate;
        d.velocidad = vel_a;
        d.entrada = cue;
        d.sonando = true;
        self.transicion = Some(Transicion { hacia: a, dura: dura * self.rate, va: 0.0, cuadra });
        self.activo = a;
    }

    /// Mientras mezcla, ajusta de a poquitos la que entra para seguir a la que sale,
    /// como un DJ que empuja o frena el disco con el dedo.
    fn pegar_golpes(&mut self) {
        let Some(t) = self.transicion.as_ref().filter(|t| t.cuadra) else { return };
        let (de, a) = (&self.decks[1 - t.hacia], &self.decks[t.hacia]);
        let (Some(c_de), Some(c_a), Some(e)) = (&de.cancion, &a.cancion, desfase(de, a)) else { return };
        let bpm_de = bpm_en(c_de, de.segundos()) * de.velocidad;
        let base = velocidad(bpm_de as f32, bpm_en(c_a, a.segundos()) as f32) as f64;
        let max = AJUSTE_MAX as f64 + 0.02;
        let vel = (base - 0.8 * e).clamp(1.0 - max, 1.0 + max);
        let hacia = t.hacia;
        let d = &mut self.decks[hacia];
        d.velocidad += (vel - d.velocidad) * 0.2;
    }

    /// Lanza un efecto o un sonido por su nombre. Los efectos esperan al próximo golpe.
    pub fn efecto(&mut self, nombre: &str) -> bool {
        let Some(que) = Efecto::de(nombre) else { return self.efectos.sonido(nombre) };
        let d = &self.decks[self.activo];
        let Some(c) = d.cancion.as_ref().filter(|_| d.sonando) else { return false };
        let (ahora, vel) = (d.segundos(), d.velocidad.max(0.5));
        let golpe = 60.0 / bpm_en(c, ahora) / vel;
        let falta = ((golpe_tras(c, ahora + 0.02) - ahora) / vel).min(golpe);
        self.efectos.lanzar(que, golpe, falta);
        true
    }

    /// Cada tanto, un efecto que termina o cae justo cuando la canción cambia de frase.
    fn animar(&mut self, cuadros: usize) {
        self.anima_hace += cuadros as f64 / self.rate;
        if !self.anima || self.anima_hace < 22.0 || self.transicion.is_some() || !self.suena() {
            return;
        }
        // La mezcla que viene ya es un momento: ahí no se mete nada.
        if self.falta_cita().is_some_and(|f| f < 8.0) {
            return;
        }
        let d = &self.decks[self.activo];
        let Some(c) = &d.cancion else { return };
        let (ahora, vel) = (d.segundos(), d.velocidad.max(0.5));
        let golpe = 60.0 / bpm_en(c, ahora);
        const TURNOS: [(&str, f64); 8] = [
            ("subida", 8.0),
            ("corneta", 0.0),
            ("repetir", 4.0),
            ("bombazo", 0.0),
            ("eco", 4.0),
            ("sirena", 0.0),
            ("freno", 4.0),
            ("aplausos", 0.0),
        ];
        let (que, antes) = TURNOS[self.anima_turno % TURNOS.len()];
        let ventana = cuadros as f64 / self.rate * vel;
        let meta = ahora + antes * golpe;
        let toca = c.a.frases.iter().any(|f| (f.t as f64) >= meta && (f.t as f64) < meta + ventana);
        if toca {
            self.efecto(que);
            self.anima_turno += 1;
            self.anima_hace = 0.0;
        }
    }

    pub fn generar(&mut self, salida: &mut [[f32; 2]]) {
        if self.pausado {
            salida.fill([0.0; 2]);
            self.nivel = 0.0;
            self.efectos.callar();
            return;
        }
        self.animar(salida.len());
        if let Some(c) = self.cita
            && self.transicion.is_none()
            && self.suena()
        {
            let d = &self.decks[self.activo];
            if d.segundos() + salida.len() as f64 / self.rate * d.velocidad >= c.en {
                self.entrar_en(c.cue, c.mezcla, Some(c.en));
                self.entro = true;
            }
        }
        self.pegar_golpes();
        // Filtro sencillo a ~180 Hz para separar los bajos.
        let k = 1.0 - (-std::f64::consts::TAU * 180.0 / self.rate).exp() as f32;
        // Tras la mezcla, la canción vuelve a su velocidad original en unos 15 segundos.
        let vuelta = AJUSTE_MAX as f64 / (15.0 * self.rate);
        let mut pico = 0.0f32;

        for cuadro in salida.iter_mut() {
            let mut volumen = [0.0f32; 2];
            let mut bajos = [1.0f32; 2];
            volumen[self.activo] = 1.0;
            let mut termino = false;
            if let Some(t) = &mut self.transicion {
                let p = (t.va / t.dura).min(1.0) as f32;
                let (a, de) = (t.hacia, 1 - t.hacia);
                let ang = p * std::f32::consts::FRAC_PI_2;
                volumen[a] = ang.sin();
                volumen[de] = ang.cos();
                // Dos bajos a la vez suenan a barro: se intercambian hacia la mitad.
                let b = ((p - 0.4) / 0.2).clamp(0.0, 1.0);
                bajos[a] = b;
                bajos[de] = 1.0 - b;
                t.va += 1.0;
                termino = t.va >= t.dura;
            }

            let mut suma = [0.0f32; 2];
            let mezclando = self.transicion.is_some();
            for (i, d) in self.decks.iter_mut().enumerate() {
                let (true, Some(p)) = (d.sonando, &d.pista) else { continue };
                if d.pos >= 0.0 {
                    let n = d.pos as usize;
                    if n + 1 >= p.pcm.len() {
                        d.sonando = false;
                        continue;
                    }
                    let f = (d.pos - n as f64) as f32;
                    let g = volumen[i] * d.cancion.as_ref().map_or(1.0, |c| c.a.ganancia) / 32768.0;
                    for c in 0..2 {
                        let x = p.pcm[n][c] as f32 * (1.0 - f) + p.pcm[n + 1][c] as f32 * f;
                        d.grave[c] += k * (x - d.grave[c]);
                        suma[c] += (x - d.grave[c] * (1.0 - bajos[i])) * g;
                    }
                }
                d.pos += d.velocidad * p.rate as f64 / self.rate;
                if !mezclando {
                    d.velocidad += (1.0 - d.velocidad).clamp(-vuelta, vuelta);
                }
            }
            if termino {
                let t = self.transicion.take().unwrap();
                self.decks[1 - t.hacia].sonando = false;
            }
            let suma = self.efectos.pasar(suma);
            for c in 0..2 {
                cuadro[c] = limitar(suma[c] * self.volumen);
                pico = pico.max(cuadro[c].abs());
            }
        }
        self.nivel = pico.max(self.nivel * 0.9);
    }
}

/// Redondea los picos por encima de 0,8 en vez de cortarlos en seco.
fn limitar(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.8 { x } else { x.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh()) }
}

/// Primera frase de la canción desde `cue` (con medio golpe de tolerancia).
fn frase_desde(c: &Cancion, cue: f64) -> f64 {
    let golpe = 60.0 / c.a.bpm as f64;
    c.a.frases
        .iter()
        .map(|f| f.t as f64)
        .find(|t| *t >= cue - golpe / 2.0)
        .filter(|t| *t < cue + 17.0 * golpe)
        .unwrap_or_else(|| golpe_tras(c, cue))
}

/// Primer golpe de la canción desde `seg`.
fn golpe_tras(c: &Cancion, seg: f64) -> f64 {
    let g = &c.a.golpes;
    g.get(g.partition_point(|t| (*t as f64) < seg)).map_or(seg, |t| *t as f64)
}

/// BPM alrededor de `seg`: una banda en vivo no toca siempre a la misma velocidad.
fn bpm_en(c: &Cancion, seg: f64) -> f64 {
    let g = &c.a.golpes;
    let i = g.partition_point(|t| (*t as f64) < seg);
    let (a, b) = (i.saturating_sub(8), (i + 8).min(g.len().saturating_sub(1)));
    if b < a + 4 {
        return c.a.bpm as f64;
    }
    let local = 60.0 * (b - a) as f64 / (g[b] - g[a]) as f64;
    // Si la persona corrigió el BPM al doble o a la mitad, se respeta.
    let veces = (c.a.bpm as f64 / local).log2().round().exp2();
    local * veces
}

/// Qué tan adelantada (+) o atrasada (-) va `a` respecto a los golpes de `de`, en segundos.
fn desfase(de: &Deck, a: &Deck) -> Option<f64> {
    let (c_de, c_a) = (de.cancion.as_ref()?, a.cancion.as_ref()?);
    let ahora = de.segundos();
    let falta = (golpe_tras(c_de, ahora) - ahora) / de.velocidad;
    let alli = a.segundos() + falta * a.velocidad;
    let per = 60.0 / bpm_en(c_a, alli);
    let sig = golpe_tras(c_a, alli - per / 2.0);
    let e = alli - sig;
    // Más lejos que eso es otro golpe (una va al doble de la otra), no un error.
    (e.abs() < per * 0.25).then_some(e)
}

/// Abre los parlantes y los conecta al motor. El Stream debe seguir vivo mientras haya música.
pub fn abrir_salida() -> Result<(Arc<Mutex<Motor>>, cpal::Stream), String> {
    let dev = cpal::default_host()
        .default_output_device()
        .ok_or("No encontré parlantes ni audífonos conectados.")?;
    let conf = dev.default_output_config().map_err(|e| e.to_string())?;
    let motor = Arc::new(Mutex::new(Motor::nuevo(conf.sample_rate())));
    let m = motor.clone();
    let f = conf.sample_format();
    let c: cpal::StreamConfig = conf.into();
    let stream = match f {
        SampleFormat::F32 => conectar::<f32>(&dev, c, m),
        SampleFormat::I16 => conectar::<i16>(&dev, c, m),
        SampleFormat::U16 => conectar::<u16>(&dev, c, m),
        SampleFormat::I32 => conectar::<i32>(&dev, c, m),
        SampleFormat::U8 => conectar::<u8>(&dev, c, m),
        otro => Err(format!("La salida de audio usa un formato no soportado: {otro}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((motor, stream))
}

fn conectar<T: SizedSample + FromSample<f32>>(
    dev: &cpal::Device,
    conf: cpal::StreamConfig,
    motor: Arc<Mutex<Motor>>,
) -> Result<cpal::Stream, String> {
    let canales = conf.channels as usize;
    let mut buf: Vec<[f32; 2]> = Vec::new();
    dev.build_output_stream(
        conf,
        move |datos: &mut [T], _: &cpal::OutputCallbackInfo| {
            buf.resize(datos.len() / canales, [0.0; 2]);
            motor.lock().unwrap().generar(&mut buf);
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
        |e| eprintln!("Audio: {e}"),
        None,
    )
    .map_err(|e| e.to_string())
}

/// Para probar en un equipo sin sonido: el motor corre a velocidad real y se descarta el audio.
pub fn salida_simulada() -> Arc<Mutex<Motor>> {
    let motor = Arc::new(Mutex::new(Motor::nuevo(44100)));
    let m = motor.clone();
    std::thread::spawn(move || {
        let mut buf = vec![[0.0; 2]; 441];
        let t0 = std::time::Instant::now();
        for i in 1u32.. {
            m.lock().unwrap().generar(&mut buf);
            let meta = std::time::Duration::from_millis(10) * i;
            std::thread::sleep(meta.saturating_sub(t0.elapsed()));
        }
    });
    motor
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::analisis::analizar;
    use crate::sugerir::pruebas::cancion;

    /// Clics de 60 ms a un tempo dado, con el primero en `desfase` segundos.
    fn clics(bpm: f64, desfase: f64, freq: f64, seg: f64) -> (Arc<Cancion>, Arc<Pista>) {
        let r = 44100.0;
        let per = 60.0 / bpm;
        let x: Vec<f32> = (0..(seg * r) as usize)
            .map(|i| {
                let t = (i as f64 / r - desfase).rem_euclid(per);
                if (i as f64 / r) < desfase || t > 0.06 {
                    return 0.002 * (i as f32 * 0.3).sin();
                }
                (0.7 * (1.0 - t / 0.06) * (t * freq * std::f64::consts::TAU).sin()) as f32
            })
            .collect();
        let mono: Vec<f32> = x.chunks_exact(4).map(|c| c.iter().sum::<f32>() / 4.0).collect();
        let mut c = cancion("x", 0.0, 0, false, 5.0);
        c.a = analizar(&mono, 11025.0).unwrap();
        c.a.ganancia = 1.0;
        c.duracion = seg as f32;
        // Con solo clics, 176 y 88 son indistinguibles: vale cualquiera de los dos.
        let veces = bpm / c.a.bpm as f64;
        assert!((veces - veces.round()).abs() < 0.001, "bpm {} en vez de {bpm}", c.a.bpm);
        let pcm = x.iter().map(|v| [(v * 32767.0) as i16; 2]).collect();
        (Arc::new(c), Arc::new(Pista { rate: 44100, pcm }))
    }

    /// Instantes en que arranca cada golpe dentro de un tramo ya generado.
    fn ataques(x: &[f32]) -> Vec<f64> {
        let (mut v, mut ultimo) = (Vec::new(), -1.0);
        for (i, s) in x.iter().enumerate() {
            let t = i as f64 / 44100.0;
            if s.abs() > 0.08 && t - ultimo > 0.2 {
                v.push(t);
                ultimo = t;
            }
        }
        v
    }

    #[test]
    fn los_golpes_quedan_cuadrados() {
        // Cada una suena sola en su canal para medir los golpes por separado.
        for (b1, b2) in [(120.0, 124.0), (100.0, 96.0), (90.0, 176.0)] {
            let (c1, p1) = clics(b1, 0.21, 900.0, 60.0);
            let (c2, p2) = clics(b2, 0.37, 1100.0, 60.0);
            let izq = Arc::new(Pista { rate: 44100, pcm: p1.pcm.iter().map(|s| [s[0], 0]).collect() });
            let der = Arc::new(Pista { rate: 44100, pcm: p2.pcm.iter().map(|s| [0, s[0]]).collect() });
            let mut m = Motor::nuevo(44100);
            m.cargar(c1, izq);
            m.entrar(0.0, 10.0);
            m.generar(&mut vec![[0.0; 2]; 44100 * 23 + 777]);
            m.cargar(c2, der);
            m.entrar(0.0, 10.0);
            let mut out = vec![[0.0; 2]; 44100 * 7];
            m.generar(&mut out);
            // Entre el segundo 3 y el 7 se oyen ambas.
            let tramo = &out[44100 * 3..];
            let a = ataques(&tramo.iter().map(|s| s[0]).collect::<Vec<_>>());
            let b = ataques(&tramo.iter().map(|s| s[1]).collect::<Vec<_>>());
            assert!(a.len() > 3 && b.len() > 3);
            for x in &a {
                let d = b.iter().map(|y| (x - y).abs()).fold(9.0, f64::min);
                assert!(d < 0.02, "{b1}->{b2}: golpes separados {:.0} ms", d * 1000.0);
            }
        }
    }

    #[test]
    fn las_frases_coinciden() {
        use crate::analisis::Frase;
        let con_frases = |(mut c, p): (Arc<Cancion>, Arc<Pista>), primera: f32| {
            let m = Arc::make_mut(&mut c);
            let bloque = 16.0 * 60.0 / m.a.bpm;
            m.a.frases = (0..6)
                .map(|k| Frase { t: primera + k as f32 * bloque, fuerza: 0.5 })
                .filter(|f| f.t < 58.0)
                .collect();
            (c, p)
        };
        let (c1, p1) = con_frases(clics(120.0, 0.0, 900.0, 60.0), 1.0);
        let (c2, p2) = con_frases(clics(124.0, 0.0, 900.0, 60.0), 1.5);
        let mut m = Motor::nuevo(44100);
        m.cargar(c1.clone(), p1);
        m.entrar(0.0, 8.0);
        m.generar(&mut vec![[0.0; 2]; 44100 * 10]);
        m.cargar(c2.clone(), p2);
        // Frases de la primera en 1, 9, 17, 25…: a los 10 s la próxima es la de 17.
        m.citar(&c2, 0.0, 8.0, 60.0, true);
        assert!((m.cita.unwrap().en - 17.0).abs() < 0.01);
        while !m.entro {
            m.generar(&mut [[0.0; 2]; 512]);
        }
        let (a, b) = (&m.decks[0], &m.decks[1]);
        assert!((a.segundos() - 17.0).abs() < 0.03);
        let en = c1.a.frases[2].t as f64;
        let falta_a = (en - a.segundos()) / a.velocidad;
        let falta_b = (1.5 - b.segundos()) / b.velocidad;
        assert!((falta_a - falta_b).abs() < 1e-4, "{falta_a} contra {falta_b}");
        // Dura un bloque: termina en la frase siguiente, la de 25.
        while m.en_transicion() {
            m.generar(&mut [[0.0; 2]; 512]);
        }
        assert!((m.decks[0].segundos() - 25.0).abs() < 0.05, "{}", m.decks[0].segundos());

        // Al final de la canción también cae en una frase y alcanza a mezclar completa.
        m.entro = false;
        m.cargar(c1.clone(), Arc::new(Pista { rate: 44100, pcm: vec![[0; 2]; 44100 * 60] }));
        m.citar(&c1, 0.0, 8.0, 60.0, false);
        let en = m.cita.unwrap().en as f32;
        assert!(c2.a.frases.iter().any(|f| f.t == en) && en + 7.0 < 60.0 && en > 40.0, "{en}");
    }

    #[test]
    fn al_terminar_queda_solo_la_nueva() {
        let (c1, p1) = clics(120.0, 0.0, 900.0, 30.0);
        let (c2, p2) = clics(122.0, 0.0, 900.0, 60.0);
        let mut m = Motor::nuevo(48000);
        m.cargar(c1, p1);
        m.entrar(0.0, 8.0);
        assert!(m.suena() && !m.en_transicion());
        m.generar(&mut vec![[0.0; 2]; 48000 * 10]);
        assert!((m.decks[0].segundos() - 10.0).abs() < 0.01);
        m.cargar(c2, p2);
        m.entrar(0.0, 8.0);
        assert!(m.en_transicion() && m.activo == 1);
        m.generar(&mut vec![[0.0; 2]; 48000 * 9]);
        assert!(!m.en_transicion() && !m.decks[0].sonando && m.decks[1].sonando);
        assert_eq!(m.cruce(), 1.0);
        // La velocidad vuelve a la original.
        m.generar(&mut vec![[0.0; 2]; 48000 * 16]);
        assert!((m.decks[1].velocidad - 1.0).abs() < 1e-6);
    }
}
