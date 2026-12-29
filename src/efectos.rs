//! Efectos de DJ sobre la mezcla ya hecha: eco, repetición, freno, subida, sin bajos,
//! y sonidos sueltos (corneta, sirena, bombazo…). Los sonidos se fabrican aquí, no son grabaciones.

use std::f32::consts::TAU;
use std::sync::Arc;

use crate::audio::Pista;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Efecto {
    Eco,
    Repetir,
    Freno,
    Subida,
}

pub const SONIDOS: [&str; 6] = ["corneta", "sirena", "bombazo", "redoble", "laser", "aplausos"];

impl Efecto {
    pub fn de(nombre: &str) -> Option<Self> {
        Some(match nombre {
            "eco" => Self::Eco,
            "repetir" => Self::Repetir,
            "freno" => Self::Freno,
            "subida" => Self::Subida,
            _ => return None,
        })
    }
    pub fn nombre(self) -> &'static str {
        ["eco", "repetir", "freno", "subida"][self as usize]
    }
    /// Cuántos golpes dura.
    pub fn golpes(self) -> f32 {
        [4.0, 4.0, 4.0, 8.0][self as usize]
    }
}

struct Activo {
    que: Efecto,
    /// Cuadros que faltan para arrancar: siempre cae en un golpe.
    espera: usize,
    va: usize,
    golpe: f32,
    /// Posición en la memoria cuando arrancó.
    desde: usize,
    /// Lectura del freno.
    leer: f64,
}

enum Fuente {
    Hecho(Arc<Vec<f32>>),
    Archivo(Arc<Pista>),
}

struct Voz {
    fuente: Fuente,
    pos: f64,
    fuerza: f32,
}

pub struct Efectos {
    rate: f32,
    memoria: Vec<[f32; 2]>,
    n: usize,
    eco: Vec<[f32; 2]>,
    /// Cuánto suena todavía la cola del eco, en cuadros.
    cola: usize,
    eco_largo: usize,
    activo: Option<Activo>,
    pub sin_bajos: bool,
    bajos: f32,
    grave: [f32; 2],
    paso: [[f32; 2]; 2],
    voces: Vec<Voz>,
    sonidos: Vec<Arc<Vec<f32>>>,
    agacha: f32,
    azar: u32,
    ruido: f32,
}

impl Efectos {
    pub fn nuevo(rate: f64) -> Self {
        let r = rate as f32;
        Self {
            rate: r,
            memoria: vec![[0.0; 2]; (r * 6.0) as usize],
            n: 0,
            eco: vec![[0.0; 2]; (r * 2.0) as usize],
            cola: 0,
            eco_largo: (r * 0.375) as usize,
            activo: None,
            sin_bajos: false,
            bajos: 1.0,
            grave: [0.0; 2],
            paso: [[0.0; 2]; 2],
            voces: vec![],
            sonidos: SONIDOS.iter().map(|s| Arc::new(fabricar(s, r))).collect(),
            agacha: 1.0,
            azar: 0x9e37_79b9,
            ruido: 0.0,
        }
    }

    /// `golpe` y `falta` en segundos: cuánto dura un golpe y cuánto falta para el próximo.
    pub fn lanzar(&mut self, que: Efecto, golpe: f64, falta: f64) {
        let golpe = (golpe as f32).clamp(0.24, 1.2) * self.rate;
        let espera = (falta.max(0.0) as f32 * self.rate) as usize;
        self.activo = Some(Activo { que, espera, va: 0, golpe, desde: 0, leer: 0.0 });
    }

    pub fn sonido(&mut self, nombre: &str) -> bool {
        let Some(i) = SONIDOS.iter().position(|s| *s == nombre) else { return false };
        self.voz(Fuente::Hecho(self.sonidos[i].clone()), 0.55);
        true
    }

    /// Un audio de la persona: su voz, un grito, un saludo.
    pub fn archivo(&mut self, p: Arc<Pista>) {
        self.voz(Fuente::Archivo(p), 0.95);
    }

    fn voz(&mut self, fuente: Fuente, fuerza: f32) {
        if self.voces.len() >= 6 {
            self.voces.remove(0);
        }
        self.voces.push(Voz { fuente, pos: 0.0, fuerza });
    }

    /// Qué está haciendo y qué parte lleva (0 a 1). Mientras espera el golpe, 0.
    pub fn ahora(&self) -> Option<(&'static str, f32)> {
        self.activo.as_ref().map(|a| (a.que.nombre(), (a.va as f32 / (a.golpe * a.que.golpes())).min(1.0)))
    }

    pub fn callar(&mut self) {
        self.activo = None;
        self.voces.clear();
        self.cola = 0;
    }

