//! Género de cada canción, sin internet: lo que diga la persona, la carpeta o la etiqueta del archivo.

use std::collections::HashMap;
use std::path::Path;

use crate::analisis::Cancion;

/// (cómo se muestra, comienzos de palabra que lo delatan, sin tildes)
const CONOCIDOS: &[(&str, &[&str])] = &[
    ("Vallenato", &["vallenat"]),
    ("Champeta", &["champet"]),
    ("Merengue", &["mereng"]),
    ("Bachata", &["bachat"]),
    ("Cumbia", &["cumbi"]),
    ("Guaracha", &["guarach", "aleteo", "zapateo"]),
    ("Reguetón", &["reggaet", "regueto", "reguet", "urbano", "perreo"]),
    ("Salsa", &["salsa"]),
    ("Ranchera", &["rancher", "mariachi", "norten", "corrido"]),
    ("Popular", &["popular", "carrilera", "despecho"]),
    ("Electrónica", &["electron", "house", "techno", "dance", "edm"]),
    ("Dancehall", &["dancehall", "reggae"]),
    ("Rock", &["rock"]),
    ("Balada", &["balada"]),
    ("Pop", &["pop"]),
];

fn llano(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            c => c,
        })
        // Las tildes sueltas (así las escriben algunos sistemas) no cuentan.
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect()
}

fn reconocer(texto: &str) -> Option<&'static str> {
    let t = llano(texto);
    let palabras: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).collect();
    // «Dancehall» empieza como «dance»: gana el comienzo más largo.
    CONOCIDOS
        .iter()
        .flat_map(|(n, v)| v.iter().map(move |p| (*n, *p)))
        .filter(|(_, p)| palabras.iter().any(|w| if *p == "pop" { w == p } else { w.starts_with(p) }))
        .max_by_key(|(_, p)| p.len())
        .map(|(n, _)| n)
}

/// A quién se le guarda la corrección: el artista principal, o la canción si no tiene artista.
pub fn clave(c: &Cancion) -> String {
    let a = llano(&c.artista);
    let mut fin = a.len();
    for corte in ["/", ",", ";", "&", " feat", " ft", " con ", " y "] {
        fin = a.find(corte).map_or(fin, |i| i.min(fin));
    }
    let a = a[..fin].trim();
    if a.is_empty() { c.ruta.clone() } else { a.to_string() }
}

pub fn de(c: &Cancion, a_mano: &HashMap<String, String>) -> String {
    if let Some(g) = a_mano.get(&clave(c)) {
        return g.clone();
    }
    let etiqueta = c.genero.as_deref().unwrap_or_default().trim();
    // «Salsa y Tropical» es un cajón de sastre de las tiendas, no dice que sea salsa.
    let general = llano(etiqueta).contains("tropical");
    if !general && let Some(g) = reconocer(etiqueta) {
        return g.into();
    }
    let carpetas = Path::new(&c.ruta).parent().into_iter().flat_map(|p| p.iter().rev());
    if let Some(g) = carpetas.take(3).find_map(|p| reconocer(&p.to_string_lossy())) {
        return g.into();
    }
    match llano(etiqueta).as_str() {
        "" | "other" | "otro" | "unknown" | "desconocido" => String::new(),
        "latin" | "latin music" | "latina" | "musica latina" | "latino" => "Latina".into(),
        _ if general => "Tropical".into(),
        e if e.chars().all(|c| c.is_ascii_digit() || "() ".contains(c)) => String::new(),
        _ => etiqueta.into(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::sugerir::pruebas::cancion;

    #[test]
    fn elige_la_mejor_pista_del_genero() {
        let g = |ruta: &str, etiqueta: &str| {
            let mut c = cancion(ruta, 100.0, 0, true, 5.0);
            c.genero = Some(etiqueta.into());
            de(&c, &HashMap::new())
        };
        assert_eq!(g("/m/a.mp3", "Latin Music"), "Latina");
        assert_eq!(g("/m/Vallenatos viejos/a.mp3", "Latin Music"), "Vallenato");
        assert_eq!(g("/m/Fiesta/a.mp3", "Reggaeton"), "Reguetón");
        assert_eq!(g("/m/a.mp3", "Salsa y Tropical"), "Tropical");
        assert_eq!(g("/m/a.mp3", "Dancehall"), "Dancehall");
        assert_eq!(g("/m/a.mp3", "(17)"), "");
        assert_eq!(g("/m/a.mp3", ""), "");
        assert_eq!(g("/m/a.mp3", "Bolero"), "Bolero");
    }

    #[test]
    fn la_correccion_vale_para_todo_el_artista() {
        let mut c = cancion("/m/a.mp3", 100.0, 0, true, 5.0);
        c.artista = "Diomedes Díaz/ Iván Zuleta".into();
        let mano = HashMap::from([(clave(&c), "Vallenato".to_string())]);
        c.artista = "Diomedes Diaz".into();
        assert_eq!(de(&c, &mano), "Vallenato");
    }
}
