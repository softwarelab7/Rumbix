//! ¿Qué canción combina mejor con la que está sonando?

use serde::{Deserialize, Serialize};

use crate::analisis::{Cancion, Tonalidad};

/// Cambio máximo de velocidad para cuadrar los golpes sin que se note mucho.
pub const AJUSTE_MAX: f32 = 0.06;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rumbo {
    Calmar,
    Mantener,
    Subir,
    /// La gente está comiendo: música suave que deje conversar.
    Comida,
    /// Solo lo usa la hora loca: entre más energía, mejor.
    Tope,
}

#[derive(Clone, Debug)]
pub struct Sugerencia {
    pub ruta: String,
    pub puntos: f32,
    pub motivo: String,
}

/// Velocidad a la que debe sonar una canción de `bpm` para cuadrar con `objetivo`.
/// Acepta el doble o la mitad: un merengue a 160 cuadra con algo a 80.
pub fn velocidad(objetivo: f32, bpm: f32) -> f32 {
    [0.5, 1.0, 2.0]
        .map(|m| objetivo * m / bpm)
        .into_iter()
        .min_by(|a, b| a.ln().abs().total_cmp(&b.ln().abs()))
        .unwrap()
}

fn armonia(a: Tonalidad, b: Tonalidad) -> (f32, &'static str) {
    let d = (a.numero() as i32 - b.numero() as i32).rem_euclid(12);
    let d = d.min(12 - d);
    match (d, a.menor == b.menor) {
        (0, true) => (1.0, "misma tonalidad"),
        (0, false) => (0.9, "tonalidad hermana"),
        (1, true) => (0.85, "tonalidad vecina"),
        (1, false) => (0.6, "tonalidad cercana"),
        (2, true) => (0.45, "tonalidad algo lejana"),
        _ => (0.1, "tonalidad distinta"),
    }
}

/// Cómo ha respondido la gente a una canción en todas las fiestas.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Pista {
    pub prende: u32,
    pub enfria: u32,
}

impl Pista {
    /// De -1 (vacía la pista) a 1 (la prende). Con pocos votos se queda cerca de 0.
    pub fn valor(self) -> f32 {
        let (p, e) = (self.prende as f32, self.enfria as f32);
        (p - e) / (p + e + 2.0)
    }
}

/// Puntos que suma o resta la respuesta de la gente. En la hora loca pesa más.
fn puntos_pista(p: Pista, rumbo: Rumbo) -> f32 {
    p.valor() * if rumbo == Rumbo::Tope { 45.0 } else { 30.0 }
}

pub fn puntuar_con_pista(actual: &Cancion, otra: &Cancion, rumbo: Rumbo, p: Pista) -> (f32, String) {
    let (puntos, motivo) = puntuar(actual, otra, rumbo);
    let motivo = match p.valor() {
        v if v > 0.0 => format!("prende la pista, {motivo}"),
        v if v < 0.0 => format!("ha enfriado la pista, {motivo}"),
        _ => motivo,
    };
    ((puntos + puntos_pista(p, rumbo)).max(0.0), motivo)
}

pub fn puntuar(actual: &Cancion, otra: &Cancion, rumbo: Rumbo) -> (f32, String) {
    let cambio = (velocidad(actual.a.bpm, otra.a.bpm) - 1.0).abs();
    let ritmo = 1.0 - ((cambio - 0.01).max(0.0) / 0.09).min(1.0);
    let (tono, t_tono) = armonia(actual.a.tonalidad, otra.a.tonalidad);

    let dif = otra.a.energia - actual.a.energia;
    let energia = match rumbo {
        // Si la persona pide un cambio, ir al lado contrario casi no suma.
        Rumbo::Calmar => 1.0 - ((dif + 1.2).abs() / 2.2).min(1.0),
        Rumbo::Mantener => 1.0 - (dif.abs() / 4.0).min(1.0),
        Rumbo::Subir => 1.0 - ((dif - 1.2).abs() / 2.2).min(1.0),
        Rumbo::Tope => (otra.a.energia - 1.0) / 9.0,
        Rumbo::Comida => (10.0 - otra.a.energia) / 9.0,
    };
    let (pr, pt, pe) = match rumbo {
        Rumbo::Tope => (40.0, 15.0, 45.0),
        // Aquí nadie baila: importa lo suave, no que cuadre el ritmo.
        Rumbo::Comida => (15.0, 20.0, 65.0),
        Rumbo::Mantener => (50.0, 30.0, 20.0),
        Rumbo::Calmar | Rumbo::Subir => (42.0, 20.0, 38.0),
    };
    let mut puntos = pr * ritmo + pt * tono + pe * energia;

    // Dos seguidas del mismo artista solo si de verdad combinan mucho mejor.
    if !otra.artista.is_empty() && otra.artista.eq_ignore_ascii_case(&actual.artista) {
        puntos -= 8.0;
    }

    let t_ritmo = if cambio < 0.01 {
        "mismo ritmo"
    } else if cambio <= 0.03 {
        "ritmo muy cercano"
    } else if cambio <= AJUSTE_MAX {
        "ritmo ajustable"
    } else {
        "ritmo distinto"
    };
    let t_energia = match dif {
        d if d > 0.8 => "sube la energía",
        d if d < -0.8 => "baja la energía",
        _ => "energía pareja",
    };
    (puntos.max(0.0), format!("{t_ritmo}, {t_tono}, {t_energia}"))
}