    fn quieto(&self) -> bool {
        self.activo.is_none() && self.voces.is_empty() && self.cola == 0 && !self.sin_bajos && self.bajos > 0.999
    }

    fn al_azar(&mut self) -> f32 {
        self.azar ^= self.azar << 13;
        self.azar ^= self.azar >> 17;
        self.azar ^= self.azar << 5;
        self.azar as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    pub fn pasar(&mut self, seco: [f32; 2]) -> [f32; 2] {
        let largo = self.memoria.len();
        self.memoria[self.n % largo] = seco;
        self.n += 1;
        if self.quieto() {
            for c in 0..2 {
                self.grave[c] += 0.026 * (seco[c] - self.grave[c]);
            }
            self.agacha = 1.0;
            return seco;
        }
        let rate = self.rate;
        let mut x = seco;
        let mut manda_eco = 0.0;
        let mut fin = false;
        let mut remate = false;
        if let Some(mut a) = self.activo.take() {
            if a.espera > 0 {
                a.espera -= 1;
            } else {
                if a.va == 0 {
                    a.desde = self.n - 1;
                    a.leer = a.desde as f64;
                    if a.que == Efecto::Eco {
                        self.eco.fill([0.0; 2]);
                        self.eco_largo = ((a.golpe * 0.75) as usize).clamp(1, self.eco.len() - 1);
                    }
                }
                let t = a.va as f32;
                let g = t / a.golpe;
                let total = a.que.golpes();
                match a.que {
                    Efecto::Eco => {
                        // Se lanza un golpe al eco y la música se aparta para que se oiga la cola.
                        manda_eco = if g < 1.0 { 0.9 } else { 0.0 };
                        let baja = if g < 1.0 { 1.0 } else if g < 3.0 { 0.12 } else { 0.12 + 0.88 * (g - 3.0) };
                        x = x.map(|v| v * baja);
                    }
                    Efecto::Repetir => {
                        // Un golpe dos veces, luego medios, luego cuartos: aprieta hasta soltar.
                        let parte = if g < 2.0 { 1.0 } else if g < 3.0 { 0.5 } else { 0.25 };
                        let n = (a.golpe * parte) as usize;
                        let dentro = (a.va as f32 % (a.golpe * parte)) as usize;
                        let desde = a.desde.saturating_sub(a.golpe as usize) + dentro.min(n);
                        let borde = (rate * 0.003).max(1.0);
                        let v = ((dentro as f32 / borde).min((n.saturating_sub(dentro)) as f32 / borde)).clamp(0.0, 1.0);
                        x = self.memoria[desde % largo].map(|s| s * v);
                    }
                    Efecto::Freno => {
                        // El disco se frena dos golpes, un respiro, y la música vuelve en el cuarto.
                        let p = g / 2.0;
                        if p < 1.0 {
                            let i = a.leer as usize;
                            let f = (a.leer - i as f64) as f32;
                            let (u, w) = (self.memoria[i % largo], self.memoria[(i + 1).min(self.n - 1) % largo]);
                            let v = (1.0 - p).powf(0.35);
                            x = [0, 1].map(|c| (u[c] * (1.0 - f) + w[c] * f) * v);
                            a.leer += (1.0 - p as f64).powf(1.4);
                        } else {
                            x = [0.0; 2];
                        }
                    }
                    Efecto::Subida => {
                        let p = g / total;
                        // Los bajos se van yendo, entra un silbido que sube y un redoble cada vez más rápido.
                        let corte = 40.0 * (45.0f32).powf(p);
                        let k = 1.0 - (-TAU * corte / rate).exp();
                        for c in 0..2 {
                            for e in 0..2 {
                                self.paso[e][c] += k * (x[c] - self.paso[e][c]);
                                x[c] -= self.paso[e][c];
                            }
                        }
                        let r = self.al_azar();
                        let kr = (0.03 + 0.5 * p * p).min(0.6);
                        self.ruido += kr * (r - self.ruido);
                        let silbo = (r - self.ruido) * 0.16 * p * p;
                        let cada = if g < 4.0 { 1.0 } else if g < 6.0 { 0.5 } else { 0.25 };
                        let caja = (g % cada) * a.golpe / rate;
                        let golpecito = (r * 0.6 + (TAU * 190.0 * caja).sin() * 0.5) * (-caja * 26.0).exp() * (0.10 + 0.26 * p);
                        // Medio golpe de silencio antes de reventar.
                        let v = if g > total - 0.5 { 0.0 } else { 1.0 };
                        x = x.map(|s| (s * (1.0 - 0.25 * p) + silbo + golpecito) * v);
                    }
                }
                a.va += 1;
                if a.va as f32 >= a.golpe * total {
                    fin = true;
                    remate = a.que == Efecto::Subida;
                }
            }
            if !fin {
                self.activo = Some(a);
            }
        }
        if fin {
            self.paso = [[0.0; 2]; 2];
        }
        if remate {
            self.sonido("bombazo");
        }

        // Eco: la cola se apaga sola en unos segundos.
        if manda_eco > 0.0 {
            self.cola = (rate * 4.0) as usize;
        }
        if self.cola > 0 {
            self.cola -= 1;
            let i = self.n % self.eco.len();
            let j = (self.n + self.eco.len() - self.eco_largo) % self.eco.len();
            let tarde = self.eco[j];
            // Cruzado entre lados: rebota de un parlante al otro.
            self.eco[i] = [seco[0] * manda_eco + tarde[1] * 0.68, seco[1] * manda_eco + tarde[0] * 0.68];
            let v = (self.cola as f32 / rate).min(1.0);
            for c in 0..2 {
                x[c] += tarde[c] * 0.8 * v;
            }
        }

        // Sin bajos, con entrada y salida suaves.
        let meta = if self.sin_bajos { 0.0 } else { 1.0 };
        self.bajos += (meta - self.bajos) * 0.0008;
        for c in 0..2 {
            self.grave[c] += 0.026 * (x[c] - self.grave[c]);
            x[c] -= self.grave[c] * (1.0 - self.bajos);
        }

        // La música se agacha un poco para que los sonidos se entiendan.
        let hay = !self.voces.is_empty();
        self.agacha += (if hay { 0.62 } else { 1.0 } - self.agacha) * 0.0006;
        x = x.map(|s| s * self.agacha);
        self.voces.retain_mut(|v| {
            let i = v.pos as usize;
            let f = (v.pos - i as f64) as f32;
            match &v.fuente {
                Fuente::Hecho(s) => {
                    let Some(m) = s.get(i) else { return false };
                    x = x.map(|a| a + m * v.fuerza);
                    v.pos += 1.0;
                }
                Fuente::Archivo(p) => {
                    let Some(w) = p.pcm.get(i + 1) else { return false };
                    let u = p.pcm[i];
                    for c in 0..2 {
                        x[c] += (u[c] as f32 * (1.0 - f) + w[c] as f32 * f) / 32768.0 * v.fuerza;
                    }
                    v.pos += p.rate as f64 / rate as f64;
                }
            }
            true
        });
        x
    }
}

/// Fabrica un sonido. Todos salen con el pico en 1.
fn fabricar(nombre: &str, rate: f32) -> Vec<f32> {
    let mut azar = 0x1234_5678u32;
    let mut r = move || {
        azar ^= azar << 13;
        azar ^= azar >> 17;
        azar ^= azar << 5;
        azar as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let dura = match nombre {
        "corneta" => 1.5,
        "sirena" => 2.4,
        "bombazo" => 1.8,
        "redoble" => 1.6,
        "laser" => 0.7,
        _ => 3.0,
    };
    let n = (dura * rate) as usize;
    let mut v = vec![0.0f32; n];
    let mut fase = [0.0f32; 5];
    let (mut b1, mut b2) = (0.0f32, 0.0f32);
    // Cada aplauso: cuándo cae y qué tan fuerte.
    let palmas: Vec<(f32, f32)> = (0..420).map(|_| ((r() * 0.5 + 0.5) * 2.6, r().abs() * 0.8 + 0.2)).collect();
    if nombre == "aplausos" {
        for (t, f) in palmas {
            let i0 = (t * rate) as usize;
            let k = 0.18 + 0.3 * r().abs();
            let mut b = 0.0;
            for i in 0..(0.03 * rate) as usize {
                let x = r();
                b += k * (x - b);
                if let Some(s) = v.get_mut(i0 + i) {
                    *s += (x - b) * f * (-(i as f32) / rate * 190.0).exp() * (1.0 - (t / 2.9).powi(4));
                }
            }
        }
    }
    for (i, s) in v.iter_mut().enumerate() {
        let t = i as f32 / rate;
        match nombre {
            "corneta" => {
                // Tres toques cortos y uno largo, con varias trompetas algo desafinadas.
                let toque = [(0.0, 0.13), (0.18, 0.13), (0.36, 0.13), (0.54, 0.9)].iter().find(|(a, d)| t >= *a && t < a + d);
                let Some((a, d)) = toque else { continue };
                let u = t - a;
                let env = (u / 0.008).min(1.0) * ((d - u) / 0.05).min(1.0);
                let baja = 1.0 - 0.05 * (u / 0.9).powi(2);
                for (k, hz) in [233.1, 311.1, 466.2, 469.5, 622.3].into_iter().enumerate() {
                    fase[k] = (fase[k] + hz * baja / rate).fract();
                    *s += ((fase[k] * 2.0 - 1.0) * 2.2).tanh() * env * 0.3;
                }
            }
            "sirena" => {
                let hz = 640.0 + 420.0 * (TAU * 1.25 * t - 1.57).sin();
                fase[0] = (fase[0] + hz / rate).fract();
                *s = ((fase[0] * TAU).sin() * 2.4).tanh() * (t / 0.03).min(1.0) * ((dura - t) / 0.4).min(1.0);
            }
            "bombazo" => {
                let hz = 38.0 + 120.0 * (-t * 16.0).exp();
                fase[0] += hz / rate;
                let x = r();
                b1 += 0.25 * (x - b1);
                *s = ((fase[0] * TAU).sin() * (-t * 2.6).exp() * 1.7).tanh() + (x - b1) * 0.5 * (-t * 4.2).exp();
            }
            "redoble" => {
                let g = t / 0.075;
                let u = g.fract() * 0.075;
                let x = r();
                *s = (x * 0.7 + (TAU * 200.0 * u).sin() * 0.6) * (-u * 42.0).exp() * (0.3 + 0.7 * t / dura);
            }
            "laser" => {
                let hz = 180.0 + 3200.0 * (-(t % 0.23) * 17.0).exp();
                fase[0] = (fase[0] + hz / rate).fract();
                *s = (fase[0] * TAU).sin() * (-(t % 0.23) * 6.0).exp();
            }
            _ => {}
        }
        // Se le quita el filo digital de encima de unos 9 kHz.
        let k = 1.0 - (-TAU * 9000.0 / rate).exp();
        b2 += k * (*s - b2);
        *s = b2;
    }
    let fin = (0.04 * rate) as usize;
    for i in 0..fin {
        v[n - 1 - i] *= i as f32 / fin as f32;
    }
    if nombre == "aplausos" {
        // Mucha gente a la vez: se empareja para que no suenen tres palmas sueltas.
        v.iter_mut().for_each(|s| *s = (*s * 6.0).tanh());
    }
    let pico = v.iter().fold(1e-6f32, |m, s| m.max(s.abs()));
    v.iter_mut().for_each(|s| *s /= pico);
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tono(n: usize) -> [f32; 2] {
        [0.4 * (n as f32 / 48000.0 * TAU * 220.0).sin(); 2]
    }

    #[test]
    fn cada_efecto_se_oye_y_luego_suelta_la_musica_intacta() {
        for que in [Efecto::Eco, Efecto::Repetir, Efecto::Freno, Efecto::Subida] {
            let mut f = Efectos::nuevo(48000.0);
            for n in 0..96000 {
                assert_eq!(f.pasar(tono(n)), tono(n), "sin efectos no toca nada");
            }
            f.lanzar(que, 0.5, 0.1);
            let (mut cambio, mut maximo) = (0.0f32, 0.0f32);
            for n in 96000..96000 + 48000 * 9 {
                let y = f.pasar(tono(n))[0];
                assert!(y.is_finite());
                cambio += (y - tono(n)[0]).abs();
                maximo = maximo.max(y.abs());
            }
            assert!(cambio > 1000.0, "{que:?} no se nota");
            assert!(maximo < 2.0, "{que:?} revienta: {maximo}");
            assert!(f.ahora().is_none() && f.quieto(), "{que:?} no terminó");
        }
    }

    #[test]
    fn los_sonidos_estan_bien_hechos() {
        for s in SONIDOS {
            let v = fabricar(s, 44100.0);
            let rms = (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
            assert!(v.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{s}");
            assert!(rms > 0.03, "{s} casi no se oye: {rms}");
            assert!(v[v.len() - 1].abs() < 0.2, "{s} termina con un chasquido");
        }
    }

    #[test]
    fn sin_bajos_quita_lo_grave_y_vuelve() {
        let mut f = Efectos::nuevo(48000.0);
        let bajo = |n: usize| [0.5 * (n as f32 / 48000.0 * TAU * 50.0).sin(); 2];
        f.sin_bajos = true;
        let mut m = 0.0f32;
        for n in 0..96000 {
            let y = f.pasar(bajo(n))[0].abs();
            if n > 48000 {
                m = m.max(y);
            }
        }
        assert!(m < 0.2, "{m}");
        f.sin_bajos = false;
        for n in 96000..192000 {
            f.pasar(bajo(n));
        }
        assert_eq!(f.pasar([0.3; 2]), [0.3; 2]);
    }
}