/// Ordena de mejor a peor. `permitida` deja por fuera las que ya sonaron.
pub fn sugerir<'a>(
    actual: &Cancion,
    todas: impl Iterator<Item = &'a Cancion>,
    rumbo: Rumbo,
    permitida: impl Fn(&str) -> bool,
    pista: impl Fn(&str) -> Pista,
    cuantas: usize,
) -> Vec<Sugerencia> {
    let mut v: Vec<(f32, String, &'a Cancion)> = todas
        .filter(|c| c.ruta != actual.ruta && permitida(&c.ruta))
        .map(|c| {
            let (puntos, motivo) = puntuar_con_pista(actual, c, rumbo, pista(&c.ruta));
            (puntos, motivo, c)
        })
        .collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    // De una canción repetida en varios archivos solo se propone una copia, y nunca la que ya suena.
    let mut r: Vec<(Sugerencia, &Cancion)> = vec![];
    for (puntos, motivo, c) in v {
        if r.len() == cuantas {
            break;
        }
        if !misma(actual, c) && !r.iter().any(|x| misma(x.1, c)) {
            r.push((Sugerencia { ruta: c.ruta.clone(), puntos, motivo }, c));
        }
    }
    r.into_iter().map(|x| x.0).collect()
}

/// ¿Son la misma canción en dos archivos?
pub fn misma(a: &Cancion, b: &Cancion) -> bool {
    !a.artista.is_empty() && a.titulo.to_lowercase() == b.titulo.to_lowercase() && a.artista.to_lowercase() == b.artista.to_lowercase()
}

/// Ordena una lista para que cada canción pegue con la siguiente, empezando por la más suave.
pub fn ordenar(mut lista: Vec<&Cancion>) -> Vec<String> {
    let Some(i) = (0..lista.len())
        .min_by(|&a, &b| lista[a].a.energia.total_cmp(&lista[b].a.energia))
    else {
        return Vec::new();
    };
    let mut actual = lista.swap_remove(i);
    let mut orden = vec![actual.ruta.clone()];
    while let Some(j) = (0..lista.len()).max_by(|&a, &b| {
        let p = |k: usize| puntuar(actual, lista[k], Rumbo::Subir).0;
        p(a).total_cmp(&p(b))
    }) {
        actual = lista.swap_remove(j);
        orden.push(actual.ruta.clone());
    }
    orden
}

#[cfg(test)]
pub mod pruebas {
    use super::*;
    use crate::analisis::Analisis;

    pub fn cancion(ruta: &str, bpm: f32, nota: u8, menor: bool, energia: f32) -> Cancion {
        Cancion {
            ruta: ruta.into(),
            modificado: 0,
            version: crate::analisis::VERSION,
            huella: 0,
            titulo: ruta.into(),
            artista: String::new(),
            duracion: 60.0,
            genero: Some(String::new()),
            falla: None,
            a: Analisis {
                bpm,
                golpes: (0..200).map(|i| i as f32 * 60.0 / bpm.max(60.0)).filter(|t| *t < 60.0).collect(),
                frases: vec![],
                tonalidad: Tonalidad { nota, menor },
                energia,
                inicio: 0.0,
                fin: 60.0,
                climax: 10.0,
                ganancia: 1.0,
                onda: vec![],
            },
        }
    }

    #[test]
    fn prefiere_ritmo_y_tono_parecidos() {
        let actual = cancion("actual", 124.0, 9, true, 6.0);
        let v = [
            cancion("lejana", 95.0, 3, false, 6.0),
            cancion("perfecta", 125.0, 9, true, 6.0),
            cancion("otro_tono", 125.0, 3, false, 6.0),
        ];
        let s = sugerir(&actual, v.iter(), Rumbo::Mantener, |_| true, |_| Pista::default(), 3);
        let orden: Vec<_> = s.iter().map(|x| x.ruta.as_str()).collect();
        assert_eq!(orden, ["perfecta", "otro_tono", "lejana"]);
    }

    #[test]
    fn aprende_de_la_pista() {
        let actual = cancion("actual", 124.0, 9, true, 6.0);
        let v = [cancion("a", 124.0, 9, true, 6.0), cancion("b", 125.0, 4, true, 6.0)];
        let orden = |votos: Pista| {
            let p = |r: &str| if r == "b" { votos } else { Pista::default() };
            sugerir(&actual, v.iter(), Rumbo::Mantener, |_| true, p, 2)[0].ruta.clone()
        };
        assert_eq!(orden(Pista::default()), "a");
        assert_eq!(orden(Pista { prende: 2, enfria: 0 }), "b");
        assert_eq!(orden(Pista { prende: 2, enfria: 2 }), "a");
    }

    #[test]
    fn calmar_de_verdad_calma() {
        let actual = cancion("actual", 100.0, 9, true, 7.0);
        let v = [cancion("sube", 100.0, 9, true, 8.5), cancion("baja", 103.0, 4, true, 5.8)];
        let primera = |r| sugerir(&actual, v.iter(), r, |_| true, |_| Pista::default(), 2)[0].ruta.clone();
        assert_eq!(primera(Rumbo::Calmar), "baja");
        assert_eq!(primera(Rumbo::Subir), "sube");
    }

    #[test]
    fn doble_tiempo_cuadra() {
        assert!((velocidad(80.0, 160.0) - 1.0).abs() < 1e-6);
        assert!((velocidad(172.0, 86.0) - 1.0).abs() < 1e-6);
    }
}
